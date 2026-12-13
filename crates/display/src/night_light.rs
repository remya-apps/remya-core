//! Night light through hyprsunset: `hyprsunset.conf` holds the stable preference and
//! its native profiles run the schedule; the running process holds the current state.
use crate::atomic_write;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

mod config;
mod sunset;

use config::{Config, parse, parse_time, render, valid_kelvin};
pub use sunset::{RealSunset, Sunset};

pub const ENABLED: &str = "night-light.e32be03e";
pub const TEMPERATURE: &str = "night-light.temperature";
pub const SCHEDULE: &str = "night-light.7e6239c9";
pub const START: &str = "night-light.e8868af6";
pub const END: &str = "night-light.a0bb9f49";
pub const GAMMA: &str = "display-gamma";
const UNIT: &str = "hyprsunset.service";
const MIN_KELVIN: u32 = 1000;
const MAX_KELVIN: u32 = 6500;
const DEFAULT_KELVIN: u32 = 6000;
const DEFAULT_START: &str = "19:00";
const DEFAULT_END: &str = "06:30";

pub fn is_night_light_setting(id: &str) -> bool {
    [ENABLED, TEMPERATURE, SCHEDULE, START, END].contains(&id)
}

fn invalid(message: &str) -> String {
    format!("InvalidArgument:{message}")
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prefs {
    pub temperature: u32,
    /// Meaningful only without a schedule, which decides the state otherwise.
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
}

/// What the process is doing now, which Bar and hotkeys may change at any time.
#[derive(Clone, Debug, PartialEq)]
struct Live {
    enabled: bool,
    temperature: u32,
    gamma: String,
}

pub struct NightLight<S> {
    sunset: S,
    config_path: PathBuf,
    saved_path: PathBuf,
    saved: Option<Prefs>,
    system: Option<Config>,
    live: Option<Live>,
    write_blocked: Option<String>,
    error: Option<String>,
    restore_error: Option<String>,
}

impl<S: Sunset> NightLight<S> {
    pub fn new(sunset: S, config_path: PathBuf, saved_path: PathBuf) -> Self {
        Self {
            sunset,
            config_path,
            saved_path,
            saved: None,
            system: None,
            live: None,
            write_blocked: None,
            error: None,
            restore_error: None,
        }
    }

    fn read_live(&self) -> Result<Live, String> {
        Ok(Live {
            enabled: self.sunset.request(&["identity", "get"])? == "false",
            temperature: self
                .sunset
                .request(&["temperature"])?
                .parse()
                .map_err(|_| "hyprsunset reported an invalid temperature")?,
            gamma: self.sunset.request(&["gamma"])?,
        })
    }

    fn read(&mut self, adopt: bool) -> Result<(), String> {
        self.write_blocked = None;
        self.system = None;
        self.live = self.read_live().ok();
        let text = match fs::read_to_string(&self.config_path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("{}: {e}", self.config_path.display())),
        };
        match parse(text.as_deref().unwrap_or_default()) {
            Ok(config) => self.system = Some(config),
            Err(message) => {
                self.write_blocked = Some(message.clone());
                return Err(message);
            }
        }
        self.saved = match fs::read_to_string(&self.saved_path) {
            Ok(text) => {
                let saved: Prefs = toml::from_str(&text)
                    .map_err(|e| format!("{}: {e}", self.saved_path.display()))?;
                Some(saved)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.system.as_ref().map(|c| c.prefs.clone())
            }
            Err(e) => return Err(format!("{}: {e}", self.saved_path.display())),
        };
        if adopt && text.is_some() && self.restore_error.is_none() && self.has_conflict() {
            let prefs = self.system.as_ref().unwrap().prefs.clone();
            self.save(&prefs)?;
            self.saved = Some(prefs);
        }
        Ok(())
    }

    pub fn refresh(&mut self) -> Result<(), String> {
        self.refresh_snapshot(true)
    }

    fn refresh_snapshot(&mut self, adopt: bool) -> Result<(), String> {
        let result = self.read(adopt);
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
        if !self.saved_path.try_exists().map_err(|e| e.to_string())? {
            self.save(
                self.saved
                    .as_ref()
                    .ok_or("Night light cannot be detected")?,
            )?;
        }
        Ok(())
    }

    fn save(&self, prefs: &Prefs) -> Result<(), String> {
        let text = toml::to_string(prefs).map_err(|e| e.to_string())?;
        atomic_write(&self.saved_path, text.as_bytes())
    }

    fn has_conflict(&self) -> bool {
        match (&self.saved, &self.system) {
            (Some(saved), Some(system)) => *saved != system.prefs,
            _ => false,
        }
    }

    pub fn state(&self) -> Value {
        let system = self.system.as_ref().map(|c| &c.prefs);
        let shown = self.saved.as_ref().or(system);
        let gamma = self
            .live
            .as_ref()
            .and_then(|live| live.gamma.trim().parse::<f64>().ok())
            .map(|value| (value.round() as u32).clamp(1, 100))
            .unwrap_or(100);
        json!({
            "saved": self.saved,
            "system": system,
            "conflict": self.has_conflict(),
            "running": self.live.is_some(),
            // Without hyprsunset no filter is on the screen, whatever is configured.
            "enabled": self.live.as_ref().is_some_and(|live| live.enabled),
            "temperature": shown.map(|p| p.temperature),
            "live_temperature": self.live.as_ref().map(|live| live.temperature),
            "gamma": gamma,
            "schedule": shown.is_some_and(|p| p.start.is_some()),
            "start": shown.and_then(|p| p.start.as_ref()),
            "end": shown.and_then(|p| p.end.as_ref()),
            "write_blocked": self.write_blocked,
            "error": self.error,
        })
    }

    pub fn gamma_state(&self) -> Value {
        match self.sunset.request(&["gamma"]) {
            Ok(raw) => {
                let gamma = raw
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .map(|value| (value.round() as u32).clamp(1, 100))
                    .unwrap_or(100);
                json!({"gamma": gamma, "running": true})
            }
            Err(_) => json!({"gamma": 100, "running": false}),
        }
    }

    pub fn set_gamma(&mut self, value: &str) -> Result<Value, String> {
        let percent: u32 = value
            .parse()
            .ok()
            .filter(|v| (10..=100).contains(v))
            .ok_or_else(|| invalid("Gamma must be 10 to 100"))?;
        if self.sunset.request(&["identity", "get"]).is_err() {
            if percent == 100 {
                return Ok(json!({"gamma": 100, "running": false}));
            }
            self.sunset.restart()?;
        }
        self.command(&["gamma", &percent.to_string()])?;
        self.live = self.read_live().ok();
        let state = self.gamma_state();
        if state["gamma"] != json!(percent) {
            return Err("hyprsunset did not apply the requested gamma".into());
        }
        Ok(state)
    }

    pub fn setting_value(&self, key: &str) -> Value {
        let state = self.state();
        match key {
            ENABLED => state["enabled"].clone(),
            TEMPERATURE => state["temperature"].clone(),
            SCHEDULE => state["schedule"].clone(),
            START => state["start"].clone(),
            _ => state["end"].clone(),
        }
    }

    /// The reply must confirm the request; hyprsunset answers refusals in plain text.
    fn command(&self, args: &[&str]) -> Result<(), String> {
        match self.sunset.request(args)?.as_str() {
            "ok" => Ok(()),
            reply => Err(format!("hyprsunset: {reply}")),
        }
    }

    /// hyprsunset cannot reload, and its profile thread would reapply the old values
    /// at the next boundary, so every configuration change needs a restart. Gamma and
    /// a manual override are process state that must survive it.
    fn restart_with(&self, identity: Option<bool>, gamma: Option<&str>) -> Result<(), String> {
        self.sunset.restart()?;
        if let Some(identity) = identity {
            self.command(&["identity", if identity { "true" } else { "false" }])?;
            let reply = self.sunset.request(&["identity", "get"])?;
            if reply != identity.to_string() {
                return Err("hyprsunset did not apply the requested state".into());
            }
        }
        if let Some(gamma) = gamma.filter(|g| *g != "100") {
            self.command(&["gamma", gamma])?;
        }
        Ok(())
    }

    /// Writes the configuration, verifies it by parsing, then applies it.
    fn write(&mut self, prefs: Prefs, identity: Option<bool>) -> Result<(), String> {
        let previous = self.read_live().ok();
        let config = Config {
            prefs: prefs.clone(),
            max_gamma: self.system.as_ref().and_then(|c| c.max_gamma),
        };
        let text = render(&config);
        if parse(&text).as_ref() != Ok(&config) {
            return Err("Refusing to write a configuration that does not read back".into());
        }
        let before = match fs::read(&self.config_path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.to_string()),
        };
        atomic_write(&self.config_path, text.as_bytes())?;
        let applied = self.restart_with(identity, previous.as_ref().map(|l| l.gamma.as_str()));
        if let Err(message) = applied.and_then(|()| self.save(&prefs)) {
            let restored = match before {
                Some(bytes) => atomic_write(&self.config_path, &bytes),
                None => fs::remove_file(&self.config_path).map_err(|e| e.to_string()),
            };
            if let Err(failure) = restored {
                let message =
                    format!("{message}; restoring hyprsunset.conf also failed: {failure}");
                self.restore_error = Some(message.clone());
                return Err(message);
            }
            return Err(message);
        }
        self.restore_error = None;
        self.saved = Some(prefs);
        Ok(())
    }

    fn current(&mut self) -> Result<Prefs, String> {
        self.refresh()?;
        if let Some(reason) = &self.write_blocked {
            return Err(reason.clone());
        }
        if self.has_conflict() {
            return Err("Resolve the Night light conflict first".into());
        }
        self.saved
            .clone()
            .ok_or_else(|| "Night light is not initialized".into())
    }

    fn apply(&mut self, key: &str, value: &str) -> Result<(), String> {
        let mut next = self.current()?;
        let scheduled = next.start.is_some();
        let live = self.live.as_ref().map(|l| !l.enabled);
        match key {
            ENABLED => {
                let enabled = match value {
                    "true" => true,
                    "false" => false,
                    _ => return Err(invalid("Use true or false")),
                };
                if scheduled {
                    // Stays until the next boundary, when the schedule takes over.
                    self.command(&["identity", if enabled { "false" } else { "true" }])?;
                    let reply = self.sunset.request(&["identity", "get"])?;
                    if reply == enabled.to_string() {
                        return Err("hyprsunset did not apply the requested state".into());
                    }
                    return Ok(());
                }
                next.enabled = enabled;
                self.write(next, None)
            }
            TEMPERATURE => {
                let kelvin: u32 = value
                    .parse()
                    .ok()
                    .filter(|k| valid_kelvin(*k))
                    .ok_or_else(|| invalid(&format!("Use {MIN_KELVIN}-{MAX_KELVIN} K")))?;
                next.temperature = kelvin;
                self.write(next, live)
            }
            SCHEDULE => {
                match value {
                    "true" if !scheduled => {
                        next.start = Some(DEFAULT_START.into());
                        next.end = Some(DEFAULT_END.into());
                        next.enabled = false;
                    }
                    "false" if scheduled => {
                        next.start = None;
                        next.end = None;
                        // Without a schedule, Night light is simply on until turned off.
                        next.enabled = true;
                    }
                    "true" | "false" => return Ok(()),
                    _ => return Err(invalid("Use true or false")),
                }
                self.write(next, None)
            }
            START | END => {
                if !scheduled {
                    return Err(invalid("Turn on the schedule first"));
                }
                let time = parse_time(value).ok_or_else(|| invalid("Use HH:MM"))?;
                let slot = if key == START {
                    &mut next.start
                } else {
                    &mut next.end
                };
                *slot = Some(time);
                if next.start == next.end {
                    return Err(invalid("Start and end must differ"));
                }
                self.write(next, None)
            }
            _ => Err(invalid("Unknown setting")),
        }
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<Value, String> {
        let result = self.apply(key, value).and_then(|()| self.manage());
        let _ = self.refresh_snapshot(result.is_ok());
        if let Err(message) = &result
            && !message.starts_with("InvalidArgument:")
        {
            self.error = Some(message.clone());
        }
        result.map(|_| self.state())
    }

    pub fn resolve(&mut self, source: &str) -> Result<Value, String> {
        let result = (|| {
            self.refresh_snapshot(false)?;
            match source {
                "system" => {
                    let prefs = self
                        .system
                        .as_ref()
                        .map(|c| c.prefs.clone())
                        .ok_or("The hyprsunset configuration cannot be read")?;
                    self.save(&prefs)?;
                    self.restore_error = None;
                    Ok(())
                }
                "settings" => {
                    let saved = self.saved.clone().ok_or("Nothing is saved yet")?;
                    self.write(saved, None)
                }
                _ => Err(invalid("Unknown resolution")),
            }
        })();
        let _ = self.refresh_snapshot(result.is_ok());
        if let Err(message) = &result
            && !message.starts_with("InvalidArgument:")
        {
            self.error = Some(message.clone());
        }
        result.map(|_| self.state())
    }
}

#[cfg(test)]
mod tests;
