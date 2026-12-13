//! Display language (`LANG`) and regional formats through systemd-localed.
//!
//! localed owns `/etc/locale.conf`; Settings keeps its own copy in `language.toml`
//! for reconciliation. Writes need root, so the service sends the assignments from
//! [`Language::plan`] to its privileged process, which calls [`write_locale`].
use remya_display::atomic_write;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::PathBuf};

mod installed;
mod preview;

pub use installed::installed;
pub use preview::preview;

pub const FEATURE: &str = "language";
pub const DISPLAY: &str = "language.display";
pub const FORMAT: &str = "language.format";
pub const LOCALES: &str = "locales";
pub const PREVIEW: &str = "format-preview:";
/// The categories the regional format sets. Messages, sorting and character
/// classes follow the display language.
pub const CATEGORIES: [&str; 5] = [
    "LC_TIME",
    "LC_NUMERIC",
    "LC_MONETARY",
    "LC_PAPER",
    "LC_MEASUREMENT",
];

pub fn is_setting(id: &str) -> bool {
    id == DISPLAY || id == FORMAT
}

fn invalid(message: &str) -> String {
    format!("InvalidArgument:{message}")
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prefs {
    pub language: String,
    /// Each category's locale, or "" when it follows the display language.
    pub formats: BTreeMap<String, String>,
}

impl Prefs {
    /// The locale every category uses, "" when all follow the display language,
    /// or null when they differ.
    fn format(&self) -> Value {
        let first = &self.formats[CATEGORIES[0]];
        if self.formats.values().all(|v| v == first) {
            json!(first)
        } else {
            Value::Null
        }
    }

    fn options(&self) -> Value {
        json!({DISPLAY: self.language, FORMAT: self.format()})
    }

    /// The localed assignments; a category that follows the display language is
    /// sent as `LANG`'s value, which localed drops (it rejects empty values).
    fn assignments(&self) -> Vec<String> {
        let mut values = vec![format!("LANG={}", self.language)];
        for category in CATEGORIES {
            let locale = &self.formats[category];
            let locale = if locale.is_empty() {
                &self.language
            } else {
                locale
            };
            values.push(format!("{category}={locale}"));
        }
        values
    }
}

pub fn normalize(locale: &str) -> String {
    crate::services::normalize_locale(locale)
}

/// `locale -a` spells UTF-8 as `utf8`; `/etc/locale.conf` conventionally uses `UTF-8`.
fn canonical_id(name: &str) -> String {
    name.replacen(".utf8", ".UTF-8", 1)
}

/// The installed spelling of `locale`, if it is installed.
fn installed_id<'a>(locale: &str, installed: &'a [(String, String)]) -> Option<&'a str> {
    installed
        .iter()
        .map(|(id, _)| id.as_str())
        .find(|id| normalize(id) == normalize(locale))
}

/// Reads localed assignments as preferences; a category equal to `LANG` follows it.
fn observe(values: &[String], installed: &[(String, String)]) -> Result<Prefs, String> {
    let get = |key: &str| {
        values
            .iter()
            .find_map(|v| v.strip_prefix(key)?.strip_prefix('='))
            .filter(|v| !v.is_empty())
    };
    let language = get("LANG").ok_or("The system language (LANG) is not set")?;
    let language = installed_id(language, installed)
        .ok_or_else(|| format!("The system language {language} is not an installed locale"))?;
    let mut formats = BTreeMap::new();
    for category in CATEGORIES {
        let value = match get(category) {
            Some(v) if normalize(v) != normalize(language) => installed_id(v, installed)
                .ok_or_else(|| format!("{category} uses {v}, which is not an installed locale"))?,
            _ => "",
        };
        formats.insert(category.to_owned(), value.to_owned());
    }
    Ok(Prefs {
        language: language.to_owned(),
        formats,
    })
}

/// Saved preferences must name installed locales and every format category.
fn validate(prefs: &Prefs, installed: &[(String, String)]) -> Result<Prefs, String> {
    let error = || "Invalid saved language preferences".to_owned();
    let language = installed_id(&prefs.language, installed).ok_or_else(error)?;
    if prefs.formats.len() != CATEGORIES.len() {
        return Err(error());
    }
    let mut formats = BTreeMap::new();
    for category in CATEGORIES {
        let value = prefs.formats.get(category).ok_or_else(error)?;
        let value = match value.as_str() {
            "" => "",
            v if normalize(v) == normalize(language) => "",
            v => installed_id(v, installed).ok_or_else(error)?,
        };
        formats.insert(category.to_owned(), value.to_owned());
    }
    Ok(Prefs {
        language: language.to_owned(),
        formats,
    })
}

/// What the feature reads from the system.
pub trait System: Send {
    /// localed `Locale` assignments such as `LANG=en_US.UTF-8`.
    fn locale(&self) -> Result<Vec<String>, String>;
    /// Generated locales as `(id, label)`.
    fn installed(&self) -> Result<Vec<(String, String)>, String>;
}

pub struct RealSystem;
impl System for RealSystem {
    fn locale(&self) -> Result<Vec<String>, String> {
        crate::timedate::Timedate::connect()?.locale_values()
    }

    fn installed(&self) -> Result<Vec<(String, String)>, String> {
        installed()
    }
}

pub struct Language<S> {
    system: S,
    path: PathBuf,
    installed: Vec<(String, String)>,
    saved: Option<Prefs>,
    observed: Option<Prefs>,
    pending: Option<Prefs>,
    error: Option<String>,
    operation_error: Option<String>,
}

impl<S: System> Language<S> {
    pub fn new(system: S, path: PathBuf) -> Self {
        Self {
            system,
            path,
            installed: vec![],
            saved: None,
            observed: None,
            pending: None,
            error: None,
            operation_error: None,
        }
    }

    fn read(&mut self, adopt: bool) -> Result<(), String> {
        self.observed = None;
        self.installed = self.system.installed()?;
        let observed = observe(&self.system.locale()?, &self.installed)?;
        let managed = match fs::read_to_string(&self.path) {
            Ok(text) => {
                let prefs: Prefs =
                    toml::from_str(&text).map_err(|e| format!("{}: {e}", self.path.display()))?;
                Some(validate(&prefs, &self.installed)?)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("{}: {e}", self.path.display())),
        };
        let changed = managed.as_ref().is_some_and(|saved| saved != &observed);
        self.saved = managed.or_else(|| Some(observed.clone()));
        self.observed = Some(observed.clone());
        if adopt && changed {
            self.save(&observed)?;
            self.saved = Some(observed);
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
        if !self.path.try_exists().map_err(|e| e.to_string())? {
            self.save(
                self.saved
                    .as_ref()
                    .ok_or("System language cannot be detected")?,
            )?;
        }
        Ok(())
    }

    fn save(&self, prefs: &Prefs) -> Result<(), String> {
        let text = toml::to_string(prefs).map_err(|e| e.to_string())?;
        atomic_write(&self.path, text.as_bytes())
    }

    fn conflicts(&self) -> Vec<&'static str> {
        let (Some(saved), Some(observed)) = (&self.saved, &self.observed) else {
            return vec![];
        };
        let mut ids = vec![];
        if saved.language != observed.language {
            ids.push(DISPLAY);
        }
        if saved.formats != observed.formats {
            ids.push(FORMAT);
        }
        ids
    }

    pub fn state(&self) -> Value {
        let shown = self.saved.as_ref().or(self.observed.as_ref());
        json!({
            "options": shown.map(Prefs::options),
            "formats": shown.map(|p| &p.formats),
            "saved": self.saved.as_ref().map(Prefs::options),
            "system": self.observed.as_ref().map(Prefs::options),
            "saved_formats": self.saved.as_ref().map(|p| &p.formats),
            "system_formats": self.observed.as_ref().map(|p| &p.formats),
            "conflict": !self.conflicts().is_empty(),
            "conflicts": self.conflicts(),
            "categories": CATEGORIES,
            "write_blocked": Value::Null,
            "error": self.error.as_ref().or(self.operation_error.as_ref()),
        })
    }

    pub fn setting_value(&self, id: &str) -> Value {
        self.state()["options"][id].clone()
    }

    /// Installed locales with readable names, for the pickers.
    pub fn locales(&self) -> Result<Value, String> {
        let installed = self.system.installed()?;
        Ok(
            json!({"options": installed.iter().map(|(id, label)| json!({"id": id, "label": label})).collect::<Vec<_>>()}),
        )
    }

    /// Validates a change and returns the localed assignments to write; pass the
    /// write's result to [`Language::finish`].
    pub fn plan(&mut self, id: &str, input: &str) -> Result<Vec<String>, String> {
        let value: Value = serde_json::from_str(input).map_err(|_| invalid("Expected JSON"))?;
        let locale = value
            .as_str()
            .ok_or_else(|| invalid("Expected a locale string"))?;
        self.refresh()?;
        let locale = match (id, locale) {
            (FORMAT, "") => "",
            (DISPLAY | FORMAT, v) => installed_id(v, &self.installed)
                .ok_or_else(|| invalid("Choose an installed locale"))?,
            _ => return Err(invalid("Unknown setting")),
        }
        .to_owned();
        if !self.conflicts().is_empty() {
            return Err("Resolve the language settings conflict first".into());
        }
        let mut next = self
            .saved
            .clone()
            .ok_or("Language settings are not initialized")?;
        if id == DISPLAY {
            next.language = locale;
        } else {
            for value in next.formats.values_mut() {
                *value = locale.clone();
            }
        }
        let next = validate(&next, &self.installed).map_err(|e| invalid(&e))?;
        let values = next.assignments();
        self.pending = Some(next);
        Ok(values)
    }

    /// `system` adopts the system values and returns None; `settings` returns the
    /// assignments that restore the saved values.
    pub fn resolve(&mut self, source: &str) -> Result<Option<Vec<String>>, String> {
        self.refresh_snapshot(false)?;
        match source {
            "system" => {
                let observed = self.observed.clone().ok_or("Nothing was read")?;
                let written = self.save(&observed);
                self.operation_error = written.as_ref().err().cloned();
                written?;
                self.saved = Some(observed);
                Ok(None)
            }
            "settings" => {
                let saved = self.saved.clone().ok_or("Nothing is saved yet")?;
                let values = saved.assignments();
                self.pending = Some(saved);
                Ok(Some(values))
            }
            _ => Err(invalid("Unknown resolution")),
        }
    }

    /// Verifies the system against the planned values and saves them.
    pub fn finish(&mut self, written: Result<(), String>) -> Result<Value, String> {
        let result = (|| {
            let pending = self.pending.take().ok_or("No language change is pending")?;
            written?;
            let observed = observe(&self.system.locale()?, &self.installed)?;
            if observed != pending {
                return Err("Locale readback does not match the request".to_owned());
            }
            self.save(&observed)?;
            self.saved = Some(observed);
            Ok(())
        })();
        // A failed explicit write is not evidence for a successful adoption.
        self.error = self.read(result.is_ok()).err();
        self.operation_error = result.as_ref().err().cloned();
        result.map(|_| self.state())
    }
}

/// Runs in the privileged process: only `LANG` and the format categories, each an
/// installed locale, reach localed.
pub fn write_locale(values: &[String]) -> Result<(), String> {
    let checked = checked_assignments(values, &installed()?)?;
    crate::timedate::Timedate::connect()?.set_locale(&checked)
}

/// The assignments rebuilt from installed spellings, never the caller's text, so
/// localed receives exactly what was checked.
fn checked_assignments(
    values: &[String],
    installed: &[(String, String)],
) -> Result<Vec<String>, String> {
    if values.len() != CATEGORIES.len() + 1 {
        return Err("Expected LANG and every format category".into());
    }
    let mut checked = Vec::with_capacity(values.len());
    for (value, key) in values.iter().zip(std::iter::once("LANG").chain(CATEGORIES)) {
        let locale = value
            .strip_prefix(key)
            .and_then(|v| v.strip_prefix('='))
            .ok_or("Unexpected locale assignment")?;
        let id = installed_id(locale, installed).ok_or("Choose an installed locale")?;
        checked.push(format!("{key}={id}"));
    }
    Ok(checked)
}
#[cfg(test)]
mod tests;
