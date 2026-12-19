//! Owns display reconciliation and every write. All interfaces go through here.
use crate::{
    brightness::BrightnessBackend,
    files::atomic_write,
    hyprland::{Compositor, Monitor},
    model::{
        Mode, Prefs, RISKY, confirmed, differences, format_mode, live_statement, lua_value, modes,
        scale_options, validate,
    },
    rules::{RuleFile, parse},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

pub const OUTPUT: &str = "display.output";
pub const BRIGHTNESS: &str = "display.5d419889";
pub const CM: &str = "display.af8e280d";
pub const HDR: &str = "display.0ce92088";
pub const SCALE: &str = "display.12e2ed4d";
pub const RESOLUTION: &str = "display.44f6b9b0";
pub const REFRESH: &str = "display.34d8396d";
pub const TRANSFORM: &str = "display.9843ad76";
pub const LAYOUT: &str = "display.7cb5dc06";
pub const DETECT: &str = "display.15697afc";
pub const POSITION: &str = "display.position";
pub const BIT_DEPTH: &str = "display.91720250";
pub const VRR: &str = "display.2d80c2c4";
pub const DESKTOP_MODE: &str = "display.3b3ebb60";
pub const SIGNAL_MODE: &str = "display.761b7ac8";
pub const COLOR_SPACE: &str = "display.3278abf9";
pub const DEVICE: &str = "display.device";

/// Advanced rule fields that map one setting directly to one Hyprland field.
const DIRECT: &[(&str, &str)] = &[
    (POSITION, "position"),
    (SCALE, "scale"),
    (TRANSFORM, "transform"),
    (CM, "cm"),
    (BIT_DEPTH, "bitdepth"),
    (VRR, "vrr"),
    ("display.sdr-eotf", "sdr_eotf"),
    ("display.icc", "icc"),
    ("display.reserved-area", "reserved_area"),
    ("display.supports-wide-color", "supports_wide_color"),
    ("display.supports-hdr", "supports_hdr"),
    ("display.sdrbrightness", "sdrbrightness"),
    ("display.sdrsaturation", "sdrsaturation"),
    ("display.sdr-min-luminance", "sdr_min_luminance"),
    ("display.sdr-max-luminance", "sdr_max_luminance"),
    ("display.min-luminance", "min_luminance"),
    ("display.max-luminance", "max_luminance"),
    ("display.max-avg-luminance", "max_avg_luminance"),
];
const READ_ONLY: &[&str] = &[OUTPUT, DESKTOP_MODE, SIGNAL_MODE, COLOR_SPACE, DEVICE];

pub fn is_display_setting(id: &str) -> bool {
    DIRECT.iter().any(|(setting, _)| *setting == id)
        || READ_ONLY.contains(&id)
        || [BRIGHTNESS, HDR, RESOLUTION, REFRESH, LAYOUT, DETECT].contains(&id)
}

fn invalid(message: &str) -> String {
    format!("InvalidArgument:{message}")
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    output: String,
    value: String,
    #[serde(default)]
    confirm_seconds: u64,
}

struct Pending {
    output: String,
    changes: Vec<(String, String)>,
    previous: Vec<(String, String)>,
    deadline: Instant,
}

pub struct DisplayManager<C> {
    compositor: C,
    config_dir: PathBuf,
    saved_path: PathBuf,
    saved: BTreeMap<String, Prefs>,
    outputs: Vec<Monitor>,
    rules: RuleFile,
    write_blocked: Option<String>,
    pending: Option<Pending>,
    error: Option<String>,
    restore_error: Option<String>,
    brightness: BrightnessBackend,
    readback_timeout: Duration,
}

mod snapshot;

impl<C: Compositor> DisplayManager<C> {
    /// `saved_path` holds Settings' values; `config_dir` is the Hyprland config directory.
    pub fn new(compositor: C, config_dir: PathBuf, saved_path: PathBuf) -> Self {
        Self {
            compositor,
            config_dir,
            saved_path,
            saved: BTreeMap::new(),
            outputs: vec![],
            rules: RuleFile::default(),
            write_blocked: None,
            pending: None,
            error: None,
            restore_error: None,
            brightness: BrightnessBackend::default(),
            readback_timeout: Duration::from_secs(5),
        }
    }

    fn monitor(&self, name: &str) -> Result<&Monitor, String> {
        self.outputs
            .iter()
            .find(|m| m.name == name)
            .ok_or_else(|| invalid("Unknown display"))
    }

    fn resolve_mode(&self, monitor: &Monitor, value: &str) -> Result<String, String> {
        if value == "preferred" {
            return Ok(value.into());
        }
        let (width, height) = value
            .split_once('x')
            .and_then(|(w, h)| Some((w.parse::<i64>().ok()?, h.parse::<i64>().ok()?)))
            .ok_or_else(|| invalid("Use WIDTHxHEIGHT or preferred"))?;
        if !(1..=32768).contains(&width) || !(1..=32768).contains(&height) {
            return Err(invalid("Width and height must be between 1 and 32768"));
        }
        let distance = |m: &crate::model::Mode| {
            (i128::from(m.width) - i128::from(width)).pow(2)
                + (i128::from(m.height) - i128::from(height)).pow(2)
        };
        let available = modes(monitor);
        let nearest = available
            .iter()
            .min_by_key(|m| distance(m))
            .ok_or_else(|| invalid("This display reports no supported modes"))?;
        let candidates = available
            .iter()
            .filter(|m| m.width == nearest.width && m.height == nearest.height)
            .collect::<Vec<_>>();
        let keeps_rate = candidates
            .iter()
            .find(|m| (m.refresh - monitor.refresh_rate).abs() < 0.1);
        keeps_rate
            .or(candidates.first())
            .map(|m| format_mode(**m))
            .ok_or_else(|| invalid("This display does not offer that resolution"))
    }

    /// Translates a setting value into rule field changes.
    fn changes(
        &self,
        id: &str,
        monitor: &Monitor,
        value: &str,
    ) -> Result<Vec<(String, String)>, String> {
        if let Some((_, field)) = DIRECT.iter().find(|(setting, _)| *setting == id) {
            return Ok(vec![((*field).to_owned(), value.to_owned())]);
        }
        Ok(match id {
            RESOLUTION => vec![("mode".into(), self.resolve_mode(monitor, value)?)],
            REFRESH => {
                let refresh = value
                    .parse::<f64>()
                    .map_err(|_| invalid("Use a refresh rate in Hz"))?;
                vec![(
                    "mode".into(),
                    format_mode(Mode {
                        width: monitor.width,
                        height: monitor.height,
                        refresh,
                    }),
                )]
            }
            HDR => match value {
                "true" => vec![("cm".into(), "hdr".into())],
                "false" => vec![("cm".into(), "srgb".into())],
                _ => return Err(invalid("Use true or false")),
            },
            LAYOUT => match value {
                "extend" => vec![
                    ("disabled".into(), "false".into()),
                    ("mirror".into(), String::new()),
                ],
                "disable" => vec![("disabled".into(), "true".into())],
                _ => {
                    let target = value
                        .strip_prefix("mirror:")
                        .ok_or_else(|| invalid("Use extend, disable, or mirror:<display>"))?;
                    vec![
                        ("disabled".into(), "false".into()),
                        ("mirror".into(), target.to_owned()),
                    ]
                }
            },
            _ => return Err(invalid("This display setting cannot be written")),
        })
    }

    /// The compositor must always keep one output that shows a desktop of its own.
    fn guard_active(&self, monitor: &Monitor, changes: &[(String, String)]) -> Result<(), String> {
        let leaves = changes.iter().any(|(field, value)| {
            (field == "disabled" && value == "true") || (field == "mirror" && !value.is_empty())
        });
        if !leaves {
            return Ok(());
        }
        let others = self
            .outputs
            .iter()
            .filter(|m| m.name != monitor.name && !m.disabled && m.mirror_of == "none")
            .count();
        if others == 0 {
            return Err(invalid("At least one display must stay in use"));
        }
        let id = monitor.id.to_string();
        if self.outputs.iter().any(|m| m.mirror_of == id) {
            return Err(invalid("Another display is mirroring this one"));
        }
        Ok(())
    }

    fn apply_live(&mut self, name: &str, changes: &[(String, String)]) -> Result<(), String> {
        let global = if changes.iter().any(|(f, v)| f == "vrr" && v.is_empty()) {
            self.compositor.global_vrr()?
        } else {
            0
        };
        if let Some(code) = live_statement(name, changes, global) {
            self.compositor.eval(&code)?;
        }
        Ok(())
    }

    /// Modesets are asynchronous, so readback is polled up to a deadline.
    fn wait_for(&mut self, name: &str, changes: &[(String, String)]) -> Result<(), String> {
        let started = Instant::now();
        loop {
            self.read_outputs()?;
            let monitor = self.monitor(name)?.clone();
            let observed = self.observed(&monitor);
            let missing = changes
                .iter()
                .find(|(field, value)| !confirmed(field, value, &observed, &monitor));
            let Some((field, _)) = missing else {
                return Ok(());
            };
            if started.elapsed() >= self.readback_timeout {
                return Err(format!("Hyprland readback does not confirm {field}"));
            }
            thread::sleep(Duration::from_millis(100));
        }
    }

    /// Writes only this output's rule, then records the readback as the saved value.
    fn commit(&mut self, name: &str, changes: &[(String, String)]) -> Result<(), String> {
        let monitor = self.monitor(name)?.clone();
        let path = self.rules_path();
        let current = match fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.to_string()),
        };
        let file = parse(current.as_deref().unwrap_or(""))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let observed = self.observed(&monitor);
        let initial = ["mode", "position", "scale"]
            .iter()
            .filter(|field| !monitor.disabled || **field != "position")
            .filter_map(|field| {
                lua_value(field, observed.get(*field)?).map(|v| ((*field).to_owned(), v))
            })
            .collect::<Vec<_>>();
        let edits = changes
            .iter()
            .map(|(field, value)| (field.clone(), lua_value(field, value)))
            .collect::<Vec<_>>();
        let text = file.with_changes(name, &monitor.description, &initial, &edits);
        parse(&text).map_err(|e| format!("Generated an invalid rule: {e}"))?;
        if let Some(previous) = &current {
            let backup = path.with_file_name("monitors.lua.remya-backup");
            if !backup.exists() {
                atomic_write(&backup, previous.as_bytes())?;
            }
        }
        atomic_write(&path, text.as_bytes())?;
        let result = (|| {
            self.load_rules()?;
            // Non-readable fields and fresh geometry come from the file just written.
            self.read_outputs()?;
            let monitor = self.monitor(name)?;
            let mut saved = self.saved.clone();
            saved.insert(name.to_owned(), self.observed(monitor));
            self.write_saved(&saved)?;
            self.saved = saved;
            Ok(())
        })();
        if let Err(error) = result {
            let restored = match current {
                Some(previous) => atomic_write(&path, previous.as_bytes()),
                None => fs::remove_file(&path).map_err(|e| e.to_string()),
            };
            if let Err(failure) = restored.and_then(|()| self.load_rules()) {
                let error = format!("{error}; restoring monitors.lua also failed: {failure}");
                self.restore_error = Some(error.clone());
                return Err(error);
            }
            return Err(error);
        }
        Ok(())
    }

    fn revert_live(&mut self, name: &str, previous: &[(String, String)]) -> Result<(), String> {
        self.apply_live(name, previous)?;
        self.wait_for(name, previous)
    }

    fn apply(
        &mut self,
        name: &str,
        changes: Vec<(String, String)>,
        confirm: u64,
    ) -> Result<(), String> {
        if let Some(reason) = &self.write_blocked {
            return Err(reason.clone());
        }
        if self.pending.is_some() {
            return Err("Keep or revert the previous display change first".into());
        }
        let monitor = self.monitor(name)?.clone();
        for (field, value) in &changes {
            validate(field, value, &monitor, &self.outputs)?;
        }
        self.guard_active(&monitor, &changes)?;
        let observed = self.observed(&monitor);
        let previous = changes
            .iter()
            .map(|(field, _)| {
                (
                    field.clone(),
                    observed.get(field).cloned().unwrap_or_default(),
                )
            })
            .collect::<Vec<_>>();
        let unmanaged = !self.saved_path.try_exists().map_err(|e| e.to_string())?;
        if let Err(error) = self
            .apply_live(name, &changes)
            .and_then(|()| self.wait_for(name, &changes))
        {
            return Err(self.with_revert(name, &previous, error));
        }
        let risky = changes.iter().any(|(f, _)| RISKY.contains(&f.as_str()));
        if risky && confirm > 0 {
            if unmanaged && let Err(error) = self.write_saved(&self.saved) {
                return Err(self.with_revert(name, &previous, error));
            }
            self.pending = Some(Pending {
                output: name.to_owned(),
                changes,
                previous,
                deadline: Instant::now() + Duration::from_secs(confirm.min(60)),
            });
            return Ok(());
        }
        if let Err(error) = self.commit(name, &changes) {
            return Err(self.with_revert(name, &previous, error));
        }
        self.restore_error = None;
        Ok(())
    }

    fn with_revert(&mut self, name: &str, previous: &[(String, String)], error: String) -> String {
        match self.revert_live(name, previous) {
            Ok(()) => error,
            Err(revert) => {
                let error = format!("{error}; restoring the previous value also failed: {revert}");
                self.restore_error = Some(error.clone());
                error
            }
        }
    }

    /// `Set` for every display setting. The value is a JSON request naming the output.
    pub fn set(&mut self, id: &str, value: &str) -> Result<Value, String> {
        if id == DETECT {
            if value != "detect" {
                return Err(invalid("Use detect"));
            }
            self.brightness.forget_detection();
            self.manage()?;
            return Ok(self.state());
        }
        if READ_ONLY.contains(&id) {
            return Err(invalid("This display value is read-only"));
        }
        let request: Request = serde_json::from_str(value)
            .map_err(|_| invalid("Expected JSON with output and value"))?;
        self.refresh()?;
        if id == BRIGHTNESS {
            self.set_output_brightness(&request.output, &request.value)?;
            return Ok(self.brightness_state());
        }
        let monitor = self.monitor(&request.output)?.clone();
        let changes = self.changes(id, &monitor, &request.value)?;
        self.apply(&request.output, changes, request.confirm_seconds)?;
        self.error = None;
        Ok(self.state())
    }

    pub fn resolve(&mut self, source: &str) -> Result<Value, String> {
        match source {
            "keep" => {
                let pending = self
                    .pending
                    .take()
                    .ok_or_else(|| invalid("No pending change"))?;
                if let Err(error) = self.commit(&pending.output, &pending.changes) {
                    return Err(self.with_revert(&pending.output, &pending.previous, error));
                }
                self.restore_error = None;
            }
            "revert" => {
                if self.pending.is_none() {
                    return Err(invalid("No pending change"));
                }
                self.revert_pending()?;
            }
            "system" => {
                self.require_no_pending()?;
                self.refresh_snapshot(false)?;
                let mut saved = self.saved.clone();
                for monitor in &self.outputs {
                    saved.insert(monitor.name.clone(), self.observed(monitor));
                }
                self.write_saved(&saved)?;
                self.saved = saved;
                self.restore_error = None;
            }
            "settings" => {
                self.require_no_pending()?;
                self.refresh_snapshot(false)?;
                if let Some(reason) = &self.write_blocked {
                    return Err(reason.clone());
                }
                for monitor in self.outputs.clone() {
                    let Some(saved) = self.saved.get(&monitor.name).cloned() else {
                        continue;
                    };
                    let changes = differences(&saved, &self.observed(&monitor))
                        .into_iter()
                        .map(|field| {
                            let value = saved.get(&field).cloned().unwrap_or_default();
                            (field, value)
                        })
                        .collect::<Vec<_>>();
                    if !changes.is_empty() {
                        self.apply(&monitor.name, changes, 0)?;
                    }
                }
            }
            _ => return Err(invalid("Unknown resolution")),
        }
        self.manage()?;
        self.error = None;
        self.refresh()?;
        Ok(self.state())
    }

    fn require_no_pending(&self) -> Result<(), String> {
        if self.pending.is_some() {
            return Err("Keep or revert the previous display change first".into());
        }
        Ok(())
    }

    pub fn pending_expired(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|p| Instant::now() >= p.deadline)
    }

    /// Restores the previous live values when a confirmation was never given.
    pub fn revert_pending(&mut self) -> Result<(), String> {
        let Some(pending) = self.pending.take() else {
            return Ok(());
        };
        let result = self.revert_live(&pending.output, &pending.previous);
        if let Err(error) = &result {
            self.restore_error = Some(error.clone());
        }
        self.error.clone_from(&self.restore_error);
        result
    }

    pub fn error(&self) -> Option<&String> {
        self.error.as_ref()
    }

    pub fn brightness_state(&mut self) -> Value {
        let names = self
            .outputs
            .iter()
            .map(|m| m.name.clone())
            .collect::<Vec<_>>();
        let active = self
            .outputs
            .iter()
            .filter(|m| !m.disabled)
            .map(|m| m.name.clone())
            .collect::<Vec<_>>();
        let values = active
            .iter()
            .map(|name| self.brightness.read(name, &names))
            .collect::<Vec<_>>();
        json!({"outputs": values})
    }

    pub fn output_brightness(&mut self, output: &str) -> Result<Value, String> {
        if self.outputs.is_empty() {
            self.read_outputs()?;
        }
        self.monitor(output)?;
        let names = self
            .outputs
            .iter()
            .map(|m| m.name.clone())
            .collect::<Vec<_>>();
        serde_json::to_value(self.brightness.read(output, &names)).map_err(|e| e.to_string())
    }

    /// Kernel events must not wake or probe external DDC/CI displays.
    pub fn backlight_state(&self) -> Value {
        let names = self
            .outputs
            .iter()
            .map(|m| m.name.clone())
            .collect::<Vec<_>>();
        let outputs = self
            .outputs
            .iter()
            .filter(|m| !m.disabled)
            .filter_map(|m| self.brightness.read_backlight(&m.name, &names))
            .collect::<Vec<_>>();
        json!({"outputs": outputs})
    }

    pub fn set_output_brightness(&mut self, output: &str, value: &str) -> Result<Value, String> {
        let percent = value
            .parse::<u32>()
            .map_err(|_| invalid("Brightness must be 0 to 100"))?;
        self.write_output_brightness(output, percent, false)
    }

    pub fn set_automatic_brightness(
        &mut self,
        output: &str,
        percent: u32,
    ) -> Result<Value, String> {
        self.write_output_brightness(output, percent, true)
    }

    pub fn forget_automatic(&mut self) {
        self.brightness.forget_automatic();
    }

    pub fn outputs(&self) -> &[Monitor] {
        &self.outputs
    }

    fn write_output_brightness(
        &mut self,
        output: &str,
        percent: u32,
        automatic: bool,
    ) -> Result<Value, String> {
        if percent > 100 {
            return Err(invalid("Brightness must be 0 to 100"));
        }
        if self.outputs.is_empty() {
            self.read_outputs()?;
        }
        self.monitor(output)?;
        let names = self
            .outputs
            .iter()
            .map(|m| m.name.clone())
            .collect::<Vec<_>>();
        let actual = if automatic {
            self.brightness.set_automatic(output, &names, percent)?
        } else {
            self.brightness.set(output, &names, percent)?
        };
        let mut response = json!(actual);
        response["outputs"] = json!([actual]);
        Ok(response)
    }

    /// The value one setting reports for each connected output.
    pub fn setting_value(&self, id: &str) -> Value {
        let mut values = serde_json::Map::new();
        for monitor in &self.outputs {
            let prefs = self.observed(monitor);
            let value = if let Some((_, field)) = DIRECT.iter().find(|(s, _)| *s == id) {
                json!(prefs.get(*field))
            } else {
                match id {
                    RESOLUTION => json!(format!("{}x{}", monitor.width, monitor.height)),
                    REFRESH => json!(monitor.refresh_rate),
                    HDR => json!(["hdr", "hdredid"].contains(&prefs["cm"].as_str())),
                    LAYOUT => json!(if monitor.disabled {
                        "disable".to_owned()
                    } else if prefs["mirror"].is_empty() {
                        "extend".to_owned()
                    } else {
                        format!("mirror:{}", prefs["mirror"])
                    }),
                    DESKTOP_MODE => json!(logical_size(monitor)),
                    SIGNAL_MODE => json!(signal_mode(monitor)),
                    COLOR_SPACE => json!(color_space(monitor)),
                    DEVICE => json!(monitor.description),
                    _ => Value::Null,
                }
            };
            values.insert(monitor.name.clone(), value);
        }
        Value::Object(values)
    }

    pub fn state(&self) -> Value {
        let pending = self.pending.as_ref();
        let outputs = self
            .outputs
            .iter()
            .map(|monitor| {
                let observed = self.observed(monitor);
                let saved = self.saved.get(&monitor.name);
                let conflict_fields = match (pending, saved) {
                    (None, Some(saved)) => differences(saved, &observed),
                    _ => vec![],
                };
                let mut values = observed;
                if let Some(p) = pending.filter(|p| p.output == monitor.name) {
                    values.extend(p.changes.iter().cloned());
                }
                let current = scale_options(monitor.width, monitor.height);
                json!({
                    "name": monitor.name,
                    "description": monitor.description,
                    "make": monitor.make,
                    "model": monitor.model,
                    "serial": monitor.serial,
                    "physical_width": monitor.physical_width,
                    "physical_height": monitor.physical_height,
                    "width": monitor.width,
                    "height": monitor.height,
                    "refresh_rate": monitor.refresh_rate,
                    "x": monitor.x,
                    "y": monitor.y,
                    "scale": monitor.scale,
                    "transform": monitor.transform,
                    "disabled": monitor.disabled,
                    "vrr_active": monitor.vrr,
                    "format": monitor.current_format,
                    "desktop_mode": logical_size(monitor),
                    "signal_mode": signal_mode(monitor),
                    "color_space": color_space(monitor),
                    "modes": modes(monitor).iter().map(|m| json!({
                        "width": m.width, "height": m.height, "refresh": m.refresh,
                    })).collect::<Vec<_>>(),
                    "scale_options": current,
                    "hdr_capable": monitor.hardware_details.hdr,
                    "wide_gamut_capable": monitor.hardware_details.bt2020
                        || monitor.hardware_details.chroma
                        || monitor.hardware_details.hdr,
                    "vrr_capable": monitor.hardware_details.vrr_capable,
                    "values": values,
                    "saved": saved,
                    "conflict_fields": conflict_fields,
                })
            })
            .collect::<Vec<_>>();
        json!({
            "outputs": outputs,
            "conflict": outputs.iter().any(|o| {
                o["conflict_fields"].as_array().is_some_and(|f| !f.is_empty())
            }),
            "pending": pending.map(|p| json!({
                "output": p.output,
                "fields": p.changes.iter().map(|(f, _)| f).collect::<Vec<_>>(),
                "remaining_ms": p.deadline.saturating_duration_since(Instant::now()).as_millis() as u64,
            })),
            "write_blocked": self.write_blocked,
            "rules_path": self.rules_path(),
            "error": self.error,
        })
    }
}

fn logical_size(monitor: &Monitor) -> String {
    if monitor.disabled || monitor.scale <= 0.0 {
        return "Not in use".into();
    }
    let (width, height) = if monitor.transform % 2 == 1 {
        (monitor.height, monitor.width)
    } else {
        (monitor.width, monitor.height)
    };
    format!(
        "{} × {} logical pixels",
        (width as f64 / monitor.scale).round() as i64,
        (height as f64 / monitor.scale).round() as i64
    )
}

fn signal_mode(monitor: &Monitor) -> String {
    if monitor.disabled {
        return "Not in use".into();
    }
    format!(
        "{} × {} at {:.2} Hz",
        monitor.width, monitor.height, monitor.refresh_rate
    )
}

fn color_space(monitor: &Monitor) -> String {
    if monitor.disabled {
        return "Not in use".into();
    }
    format!(
        "Preset: {}\nFormat: {}",
        monitor.color_management_preset, monitor.current_format
    )
}

#[cfg(test)]
mod tests;
