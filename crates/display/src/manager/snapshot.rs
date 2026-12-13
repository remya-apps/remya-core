//! Reading display preferences and reconciling the saved snapshot.
use super::DisplayManager;
use crate::{
    atomic_write,
    hyprland::{Compositor, Monitor},
    model::{FIELDS, Prefs, differences, observe, validate},
    rules::{RuleFile, parse},
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

fn loads_monitors_file(dir: &Path, depth: usize) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            return depth > 0 && loads_monitors_file(&path, depth - 1);
        }
        if path.extension().is_none_or(|e| e != "lua") || path.ends_with("monitors.lua") {
            return false;
        }
        fs::read_to_string(&path).is_ok_and(|text| {
            text.lines().any(|line| {
                let code = line.split("--").next().unwrap_or("");
                code.contains("require(\"monitors\")")
                    || code.contains("require('monitors')")
                    || code.contains("require \"monitors\"")
                    || code.contains("monitors.lua")
            })
        })
    })
}

impl<C: Compositor> DisplayManager<C> {
    pub(super) fn rules_path(&self) -> PathBuf {
        self.config_dir.join("monitors.lua")
    }

    pub(super) fn load_rules(&mut self) -> Result<(), String> {
        self.write_blocked = None;
        self.rules = RuleFile::default();
        if !self.compositor.uses_lua_config()? {
            self.write_blocked =
                Some("Display changes need a Lua Hyprland configuration (hyprland.lua)".into());
            return Ok(());
        }
        let path = self.rules_path();
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        match parse(&text) {
            Ok(file) => self.rules = file,
            Err(error) => {
                self.write_blocked = Some(format!(
                    "{} contains content Settings cannot safely edit ({error})",
                    path.display()
                ));
                return Ok(());
            }
        }
        if !loads_monitors_file(&self.config_dir, 4) {
            self.write_blocked = Some(format!(
                "Your Hyprland configuration does not load {}; add require(\"monitors\") to hyprland.lua",
                path.display()
            ));
        }
        Ok(())
    }

    pub(super) fn read_saved(&self) -> Result<Option<BTreeMap<String, Prefs>>, String> {
        let text = match fs::read_to_string(&self.saved_path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", self.saved_path.display())),
        };
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct File {
            version: i64,
            #[serde(default)]
            outputs: BTreeMap<String, Prefs>,
        }
        let file: File =
            toml::from_str(&text).map_err(|e| format!("{}: {e}", self.saved_path.display()))?;
        if file.version != 1
            || file
                .outputs
                .values()
                .any(|p| p.keys().any(|k| !FIELDS.contains(&k.as_str())))
        {
            return Err("Invalid display configuration".into());
        }
        Ok(Some(file.outputs))
    }

    pub(super) fn write_saved(&self, saved: &BTreeMap<String, Prefs>) -> Result<(), String> {
        let text =
            toml::to_string(&json!({"version": 1, "outputs": saved})).map_err(|e| e.to_string())?;
        atomic_write(&self.saved_path, text.as_bytes())
    }

    pub(super) fn observed(&self, monitor: &Monitor) -> Prefs {
        observe(
            monitor,
            self.rules.find(&monitor.name, &monitor.description),
            &self.outputs,
        )
    }

    pub(super) fn read_outputs(&mut self) -> Result<(), String> {
        let outputs = self.compositor.monitors()?;
        if outputs.is_empty() {
            return Err("Hyprland reports no displays".into());
        }
        // Waking outputs can briefly report an empty geometry; that is not a preference.
        if outputs
            .iter()
            .any(|m| !m.disabled && m.dpms_status && (m.width <= 0 || m.height <= 0))
        {
            return Err("Display readback is temporarily invalid".into());
        }
        let names = |list: &[Monitor]| list.iter().map(|m| m.name.clone()).collect::<Vec<_>>();
        if names(&outputs) != names(&self.outputs) {
            self.brightness.forget_detection();
        }
        self.outputs = outputs;
        Ok(())
    }

    fn reconcile(&mut self, adopt: bool) -> Result<(), String> {
        self.read_outputs()?;
        self.load_rules()?;
        let loaded = self.read_saved()?;
        let existed = loaded.is_some();
        let mut saved = loaded.unwrap_or_default();
        let mut changed = false;
        if self.pending.is_some() || self.restore_error.is_some() {
            if existed {
                self.saved = saved;
            }
            return Ok(());
        }
        if existed {
            self.saved.clone_from(&saved);
        }
        for monitor in &self.outputs {
            let observed = self.observed(monitor);
            if !existed {
                saved.insert(monitor.name.clone(), observed);
                continue;
            }
            let trusted = |field: &str, value: &str| {
                let reliable = match field {
                    "disabled" | "transform" => true,
                    "mirror" => monitor.mirror_of == "none" || !value.is_empty(),
                    "bitdepth" => ["8888", "2101010", "1010102"]
                        .iter()
                        .any(|format| monitor.current_format.contains(format)),
                    "cm" => {
                        self.write_blocked.is_none()
                            && (value == "auto" || !monitor.color_management_preset.is_empty())
                    }
                    "sdrbrightness" | "sdrsaturation" | "sdr_min_luminance"
                    | "sdr_max_luminance" => true,
                    _ => self.write_blocked.is_none(),
                };
                reliable && validate(field, value, monitor, &self.outputs).is_ok()
            };
            match saved.get_mut(&monitor.name) {
                None => {
                    if !monitor.disabled && monitor.dpms_status && self.write_blocked.is_none() {
                        saved.insert(
                            monitor.name.clone(),
                            observed
                                .into_iter()
                                .filter(|(field, value)| trusted(field, value))
                                .collect(),
                        );
                        changed = true;
                    }
                }
                Some(values) => {
                    if !monitor.dpms_status && !monitor.disabled {
                        continue;
                    }
                    for field in differences(values, &observed) {
                        let value = &observed[&field];
                        if (adopt || !values.contains_key(&field)) && trusted(&field, value) {
                            values.insert(field, value.clone());
                            changed = true;
                        }
                    }
                }
            }
        }
        if existed && changed {
            self.write_saved(&saved)?;
        }
        self.saved = saved;
        Ok(())
    }

    pub fn refresh(&mut self) -> Result<(), String> {
        self.refresh_snapshot(true)
    }

    pub(super) fn refresh_snapshot(&mut self, adopt: bool) -> Result<(), String> {
        let result = self.reconcile(adopt);
        self.error = result
            .as_ref()
            .err()
            .cloned()
            .or_else(|| self.restore_error.clone());
        result
    }

    /// Start managing only after a successful live read.
    pub fn manage(&mut self) -> Result<(), String> {
        self.refresh()?;
        if self.pending.is_none() && !self.saved_path.try_exists().map_err(|e| e.to_string())? {
            if let Some(error) = &self.restore_error {
                return Err(error.clone());
            }
            self.write_saved(&self.saved)?;
        }
        Ok(())
    }
}
