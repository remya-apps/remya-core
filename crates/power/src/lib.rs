pub mod history;
pub mod idle;
mod keep_awake;
use gio::{
    glib::{Variant, variant::ToVariant},
    prelude::*,
};
pub use keep_awake::ID as KEEP_AWAKE;
use remya_display::{Compositor, Hyprctl, atomic_write, brightness::BrightnessBackend};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
};
const BUS: &str = "org.freedesktop.UPower.PowerProfiles";
const PATH: &str = "/org/freedesktop/UPower/PowerProfiles";
const AUTO_ON_ID: &str = "battery-saver.9b0caf70";
const AUTO_OFF_ID: &str = "battery-saver.off-threshold";
const PROFILES: &[&str] = &["power-saver", "balanced", "performance"];
const MAX_TIMEOUT: u32 = 86_400;
const ON_THRESHOLDS: &[u32] = &[0, 10, 20, 30, 50, 100];
const DEFAULT_ON_THRESHOLD: u32 = 20;
const FOLLOW_ON_THRESHOLD: i32 = -1;
const OFF_THRESHOLDS: &[i32] = &[FOLLOW_ON_THRESHOLD, 0, 30, 50, 70, 80, 90, 100];
pub const IDS: &[&str] = &[
    KEEP_AWAKE,
    "power.5a4f0131",
    "power.5e3af39c",
    "power.8b4c8522",
    "battery-saver.743773bd",
    AUTO_ON_ID,
    AUTO_OFF_ID,
    "battery-saver.07945503",
    "battery-saver.power-source",
];
pub fn is_setting(id: &str) -> bool {
    IDS.contains(&id)
}
fn proxy(bus: &str, path: &str, interface: &str) -> Result<gio::DBusProxy, String> {
    let p = gio::DBusProxy::for_bus_sync(
        gio::BusType::System,
        gio::DBusProxyFlags::NONE,
        None,
        bus,
        path,
        interface,
        gio::Cancellable::NONE,
    )
    .map_err(|e| e.to_string())?;
    p.set_default_timeout(5000);
    Ok(p)
}
fn property<T: gio::glib::variant::FromVariant>(
    p: &gio::DBusProxy,
    key: &str,
) -> Result<T, String> {
    p.cached_property(key)
        .and_then(|v| v.get())
        .ok_or_else(|| format!("Missing {key}"))
}
struct Profile {
    active: String,
    supported: Vec<String>,
    degraded: String,
    held: bool,
}
fn profile() -> Result<Profile, String> {
    let p = proxy(BUS, PATH, BUS)?;
    let profiles: Vec<HashMap<String, Variant>> = property(&p, "Profiles")?;
    let holds: Vec<HashMap<String, Variant>> = property(&p, "ActiveProfileHolds")?;
    Ok(Profile {
        active: property(&p, "ActiveProfile")?,
        supported: profiles
            .iter()
            .filter_map(|v| v.get("Profile").and_then(|v| v.get::<String>()))
            .collect(),
        degraded: property(&p, "PerformanceDegraded")?,
        held: !holds.is_empty(),
    })
}
fn set_profile(wanted: &str) -> Result<(), String> {
    if !PROFILES.contains(&wanted) || !profile()?.supported.iter().any(|p| p == wanted) {
        return Err("Unsupported power profile".into());
    }
    let p = proxy(BUS, PATH, "org.freedesktop.DBus.Properties")?;
    p.call_sync(
        "Set",
        Some(&(BUS, "ActiveProfile", wanted.to_variant()).to_variant()),
        gio::DBusCallFlags::NONE,
        5000,
        gio::Cancellable::NONE,
    )
    .map_err(|e| e.to_string())?;
    if profile()?.active != wanted {
        return Err("Power profile readback mismatch".into());
    }
    Ok(())
}
fn battery() -> Result<Value, String> {
    let p = proxy(
        "org.freedesktop.UPower",
        "/org/freedesktop/UPower",
        "org.freedesktop.UPower",
    )?;
    let on_battery: bool = property(&p, "OnBattery")?;
    let d = proxy(
        "org.freedesktop.UPower",
        "/org/freedesktop/UPower/devices/DisplayDevice",
        "org.freedesktop.UPower.Device",
    )?;
    let present: bool = property(&d, "IsPresent")?;
    if !present {
        return Ok(json!({"present":false,"on_battery":on_battery}));
    }
    let percentage: f64 = property(&d, "Percentage")?;
    if !percentage.is_finite() || !(0.0..=100.0).contains(&percentage) {
        return Err("Invalid battery percentage".into());
    }
    Ok(
        json!({"present":true,"percentage":percentage,"state":property::<u32>(&d,"State")?,"on_battery":on_battery}),
    )
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    profile: String,
    timeouts: idle::Timeouts,
    #[serde(default)]
    threshold: u32,
    #[serde(default)]
    preferred_threshold: Option<u32>,
    #[serde(default = "default_off_threshold")]
    off_threshold: i32,
    #[serde(default)]
    include_ac: bool,
    #[serde(default)]
    dim: bool,
}
fn default_off_threshold() -> i32 {
    FOLLOW_ON_THRESHOLD
}

impl Saved {
    fn load(path: &Path) -> Result<Option<Self>, String> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("Cannot read saved power configuration: {e}")),
        };
        let saved: Self = serde_json::from_slice(&bytes)
            .map_err(|e| format!("Invalid saved power configuration: {e}"))?;
        if !PROFILES.contains(&saved.profile.as_str())
            || !saved.valid_thresholds()
            || saved.timeouts.screen > MAX_TIMEOUT
            || saved.timeouts.sleep > MAX_TIMEOUT
        {
            return Err("Invalid saved power configuration".into());
        }
        Ok(Some(saved))
    }

    fn valid_thresholds(&self) -> bool {
        let on = if self.threshold == 0 {
            self.preferred_threshold.unwrap_or(DEFAULT_ON_THRESHOLD)
        } else {
            self.threshold
        };
        ON_THRESHOLDS.contains(&self.threshold)
            && self
                .preferred_threshold
                .is_none_or(|value| value != 0 && ON_THRESHOLDS.contains(&value))
            && OFF_THRESHOLDS.contains(&self.off_threshold)
            && (on == 100 || self.off_threshold <= 0 || self.off_threshold as u32 > on)
    }

    fn set_on_threshold(&mut self, value: &Value) -> Result<(), String> {
        let on = match value.as_bool() {
            Some(true) if self.threshold != 0 => self.threshold,
            Some(true) => self.preferred_threshold.unwrap_or(DEFAULT_ON_THRESHOLD),
            Some(false) => 0,
            None => value
                .as_u64()
                .and_then(|value| u32::try_from(value).ok())
                .filter(|value| ON_THRESHOLDS.contains(value))
                .ok_or("Invalid turn-on threshold")?,
        };
        let preferred = if on != 0 { on } else { self.threshold };
        if preferred != 0 {
            self.preferred_threshold = Some(preferred);
        }
        self.threshold = on;
        Ok(())
    }

    fn automatic_condition(&self, managed: bool, battery: &Value) -> bool {
        if self.threshold == 0
            || battery["present"] != true
            || !(self.include_ac || battery["on_battery"] == true)
        {
            return false;
        }
        let Some(percent) = battery["percentage"].as_f64() else {
            return false;
        };
        if !managed || self.threshold == 100 || self.off_threshold == FOLLOW_ON_THRESHOLD {
            return percent <= f64::from(self.threshold);
        }
        self.off_threshold == 0 || percent < f64::from(self.off_threshold)
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Runtime {
    restore: Option<String>,
    manual_restore: Option<String>,
    dimmed: Vec<(String, u32, u32)>,
    condition: Option<bool>,
    manual: bool,
}
pub struct Power {
    keep_awake: keep_awake::KeepAwake,
    file: PathBuf,
    idle: PathBuf,
    saved: Option<Saved>,
    system: Value,
    profile_held: bool,
    error: Option<String>,
    invalid_runtime: bool,
    history: Option<history::History>,
    history_error: Option<String>,
    restore: Option<String>,
    manual_restore: Option<String>,
    dimmed: Vec<(String, u32, u32)>,
    auto_managed: BTreeSet<String>,
    condition: Option<bool>,
    manual: bool,
    ticks: u32,
    sleeping: bool,
    pub screen_on: Option<bool>,
}
impl Power {
    pub fn new(file: PathBuf, idle: PathBuf, database: PathBuf) -> Self {
        let (saved, saved_error) = match Saved::load(&file) {
            Ok(saved) => (saved, None),
            Err(e) => (None, Some(e)),
        };
        let runtime = match std::fs::read(file.with_extension("runtime.json")) {
            Ok(bytes) => serde_json::from_slice::<Runtime>(&bytes).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Runtime::default()),
            Err(e) => Err(e.to_string()),
        };
        let (runtime, runtime_error) = match runtime {
            Ok(runtime) => (runtime, None),
            Err(e) => (Runtime::default(), Some(e)),
        };
        let (history, history_error) = match history::History::open(&database) {
            Ok(h) => (Some(h), None),
            Err(e) => (None, Some(e)),
        };
        Self {
            keep_awake: Default::default(),
            file,
            idle,
            invalid_runtime: runtime_error.is_some(),
            saved,
            system: json!({}),
            profile_held: false,
            error: runtime_error.or(saved_error),
            history,
            history_error,
            restore: runtime.restore,
            manual_restore: runtime.manual_restore,
            dimmed: runtime.dimmed,
            auto_managed: BTreeSet::new(),
            condition: runtime.condition,
            manual: runtime.manual,
            ticks: 0,
            sleeping: false,
            screen_on: None,
        }
    }
    fn persist_runtime(&self) -> Result<(), String> {
        if !self.file.try_exists().map_err(|e| e.to_string())? {
            return Ok(());
        }
        let value = Runtime {
            restore: self.restore.clone(),
            manual_restore: self.manual_restore.clone(),
            dimmed: self.dimmed.clone(),
            condition: self.condition,
            manual: self.manual,
        };
        let path = self.file.with_extension("runtime.json");
        let bytes = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
        if std::fs::read(&path).is_ok_and(|existing| existing == bytes) {
            return Ok(());
        }
        atomic_write(&path, &bytes)
    }
    fn persist(&self, saved: &Saved) -> Result<(), String> {
        atomic_write(
            &self.file,
            &serde_json::to_vec_pretty(saved).map_err(|e| e.to_string())?,
        )
    }
    pub fn ensure_idle(&self) -> Result<(), String> {
        idle::ensure_running(&self.idle)
    }

    pub fn refresh(&mut self) -> Result<(), String> {
        self.refresh_with_adoption(true)
    }
    fn refresh_with_adoption(&mut self, adopt: bool) -> Result<(), String> {
        let result = self.read_system(adopt);
        self.error = result.as_ref().err().cloned();
        result
    }
    fn read_system(&mut self, adopt: bool) -> Result<(), String> {
        let profile = profile()?;
        let text = std::fs::read_to_string(&self.idle).map_err(|e| e.to_string())?;
        let timeouts = idle::read(&text)?;
        self.system = json!({"profile":profile.active,"profiles":profile.supported,"degraded":profile.degraded,"timeouts":timeouts,"battery":battery().unwrap_or_else(|e|json!({"error":e})),"has_backlight":std::fs::read_dir("/sys/class/backlight").is_ok_and(|mut d|d.next().is_some())});
        self.profile_held = profile.held;
        self.record_detected(profile, timeouts, adopt)
    }
    fn record_detected(
        &mut self,
        profile: Profile,
        timeouts: idle::Timeouts,
        adopt: bool,
    ) -> Result<(), String> {
        let active = profile.active;
        if self.invalid_runtime {
            return Err("Power runtime is unreadable; preserve it for repair".into());
        }
        let saved = Saved::load(&self.file)?;
        if !PROFILES.contains(&active.as_str()) || !profile.supported.contains(&active) {
            return Err("Unsupported detected power profile".into());
        }
        if timeouts.screen > MAX_TIMEOUT || timeouts.sleep > MAX_TIMEOUT {
            return Err("Detected power timeouts exceed 86400 seconds".into());
        }
        let Some(current) = saved else {
            self.saved = Some(Saved {
                profile: active,
                timeouts,
                threshold: 0,
                preferred_threshold: None,
                off_threshold: default_off_threshold(),
                include_ac: false,
                dim: false,
            });
            return Ok(());
        };
        self.saved = Some(current.clone());
        if !adopt {
            return Ok(());
        }
        // A profile hold or Remya's automatic saver can change ActiveProfile temporarily.
        let overridden = !profile.held && self.restore.is_some() && active != "power-saver";
        let profile_changed =
            !profile.held && (self.restore.is_none() || overridden) && current.profile != active;
        if profile_changed || current.timeouts != timeouts {
            let mut updated = current;
            if profile_changed {
                updated.profile = active;
            }
            updated.timeouts = timeouts;
            self.persist(&updated)?;
            self.saved = Some(updated);
        }
        if profile_changed || overridden {
            self.restore = None;
            self.manual = true;
            // The next automatic tick handles dimming and waits for an eligibility change.
            if self.system["battery"]["error"].is_null() {
                self.condition = self
                    .saved
                    .as_ref()
                    .map(|saved| saved.automatic_condition(false, &self.system["battery"]));
            }
        }
        Ok(())
    }
    /// Start managing only after a successful live read.
    pub fn manage(&mut self) -> Result<(), String> {
        self.refresh()?;
        if !self.file.try_exists().map_err(|e| e.to_string())? {
            self.persist(self.saved.as_ref().ok_or("Power cannot be detected")?)?;
        }
        Ok(())
    }

    fn conflict(&self) -> bool {
        self.saved.as_ref().is_some_and(|s| {
            let expected = if self.restore.is_some() {
                "power-saver"
            } else {
                &s.profile
            };
            (!self.profile_held && self.system["profile"] != expected)
                || self.system["timeouts"] != json!(s.timeouts)
        })
    }
    pub fn state(&self) -> Value {
        json!({"available":!self.system.is_null() && self.system["profile"].is_string(),"saved":self.saved,"system":self.system,"conflict":self.conflict(),"error":self.error,"history_error":self.history_error})
    }
    pub fn read_setting(&mut self, id: &str) -> Value {
        if id == KEEP_AWAKE {
            return self.keep_awake.read();
        }
        let mut state = self.read();
        state["id"] = json!(id);
        state["availability"] = json!("available");
        state["value"] = match id {
            "power.5a4f0131" => state["system"]["profile"].clone(),
            "power.5e3af39c" => state["system"]["timeouts"]["screen"].clone(),
            "power.8b4c8522" => state["system"]["timeouts"]["sleep"].clone(),
            "battery-saver.743773bd" => json!(state["system"]["profile"] == "power-saver"),
            AUTO_ON_ID => state["saved"]["threshold"].clone(),
            AUTO_OFF_ID => state["saved"]["off_threshold"].clone(),
            "battery-saver.power-source" => state["saved"]["include_ac"].clone(),
            _ => state["saved"]["dim"].clone(),
        };
        state
    }
    pub fn read(&mut self) -> Value {
        let _ = self.refresh();
        self.state()
    }
    pub fn resolve(&mut self, source: &str) -> Result<Value, String> {
        let apply_saved = match source {
            "system" => false,
            "settings" => true,
            _ => return Err("InvalidArgument: expected system or settings".into()),
        };
        self.refresh_with_adoption(false)?;
        let mut s = self
            .saved
            .clone()
            .ok_or("Power configuration not initialized")?;
        if apply_saved {
            set_profile(&s.profile)?;
            idle::apply(&self.idle, &s.timeouts)?;
        } else {
            s.profile = self.system["profile"]
                .as_str()
                .ok_or("Missing profile")?
                .into();
            s.timeouts = serde_json::from_value(self.system["timeouts"].clone())
                .map_err(|e| e.to_string())?;
        }
        self.persist(&s)?;
        self.saved = Some(s);
        self.restore = None;
        self.refresh()?;
        self.persist_runtime()?;
        Ok(self.state())
    }
    pub fn set(&mut self, id: &str, input: &str) -> Result<Value, String> {
        if id == KEEP_AWAKE {
            return self.keep_awake.set(input);
        }
        if self.invalid_runtime {
            return Err("Power runtime is unreadable; preserve it for repair".into());
        }
        let result = self.set_inner(id, input);
        let persisted = self.persist_runtime();
        if let Err(e) = result {
            self.error = Some(e.clone());
            return Err(e);
        }
        persisted?;
        result
    }
    fn set_inner(&mut self, id: &str, input: &str) -> Result<Value, String> {
        self.refresh()?;
        if self.conflict() {
            return Err("Resolve power configuration conflict first".into());
        }
        let v: Value = serde_json::from_str(input).map_err(|e| e.to_string())?;
        let mut s = self
            .saved
            .clone()
            .ok_or("Uninitialized power configuration")?;
        match id {
            "power.5a4f0131" => {
                let p = v.as_str().ok_or("Expected profile string")?;
                if p == "power-saver" && self.system["profile"] != "power-saver" {
                    self.manual_restore = self.system["profile"].as_str().map(str::to_owned);
                }
                set_profile(p)?;
                s.profile = p.into();
                self.restore = None;
                self.manual = true;
            }
            "power.5e3af39c" | "power.8b4c8522" => {
                let seconds = v
                    .as_u64()
                    .filter(|v| *v <= u64::from(MAX_TIMEOUT))
                    .ok_or("Expected seconds in 0..86400")? as u32;
                match id {
                    "power.5e3af39c" => s.timeouts.screen = seconds,
                    _ => s.timeouts.sleep = seconds,
                }
                idle::apply(&self.idle, &s.timeouts)?;
            }
            "battery-saver.743773bd" => {
                let enabled = v.as_bool().ok_or("Expected boolean")?;
                let p = if enabled {
                    "power-saver".to_owned()
                } else {
                    self.manual_restore
                        .clone()
                        .or_else(|| self.restore.clone())
                        .unwrap_or_else(|| "balanced".into())
                };
                if enabled && self.system["profile"] != "power-saver" {
                    self.manual_restore = self.system["profile"].as_str().map(str::to_owned)
                }
                set_profile(&p)?;
                s.profile = p;
                self.restore = None;
                self.manual = true;
            }
            AUTO_ON_ID => {
                s.set_on_threshold(&v)?;
            }
            AUTO_OFF_ID => {
                s.off_threshold = v
                    .as_i64()
                    .and_then(|value| i32::try_from(value).ok())
                    .filter(|value| OFF_THRESHOLDS.contains(value))
                    .ok_or("Invalid turn-off threshold")?;
            }
            "battery-saver.power-source" => {
                s.include_ac = v.as_bool().ok_or("Expected boolean")?;
            }
            "battery-saver.07945503" => {
                s.dim = v.as_bool().ok_or("Expected boolean")?;
            }
            _ => return Err("Unknown power setting".into()),
        }
        if !s.valid_thresholds() {
            return Err("Turn-off threshold must be higher than turn-on threshold".into());
        }
        if ["power.5a4f0131", "battery-saver.743773bd"].contains(&id) {
            self.condition = Some(s.automatic_condition(false, &self.system["battery"]));
        }
        self.persist(&s)?;
        self.saved = Some(s);
        self.refresh()?;
        if matches!(id, AUTO_ON_ID | AUTO_OFF_ID | "battery-saver.power-source") {
            self.manual = false;
            self.condition = None;
            self.automatic()?;
            self.refresh()?;
        }
        self.adjust_brightness(self.system["profile"] == "power-saver")?;
        Ok(self.state())
    }

    pub fn dimming(&self) -> bool {
        self.system["profile"] == "power-saver" && self.saved.as_ref().is_some_and(|s| s.dim)
    }

    pub fn manage_brightness(
        &mut self,
        output: &str,
        managed: bool,
        base: u32,
        actual: u32,
    ) -> Result<(), String> {
        if self.auto_managed.contains(output) == managed {
            return Ok(());
        }
        let previous = self.dimmed.clone();
        self.dimmed.retain(|(name, _, _)| name != output);
        if !managed && self.dimming() && base > actual {
            self.dimmed.push((output.to_owned(), base, actual));
        }
        if managed {
            self.auto_managed.insert(output.to_owned());
        } else {
            self.auto_managed.remove(output);
        }
        if self.dimmed != previous {
            if self.invalid_runtime {
                return Err("Power runtime is unreadable; preserve it for repair".into());
            }
            self.persist_runtime()?;
        }
        Ok(())
    }

    fn adjust_brightness(&mut self, enabled: bool) -> Result<(), String> {
        let dim = enabled && self.saved.as_ref().is_some_and(|s| s.dim);
        let mut backend = BrightnessBackend::default();
        let monitors = Hyprctl.monitors()?;
        let outputs = monitors.iter().map(|m| m.name.clone()).collect::<Vec<_>>();
        if dim {
            for m in monitors
                .iter()
                .filter(|m| m.name.starts_with("eDP-") || m.name.starts_with("LVDS-"))
            {
                if self.auto_managed.contains(&m.name)
                    || self.dimmed.iter().any(|(output, _, _)| output == &m.name)
                {
                    continue;
                }
                let b = backend.read(&m.name, &outputs);
                if b.backend == Some("backlight")
                    && let Some(original) = b.percent
                {
                    let wanted = (original * 70 / 100).max(1);
                    if wanted < original
                        && let Some(actual) = backend.set(&m.name, &outputs, wanted)?.percent
                    {
                        self.dimmed.push((m.name.clone(), original, actual));
                    }
                }
            }
        } else {
            let mut remaining = vec![];
            let mut failure = None;
            for (output, original, actual) in self.dimmed.drain(..) {
                if self.auto_managed.contains(&output) {
                    continue;
                }
                if backend.read(&output, &outputs).percent == Some(actual)
                    && let Err(e) = backend.set(&output, &outputs, original)
                {
                    remaining.push((output, original, actual));
                    failure = Some(e);
                }
            }
            self.dimmed = remaining;
            if let Some(e) = failure {
                return Err(e);
            }
        }
        Ok(())
    }
    pub fn sleep(&mut self, sleeping: bool) {
        self.sleeping = sleeping;
        if let Some(h) = &mut self.history
            && let Err(e) = h.sleeping(sleeping)
        {
            self.history_error = Some(e)
        }
    }
    pub fn tick(&mut self) {
        if self.sleeping {
            return;
        }
        self.ticks = self.ticks.wrapping_add(1);
        self.screen_on = Hyprctl
            .monitors()
            .ok()
            .filter(|ms| !ms.is_empty())
            .map(|ms| ms.iter().any(|m| !m.disabled && m.dpms_status));
        if let Some(h) = &mut self.history {
            let b = if h.due() {
                battery().unwrap_or_else(|e| json!({"error":e}))
            } else {
                Value::Null
            };
            let screen = match self.screen_on {
                Some(true) => "screen-on",
                Some(false) => "screen-off",
                None => "unknown",
            };
            if let Err(e) = h.observe(screen, b) {
                self.history_error = Some(e);
            }
        }
        if self.ticks.is_multiple_of(10)
            && let Err(e) = self.automatic().and_then(|_| self.persist_runtime())
        {
            self.error = Some(e)
        }
    }
    fn automatic(&mut self) -> Result<(), String> {
        self.refresh()?;
        if !self.file.try_exists().map_err(|e| e.to_string())? {
            return Ok(());
        }
        if self.profile_held || self.conflict() {
            return Ok(());
        }
        let s = self
            .saved
            .clone()
            .ok_or("Uninitialized power configuration")?;
        let b = &self.system["battery"];
        if !b["error"].is_null() {
            return Err(format!("Battery detection failed: {}", b["error"]));
        }
        let condition = s.automatic_condition(self.restore.is_some(), b);
        if self.condition != Some(condition) {
            self.manual = false;
            self.condition = Some(condition)
        }
        if self.manual {
            return self.adjust_brightness(self.system["profile"] == "power-saver");
        }
        if condition && self.system["profile"] != "power-saver" {
            let previous = self.system["profile"]
                .as_str()
                .ok_or("Missing profile")?
                .to_owned();
            set_profile("power-saver")?;
            self.system["profile"] = json!("power-saver");
            self.restore = Some(previous);
            self.adjust_brightness(true)?;
        } else if !condition && let Some(previous) = self.restore.clone() {
            set_profile(&previous)?;
            self.system["profile"] = json!(previous);
            self.restore = None;
            self.adjust_brightness(false)?;
        }
        let active = profile()?.active;
        let dim = active == "power-saver";
        self.system["profile"] = json!(active);
        self.adjust_brightness(dim)?;
        Ok(())
    }
    pub fn shutdown(&mut self) {
        self.keep_awake = Default::default();
        self.history = None;
    }
    pub fn query(&self, request: &str) -> Result<Value, String> {
        self.history
            .as_ref()
            .ok_or_else(|| {
                self.history_error
                    .clone()
                    .unwrap_or("History unavailable".into())
            })?
            .query(request)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod brightness_tests {
    use super::*;

    #[test]
    fn automatic_brightness_handoff_keeps_power_restore_state_consistent() {
        let root = tempfile::tempdir().unwrap();
        let mut power = Power::new(
            root.path().join("power.json"),
            root.path().join("hypridle.conf"),
            root.path().join("power.sqlite3"),
        );
        let saved: Saved = serde_json::from_value(json!({
            "profile": "power-saver", "timeouts": {"screen": 600, "sleep": 1200}, "dim": true
        }))
        .unwrap();
        power.persist(&saved).unwrap();
        power.saved = Some(saved);
        power.system["profile"] = json!("power-saver");
        assert!(power.dimming());

        power.dimmed = vec![("eDP-1".into(), 80, 56), ("LVDS-1".into(), 60, 42)];
        power.manage_brightness("eDP-1", true, 80, 56).unwrap();
        assert!(power.auto_managed.contains("eDP-1"));
        assert_eq!(power.dimmed, [("LVDS-1".into(), 60, 42)]);
        power.manage_brightness("eDP-1", false, 70, 49).unwrap();
        power.manage_brightness("eDP-1", false, 100, 70).unwrap();
        assert!(!power.auto_managed.contains("eDP-1"));
        assert_eq!(
            power.dimmed,
            [("LVDS-1".into(), 60, 42), ("eDP-1".into(), 70, 49)]
        );
        let runtime: Runtime = serde_json::from_slice(
            &std::fs::read(power.file.with_extension("runtime.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(runtime.dimmed, power.dimmed);

        power.manage_brightness("eDP-1", true, 70, 49).unwrap();
        power.system["profile"] = json!("balanced");
        assert!(!power.dimming());
        power.manage_brightness("eDP-1", false, 70, 49).unwrap();
        assert_eq!(power.dimmed, [("LVDS-1".into(), 60, 42)]);
    }
}
