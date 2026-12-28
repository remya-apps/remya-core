//! Settings-owned Hyprland options: mouse, touchpad, touchscreen and keyboard shortcuts (`input`)
//! and window appearance, layout, cursor behavior, workspaces and their rules, window
//! rules, session environment variables, blur, fallback background, display wake,
//! compositor font and compositor bell (`desktop`).
//!
//! Option values are live compositor state read through `hyprctl descriptions`.
//! Settings persists each group's changes in `hypr/remya-settings/<group>.lua`,
//! required at the end of `hyprland.lua`, and keeps its own copy in `<group>.toml`
//! for reconciliation.
pub mod config;
pub mod keys;
pub mod window;
pub mod xkb;

mod apply;
mod persist;
mod rules;
mod shortcuts;

pub use config::{DESKTOP, INPUT};
use config::{File, Group, Shortcut, WorkspaceRule};
use keys::{Keys, Layout};
use remya_display::{Hyprctl, atomic_write, run_bytes};
use rules::{rules_match, selector, validate_rule};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use shortcuts::caps;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
use window::{EnvVar, WindowRule};

pub const ADD: &str = "keyboard-shortcuts.add";
pub const REMOVE: &str = "keyboard-shortcuts.remove";
pub const DISABLE: &str = "keyboard-shortcuts.disable";
pub const RECORD: &str = "keyboard-shortcuts.record";
pub const LIST: &str = "keyboard-shortcuts.list";
pub const LOOKUP: &str = "keyboard-shortcuts.lookup:";
pub const TOUCH_OUTPUT: &str = "touch.mapping-output";
const SHORTCUTS_BY_SYMBOL: &str = "accessibility-keyboard.compositor-resolve-binds-by-sym";
const RECORD_SUBMAP: &str = "remya-settings-record";
pub const RULE_SET: &str = "workspaces.rule-set";
pub const RULE_REMOVE: &str = "workspaces.rule-remove";
pub const WINDOW_RULE_SET: &str = "window-rules.set";
pub const WINDOW_RULE_REMOVE: &str = "window-rules.remove";
pub const ENV_SET: &str = "environment.set";
pub const ENV_REMOVE: &str = "environment.remove";

pub fn is_setting(id: &str) -> bool {
    INPUT.option(id).is_some() || [ADD, REMOVE, DISABLE, RECORD, LIST].contains(&id)
}

pub fn is_desktop_setting(id: &str) -> bool {
    DESKTOP.option(id).is_some()
        || [
            RULE_SET,
            RULE_REMOVE,
            WINDOW_RULE_SET,
            WINDOW_RULE_REMOVE,
            ENV_SET,
            ENV_REMOVE,
        ]
        .contains(&id)
}

fn invalid(message: impl std::fmt::Display) -> String {
    format!("InvalidArgument:{message}")
}

/// The compositor operations this feature needs.
pub trait Hypr: Send {
    fn request(&self, args: &[&str]) -> Result<String, String>;

    fn json(&self, what: &str) -> Result<Value, String> {
        serde_json::from_str(&self.request(&["-j", what])?)
            .map_err(|e| format!("hyprctl {what}: {e}"))
    }
    /// Callers pass only code rendered by `config` from validated values and fixed actions.
    fn eval(&self, code: &str) -> Result<(), String> {
        match self.request(&["eval", code])?.trim() {
            "ok" => Ok(()),
            other => Err(format!("Hyprland rejected the change: {other}")),
        }
    }
}

pub struct RealHypr;
impl Hypr for RealHypr {
    fn request(&self, args: &[&str]) -> Result<String, String> {
        let instance = Hyprctl::instance()?;
        let mut all = vec!["-i", instance.as_str()];
        all.extend_from_slice(args);
        let bytes = run_bytes("hyprctl", &all, &[], Duration::from_secs(5))?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn json(&self, what: &str) -> Result<Value, String> {
        let reply = Hyprctl::request_socket(&format!("j/{what}"), &["-j", what])?;
        serde_json::from_str(&reply).map_err(|e| format!("hyprctl {what}: {e}"))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub options: BTreeMap<String, Value>,
    #[serde(default)]
    pub disabled: Vec<String>,
    #[serde(default)]
    pub shortcuts: Vec<Shortcut>,
    #[serde(default)]
    pub rules: Vec<WorkspaceRule>,
    #[serde(default)]
    pub env: Vec<EnvVar>,
    #[serde(default)]
    pub window_rules: Vec<WindowRule>,
}

#[derive(Clone, Debug, Default)]
struct Observed {
    options: BTreeMap<String, Value>,
    autoreload: bool,
    binds: Vec<Value>,
    devices: Value,
    touch_displays: Vec<Value>,
    touch_error: Option<String>,
    layout: Layout,
    workspace_rules: Vec<Value>,
    monitors: Vec<Value>,
    workspaces: Vec<Value>,
    clients: Vec<Value>,
    file: Option<File>,
}

struct LiveOptions {
    values: BTreeMap<String, Value>,
    approximate: BTreeSet<&'static str>,
    autoreload: bool,
}

impl Observed {
    fn touchscreens(&self) -> Vec<&str> {
        self.devices["touch"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|device| device["name"].as_str().filter(|name| !name.is_empty()))
            .collect()
    }
}

pub struct Input<H> {
    group: &'static Group,
    hypr: H,
    hypr_dir: PathBuf,
    saved_path: PathBuf,
    saved: Option<Saved>,
    observed: Observed,
    cached_labels: Option<(Layout, BTreeMap<String, String>)>,
    write_blocked: Option<String>,
    error: Option<String>,
    recording: bool,
}

fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => (x - y).abs() < 5e-4,
        _ => a == b,
    }
}

fn key_labels(keys: &Keys) -> BTreeMap<String, String> {
    (9..=135)
        .filter(|code| keys.sym(*code).is_some())
        .map(|code| {
            (
                code.to_string(),
                keys::label(&format!("code:{code}"), Some(keys)),
            )
        })
        .collect()
}

fn layout(devices: &Value, match_active_layout: bool) -> Layout {
    let keyboards = devices["keyboards"].as_array().cloned().unwrap_or_default();
    let main = keyboards
        .iter()
        .find(|k| k["main"] == true)
        .or(keyboards.first())
        .cloned()
        .unwrap_or_default();
    let text = |k: &str| main[k].as_str().unwrap_or_default().to_owned();
    Layout {
        rules: text("rules"),
        model: text("model"),
        layout: text("layout"),
        variant: text("variant"),
        options: text("options"),
        group: if match_active_layout {
            main["active_layout_index"]
                .as_u64()
                .and_then(|index| u32::try_from(index).ok())
                .unwrap_or_default()
        } else {
            0
        },
    }
}

/// A display's name, layout position and logical size, which is what the desktop uses.
fn monitor(m: &Value) -> Value {
    let scale = m["scale"].as_f64().filter(|s| *s > 0.0).unwrap_or(1.0);
    let (w, h) = (
        m["width"].as_f64().unwrap_or(0.0),
        m["height"].as_f64().unwrap_or(0.0),
    );
    // Odd transforms rotate the output by 90 or 270 degrees.
    let (w, h) = if m["transform"].as_i64().unwrap_or(0) % 2 == 1 {
        (h, w)
    } else {
        (w, h)
    };
    json!({
        "name": m["name"], "description": m["description"],
        "x": m["x"], "y": m["y"],
        "width": (w / scale).round(), "height": (h / scale).round(),
        "active_workspace": m["activeWorkspace"]["name"],
        "special_workspace": m["specialWorkspace"]["name"],
    })
}

impl<H: Hypr> Input<H> {
    pub fn new(group: &'static Group, hypr: H, hypr_dir: PathBuf, saved_path: PathBuf) -> Self {
        Self {
            group,
            hypr,
            hypr_dir,
            saved_path,
            saved: None,
            observed: Observed::default(),
            cached_labels: None,
            write_blocked: None,
            error: None,
            recording: false,
        }
    }

    fn file_path(&self) -> PathBuf {
        self.hypr_dir
            .join(format!("remya-settings/{}.lua", self.group.name))
    }

    fn main_path(&self) -> PathBuf {
        self.hypr_dir.join("hyprland.lua")
    }

    fn read_file(&self) -> Result<File, String> {
        match fs::read_to_string(self.file_path()) {
            Ok(text) => config::parse(self.group, &text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(File::default()),
            Err(e) => Err(format!("{}: {e}", self.file_path().display())),
        }
    }

    fn read_options(&self) -> Result<LiveOptions, String> {
        let descriptions = self.hypr.json("descriptions")?;
        let current = |name: &str| {
            descriptions
                .as_array()
                .and_then(|all| all.iter().find(|d| d["name"] == name))
                .map(|d| d["current"].clone())
        };
        let mut values = BTreeMap::new();
        let mut approximate = BTreeSet::new();
        for opt in self.group.options {
            let value = current(opt.name)
                .ok_or_else(|| format!("Hyprland does not report {}", opt.name))?;
            let value = match opt.kind {
                config::Kind::Layouts => json!([value, current("input:kb_variant")]),
                _ => value,
            };
            if !opt.exact_readback(&value) {
                approximate.insert(opt.id);
            }
            values.insert(opt.id.to_owned(), opt.observed(&value));
        }
        let autoreload = current("misc:disable_autoreload").is_some_and(|v| v != true);
        Ok(LiveOptions {
            values,
            approximate,
            autoreload,
        })
    }

    fn read(&mut self, adopt: bool) -> Result<(), String> {
        self.write_blocked = None;
        let options = self.read_options()?;
        self.observed.options = options.values;
        self.observed.autoreload = options.autoreload;
        if self.group.shortcuts {
            self.observed.binds = self
                .hypr
                .json("binds")?
                .as_array()
                .cloned()
                .unwrap_or_default();
            self.observed.devices = self.hypr.json("devices")?;
            self.observed.layout = layout(
                &self.observed.devices,
                self.observed.options[SHORTCUTS_BY_SYMBOL] == true,
            );
            if self
                .cached_labels
                .as_ref()
                .is_none_or(|(cached, _)| *cached != self.observed.layout)
            {
                let labels = self.keys().map(|k| key_labels(&k)).unwrap_or_default();
                self.cached_labels = Some((self.observed.layout.clone(), labels));
            }
            self.observed.touch_displays.clear();
            self.observed.touch_error = None;
            if !self.observed.touchscreens().is_empty() {
                match self.hypr.json("monitors") {
                    Ok(Value::Array(displays)) => {
                        self.observed.touch_displays = displays
                            .into_iter()
                            .filter(|m| {
                                m["disabled"] != true
                                    && m["name"].as_str().is_some_and(|name| !name.is_empty())
                            })
                            .collect();
                    }
                    Ok(_) => {
                        self.observed.touch_error = Some("No display list was reported".into())
                    }
                    Err(error) => self.observed.touch_error = Some(error),
                }
            }
        }
        if self.group.rules {
            let list = |what| {
                self.hypr.json(what).and_then(|v| match v {
                    Value::Array(items) => Ok(items),
                    _ => Err(format!("Hyprland did not report a {what} list")),
                })
            };
            self.observed.workspace_rules = list("workspacerules")?;
            self.observed.monitors = list("monitors")?;
            self.observed.workspaces = list("workspaces")?;
            self.observed.clients = list("clients")?;
        }
        if !self.main_path().exists() {
            self.write_blocked = Some(format!(
                "Settings saves {} settings only in a Lua hyprland.lua configuration",
                self.group.name
            ));
        }
        self.observed.file = match self.read_file() {
            Ok(file) => Some(file),
            Err(message) => {
                self.write_blocked = Some(message);
                None
            }
        };
        self.saved = match fs::read_to_string(&self.saved_path) {
            Ok(text) => Some(
                toml::from_str(&text).map_err(|e| format!("{}: {e}", self.saved_path.display()))?,
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.saved = self.observed.file.as_ref().map(|file| self.system(file));
                return Ok(());
            }
            Err(e) => return Err(format!("{}: {e}", self.saved_path.display())),
        };
        if adopt {
            self.adopt_observed(&options.approximate)?;
        }
        Ok(())
    }

    pub fn refresh(&mut self) -> Result<(), String> {
        self.refresh_snapshot(true)
    }

    fn refresh_snapshot(&mut self, adopt: bool) -> Result<(), String> {
        let result = self.read(adopt);
        self.error = result.as_ref().err().cloned();
        result
    }

    /// Start managing only after a successful live read.
    pub fn manage(&mut self) -> Result<(), String> {
        self.refresh()?;
        if !self.saved_path.try_exists().map_err(|e| e.to_string())? {
            self.save(
                self.saved
                    .as_ref()
                    .ok_or("Compositor configuration cannot be detected")?,
            )?;
        }
        Ok(())
    }

    fn system(&self, file: &File) -> Saved {
        Saved {
            options: self.observed.options.clone(),
            disabled: file.disabled.clone(),
            shortcuts: file.shortcuts.clone(),
            rules: file.rules.clone(),
            env: file.env.clone(),
            window_rules: file.window_rules.clone(),
        }
    }

    fn save(&self, saved: &Saved) -> Result<(), String> {
        let text = toml::to_string(saved).map_err(|e| e.to_string())?;
        atomic_write(&self.saved_path, text.as_bytes())
    }

    fn conflicts(&self) -> Vec<String> {
        let (Some(saved), Some(file)) = (&self.saved, &self.observed.file) else {
            return vec![];
        };
        let mut ids: Vec<String> = self
            .group
            .options
            .iter()
            .filter(
                |o| match (saved.options.get(o.id), self.observed.options.get(o.id)) {
                    (Some(a), Some(b)) => !same(a, b),
                    _ => false,
                },
            )
            .map(|o| o.id.to_owned())
            .collect();
        if saved.disabled != file.disabled || saved.shortcuts != file.shortcuts {
            ids.push("keyboard-shortcuts".into());
        }
        if saved.rules != file.rules {
            ids.push("workspaces".into());
        }
        if saved.window_rules != file.window_rules {
            ids.push("window-rules".into());
        }
        if saved.env != file.env {
            ids.push("environment".into());
        }
        ids
    }

    pub fn state(&self) -> Value {
        let keys = self.group.shortcuts.then(|| self.keys()).flatten();
        let keys = keys.as_ref();
        let saved = self.saved.as_ref();
        let mice = self.observed.devices["mice"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let names = |touchpad: bool| {
            mice.iter()
                .filter_map(|m| m["name"].as_str())
                .filter(|n| n.contains("touchpad") == touchpad)
                .collect::<Vec<_>>()
        };
        let labels = if self.group.shortcuts {
            self.cached_labels
                .as_ref()
                .filter(|(cached, _)| *cached == self.observed.layout)
                .map(|(_, labels)| labels.clone())
                .unwrap_or_else(|| keys.map(key_labels).unwrap_or_default())
        } else {
            BTreeMap::new()
        };
        json!({
            "options": saved.map(|s| &s.options).unwrap_or(&self.observed.options),
            "system": self.observed.options,
            "saved": saved.map(|s| &s.options),
            "conflict": !self.conflicts().is_empty(),
            "conflicts": self.conflicts(),
            "saved_shortcuts": saved.map(|s| &s.shortcuts),
            "system_shortcuts": self.observed.file.as_ref().map(|f| &f.shortcuts),
            "disabled": saved.map(|s| s.disabled.iter().map(|k| caps(k, keys)).collect::<Vec<_>>()),
            "custom": saved.map(|s| s.shortcuts.iter().map(|c| {
                let mut entry = caps(&c.keys, keys);
                entry["action"] = json!(c.action);
                entry["command"] = json!(c.command);
                entry["description"] = json!(c.description);
                entry["release"] = json!(c.release);
                entry
            }).collect::<Vec<_>>()),
            "shortcuts": if self.group.shortcuts {
                self.shortcuts(keys)
            } else {
                Vec::new()
            },
            "key_labels": labels,
            "layout": self.observed.layout.layout,
            "mice": names(false),
            "touchpads": names(true),
            "touchscreens": self.observed.touchscreens(),
            "touch_displays": self.observed.touch_displays.iter().map(monitor).collect::<Vec<_>>(),
            "touch_error": self.observed.touch_error,
            "recording": self.recording,
            "rules": saved.map(|s| &s.rules),
            "system_rules": self.observed.file.as_ref().map(|f| &f.rules),
            "live_rules": self.live_rules(),
            "monitors": self.observed.monitors.iter().map(monitor).collect::<Vec<_>>(),
            "workspaces": self.observed.workspaces.iter().map(|w| json!({
                "id": w["id"], "name": w["name"], "monitor": w["monitor"],
                "windows": w["windows"], "persistent": w["ispersistent"],
            })).collect::<Vec<_>>(),
            "window_rules": saved.map(|s| &s.window_rules),
            "system_window_rules": self.observed.file.as_ref().map(|f| &f.window_rules),
            "windows": self.windows(),
            "env": saved.map(|s| &s.env),
            "system_env": self.observed.file.as_ref().map(|f| &f.env),
            "reserved_env": window::RESERVED,
            "write_blocked": self.write_blocked,
            "error": self.error,
        })
    }

    /// Open windows, one per app class, for choosing what a window rule matches.
    fn windows(&self) -> Vec<Value> {
        let mut seen = std::collections::BTreeSet::new();
        self.observed
            .clients
            .iter()
            .filter(|c| c["mapped"] != false)
            .filter_map(|c| {
                let class = c["class"].as_str().filter(|c| !c.is_empty())?;
                seen.insert(class.to_owned())
                    .then(|| json!({"class": class, "title": c["title"]}))
            })
            .collect()
    }

    pub fn setting_value(&self, id: &str) -> Value {
        match self.group.option(id) {
            Some(_) => self.state()["options"][id].clone(),
            None => self.state(),
        }
    }

    pub fn touchscreen_unavailable(&self) -> Option<&str> {
        if self.observed.touchscreens().is_empty() {
            Some("No touchscreen detected")
        } else {
            self.observed.touch_error.as_deref()
        }
    }

    fn validate_touch_target(&self, value: &Value) -> Result<(), String> {
        if let Some(reason) = self.touchscreen_unavailable() {
            return Err(format!("Unavailable:{reason}"));
        }
        if matches!(value.as_str(), Some("[[Auto]]" | ""))
            || self
                .observed
                .touch_displays
                .iter()
                .any(|m| &m["name"] == value)
        {
            Ok(())
        } else {
            Err(invalid("Choose a connected display"))
        }
    }

    fn finish(&mut self, result: Result<(), String>) -> Result<Value, String> {
        let _ = self.refresh_snapshot(result.is_ok());
        if let Err(message) = &result
            && !message.starts_with("InvalidArgument:")
            && !message.starts_with("Conflict:")
        {
            self.error = Some(message.clone());
        }
        result.map(|_| self.state())
    }

    pub fn set(&mut self, id: &str, input: &str) -> Result<Value, String> {
        let result = self.apply(id, input).and_then(|()| self.manage());
        self.finish(result)
    }

    pub fn resolve(&mut self, source: &str) -> Result<Value, String> {
        let result = (|| {
            self.refresh_snapshot(false)?;
            let file = self
                .observed
                .file
                .clone()
                .ok_or_else(|| self.write_blocked.clone().unwrap_or_default())?;
            match source {
                "system" => {
                    let saved = self.system(&file);
                    // The owned file loads last, so a stale value in it would return on reload.
                    let mut owned = file.clone();
                    let mut stale = false;
                    for (id, value) in owned.options.iter_mut() {
                        if let Some(live) = saved.options.get(id).filter(|v| !v.is_null())
                            && !same(value, live)
                        {
                            *value = live.clone();
                            stale = true;
                        }
                    }
                    if stale {
                        if let Some(reason) = &self.write_blocked {
                            return Err(reason.clone());
                        }
                        self.write_files(&owned, None, &saved, false)?;
                    }
                    self.save(&saved)
                }
                "settings" => {
                    if let Some(reason) = &self.write_blocked {
                        return Err(reason.clone());
                    }
                    let saved = self.saved.clone().ok_or("Nothing is saved yet")?;
                    if let Some((output, live)) = saved
                        .options
                        .get(TOUCH_OUTPUT)
                        .zip(self.observed.options.get(TOUCH_OUTPUT))
                        && !same(output, live)
                    {
                        self.validate_touch_target(output)?;
                    }
                    self.write(saved, file)
                }
                _ => Err(invalid("Unknown resolution")),
            }
        })();
        self.finish(result)
    }
}

#[cfg(test)]
mod tests;
