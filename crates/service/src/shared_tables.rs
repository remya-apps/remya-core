//! Versioned shared Remya preference files with one table of strings or font lists.
use remya_appearance::SystemThemeMode;
use remya_code_highlight::{MATERIAL, Status, Store, catalog};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::path::PathBuf;

pub const STYLE: &str = "themes.material-style-variant";
pub const MODE: &str = "themes.material-theme-mode";
pub const CONTRAST: &str = "themes.material-contrast";
pub const BACKUP_EXPORT: &str = "backup.configuration-export";
pub const BACKUP_RESTORE: &str = "backup.configuration-restore";

pub const TIME_FORMAT: &str = "formats.time-format";
pub const TIME_PATTERN: &str = "formats.time-pattern";
pub const FIRST_WEEKDAY: &str = "formats.first-weekday";
pub const DATE_FORMAT: &str = "formats.date-format";
pub const DATE_PATTERN: &str = "formats.date-pattern";

pub const LANGUAGE: &str = "interface.language";

pub const DISPLAY_FONTS: &str = "typography.display-fonts";
pub const MONOSPACE_FONTS: &str = "typography.monospace-fonts";
pub const EMOJI_FONTS: &str = "typography.emoji-fonts";

pub const CODE_THEME_LIGHT: &str = "code-theme.light";
pub const CODE_THEME_DARK: &str = "code-theme.dark";

#[derive(Clone, Copy)]
enum Accepts {
    Choice(&'static [&'static str]),
    /// A Unicode LDML (UTS #35) date pattern, or "" when its format is not `custom`.
    Pattern,
    /// Font families in order of preference, set as a JSON array; `[]` restores the default.
    Families,
    /// `material`, a curated code theme id or an `https://` theme URL.
    CodeTheme,
}
use Accepts::{Choice, CodeTheme, Families, Pattern};

/// `(setting id, table key, default as Set accepts it, accepted values)`.
type Field = (&'static str, &'static str, &'static str, Accepts);

pub struct Table {
    pub name: &'static str,
    fields: &'static [Field],
    /// `(pattern key, choice key)`: setting the pattern selects `custom`, and
    /// `custom` requires a pattern.
    custom: &'static [(&'static str, &'static str)],
}

pub const THEME: Table = Table {
    name: "theme",
    fields: &[
        (
            STYLE,
            "style_variant",
            "tonal_spot",
            Choice(&[
                "tonal_spot",
                "fidelity",
                "monochrome",
                "neutral",
                "vibrant",
                "expressive",
                "content",
                "rainbow",
                "fruit_salad",
            ]),
        ),
        (MODE, "theme_mode", "light", Choice(&["light", "dark"])),
        (
            CONTRAST,
            "contrast",
            "standard",
            Choice(&["standard", "medium", "high"]),
        ),
    ],
    custom: &[],
};

/// Time and date formats shared by Remya apps; `system` follows `LC_TIME`.
pub const FORMATS: Table = Table {
    name: "formats",
    fields: &[
        (
            TIME_FORMAT,
            "time_format",
            "system",
            Choice(&["system", "12h", "24h", "custom"]),
        ),
        (TIME_PATTERN, "time_pattern", "", Pattern),
        (
            FIRST_WEEKDAY,
            "first_weekday",
            "system",
            Choice(&["system", "monday", "sunday", "saturday"]),
        ),
        (
            DATE_FORMAT,
            "date_format",
            "system",
            Choice(&["system", "iso", "dmy", "mdy", "custom"]),
        ),
        (DATE_PATTERN, "date_pattern", "", Pattern),
    ],
    custom: &[
        ("time_pattern", "time_format"),
        ("date_pattern", "date_format"),
    ],
};

/// The interface language of Remya apps; `system` follows the session locale.
pub const INTERFACE: Table = Table {
    name: "interface",
    fields: &[(
        LANGUAGE,
        "language",
        "system",
        Choice(&[
            "system", "en", "zh-Hans", "zh-Hant", "ja", "ko", "de", "fr", "es", "pt-BR", "ru",
            "it", "pl", "nl", "tr", "uk", "cs", "sv", "id", "vi", "th",
        ]),
    )],
    custom: &[],
};

/// Fonts shared by Remya apps. Each app appends the matching generic family.
pub const TYPOGRAPHY: Table = Table {
    name: "typography",
    fields: &[
        (
            DISPLAY_FONTS,
            "display_fonts",
            r#"["Inter","Noto Sans CJK SC","Noto Sans CJK TC"]"#,
            Families,
        ),
        (
            MONOSPACE_FONTS,
            "monospace_fonts",
            r#"["JetBrains Mono","JetBrainsMono Nerd Font Mono"]"#,
            Families,
        ),
        (
            EMOJI_FONTS,
            "emoji_fonts",
            r#"["Noto Color Emoji"]"#,
            Families,
        ),
    ],
    custom: &[],
};

/// Syntax highlighting themes for light and dark app themes.
pub const CODE_THEME: Table = Table {
    name: "code-theme",
    fields: &[
        (CODE_THEME_LIGHT, "light", catalog::DEFAULT_LIGHT, CodeTheme),
        (CODE_THEME_DARK, "dark", catalog::DEFAULT_DARK, CodeTheme),
    ],
    custom: &[],
};

/// Tables published under their own name, each in `<name>.toml`.
pub const PREFERENCES: [&Table; 4] = [&FORMATS, &INTERFACE, &TYPOGRAPHY, &CODE_THEME];

/// The change topic of a setting in [`PREFERENCES`].
pub fn topic(id: &str) -> Option<&'static str> {
    PREFERENCES
        .iter()
        .find_map(|table| table.field(id).map(|_| table.name))
}

const FAMILIES_MAX: usize = 8;
const FAMILY_MAX_CHARS: usize = 128;

/// Families need not be installed: a removed font only falls through to the next one.
fn check_families(value: &Value) -> Result<Vec<String>, String> {
    let families = value
        .as_array()
        .and_then(|list| {
            list.iter()
                .map(|family| Some(family.as_str()?.trim().to_owned()))
                .collect::<Option<Vec<_>>>()
        })
        .ok_or("Use a list of font family names")?;
    if families.len() > FAMILIES_MAX {
        return Err(format!("Use at most {FAMILIES_MAX} font families"));
    }
    for (index, family) in families.iter().enumerate() {
        if family.is_empty()
            || family.chars().count() > FAMILY_MAX_CHARS
            || family.chars().any(char::is_control)
        {
            return Err("Invalid font family name".into());
        }
        if families[..index].contains(family) {
            return Err(format!("{family} is listed twice"));
        }
    }
    Ok(families)
}

/// Date field letters of UTS #35 that every Remya formatter supports.
const PATTERN_FIELDS: &str = "GyMLdcEahHkKmsSzZvQ";
const PATTERN_MAX_CHARS: usize = 64;

/// Checks a UTS #35 pattern: supported field letters, `'quoted'` literals
/// (`''` is an apostrophe), at least one field and no control characters.
pub fn check_pattern(pattern: &str) -> Result<(), String> {
    if pattern.chars().count() > PATTERN_MAX_CHARS {
        return Err(format!(
            "Patterns are limited to {PATTERN_MAX_CHARS} characters"
        ));
    }
    let (mut quoted, mut fields) = (false, 0);
    for c in pattern.chars() {
        if c.is_control() {
            return Err("Patterns cannot contain control characters".into());
        }
        if c == '\'' {
            quoted = !quoted;
        } else if !quoted && c.is_ascii_alphabetic() {
            if !PATTERN_FIELDS.contains(c) {
                return Err(format!(
                    "Unsupported pattern letter {c}; quote literal text"
                ));
            }
            fields += 1;
        }
    }
    if quoted {
        return Err("Unterminated quote in pattern".into());
    }
    if fields == 0 {
        return Err("Patterns need at least one date or time field".into());
    }
    Ok(())
}

impl Table {
    pub fn field(&self, id: &str) -> Option<&'static str> {
        self.fields
            .iter()
            .find_map(|&(setting, key, _, _)| (setting == id).then_some(key))
    }

    pub fn defaults(&self) -> Value {
        self.normalize(json!({"version": 1}))
            .expect("valid shared defaults")
    }

    /// Validates a whole file and fills keys missing from the table with defaults.
    pub fn normalize(&self, value: Value) -> Result<Value, String> {
        let name = self.name;
        let object = value
            .as_object()
            .filter(|object| {
                value["version"] == 1 && object.keys().all(|key| key == "version" || key == name)
            })
            .ok_or_else(|| format!("Invalid shared {name} configuration"))?;
        let empty = Map::new();
        let table = match object.get(name) {
            Some(table) => table
                .as_object()
                .ok_or_else(|| format!("Invalid {name} table"))?,
            None => &empty,
        };
        if table
            .keys()
            .any(|key| !self.fields.iter().any(|&(_, field, _, _)| key == field))
        {
            return Err(format!("Invalid {name} table"));
        }
        let mut normalized = json!({"version": 1, name: {}});
        for &(_, field, default, accepts) in self.fields {
            if let Families = accepts {
                let families = match table.get(field) {
                    Some(value) => check_families(value)
                        .map_err(|error| format!("Invalid {name} {field}: {error}"))?,
                    None => Vec::new(),
                };
                normalized[name][field] = if families.is_empty() {
                    serde_json::from_str(default).expect("valid default families")
                } else {
                    json!(families)
                };
                continue;
            }
            let selected = match table.get(field) {
                Some(value) => value
                    .as_str()
                    .ok_or_else(|| format!("Invalid {name} {field}"))?,
                None => default,
            };
            match accepts {
                Choice(choices) if !choices.contains(&selected) => {
                    return Err(format!("Invalid {name} {field}"));
                }
                Pattern if !selected.is_empty() => check_pattern(selected)
                    .map_err(|error| format!("Invalid {name} {field}: {error}"))?,
                CodeTheme => remya_code_highlight::validate_choice(selected)
                    .map_err(|error| format!("Invalid {name} {field}: {error}"))?,
                _ => {}
            }
            normalized[name][field] = json!(selected);
        }
        for &(pattern, choice) in self.custom {
            if normalized[name][choice] == "custom" && normalized[name][pattern] == "" {
                return Err(format!("A custom {name} {choice} needs {pattern}"));
            }
        }
        Ok(normalized)
    }

    /// One field replaced in a valid `current` value; a pattern also selects `custom`.
    pub fn with(&self, current: Value, id: &str, value: &str) -> Result<Value, String> {
        let &(_, field, _, accepts) = self
            .fields
            .iter()
            .find(|&&(setting, ..)| setting == id)
            .ok_or_else(|| format!("Unknown {} setting", self.name))?;
        let mut next = current;
        next[self.name][field] = match accepts {
            Families => {
                serde_json::from_str(value).map_err(|_| "Use a JSON array of font family names")?
            }
            _ => json!(value),
        };
        if let Some(&(_, choice)) = self.custom.iter().find(|&&(pattern, _)| pattern == field) {
            next[self.name][choice] = json!("custom");
        }
        self.normalize(next)
    }
}

fn invalid(message: &str) -> String {
    format!("InvalidArgument:{message}")
}

fn load(path: &std::path::Path) -> Result<Option<Value>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn write(path: &std::path::Path, value: &Value) -> Result<(), String> {
    let text = toml::to_string(value).map_err(|e| e.to_string())?;
    remya_display::atomic_write(path, text.as_bytes())
}

const THEME_BACKUP_MAX_BYTES: usize = 4096;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ThemeBackup {
    version: u8,
    theme: ThemeBackupValues,
}

// Unlike live configuration files, backups must contain every setting.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ThemeBackupValues {
    style_variant: String,
    theme_mode: String,
    contrast: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeBackupReview {
    current: ThemeBackup,
    backup: ThemeBackup,
}

fn read_theme_backup<T: serde::de::DeserializeOwned>(raw: &str) -> Result<T, String> {
    if raw.len() > THEME_BACKUP_MAX_BYTES {
        return Err(invalid("Theme backup input must be 4 KiB or less."));
    }
    serde_json::from_str(raw).map_err(|_| invalid("Invalid theme backup or restore review."))
}

impl ThemeBackup {
    fn validate(self) -> Result<Value, String> {
        if self.version != 1 {
            return Err(invalid("Unsupported theme backup version."));
        }
        THEME
            .normalize(serde_json::to_value(self).expect("serializable theme backup"))
            .map_err(|error| invalid(&error))
    }
}

/// A file-backed shared Remya preference, serialized independently of system refreshes.
pub struct SharedFile {
    table: &'static Table,
    path: PathBuf,
    /// The theme initializes its file on first read; other tables only read defaults.
    initial: Option<Value>,
    pub value: Value,
    /// The last refresh failure; the last valid value stays effective.
    pub error: Option<String>,
    /// Theme files of [`CODE_THEME`], whose published value adds their status.
    code_themes: Option<Store>,
}
impl SharedFile {
    pub fn theme(path: PathBuf) -> Self {
        Self {
            table: &THEME,
            path,
            initial: Some(THEME.defaults()),
            value: THEME.defaults(),
            error: None,
            code_themes: None,
        }
    }

    pub fn new(table: &'static Table, path: PathBuf) -> Self {
        Self {
            table,
            path,
            initial: None,
            value: table.defaults(),
            error: None,
            code_themes: None,
        }
    }

    pub fn code_theme(path: PathBuf, store: Store) -> Self {
        Self {
            code_themes: Some(store),
            ..Self::new(&CODE_THEME, path)
        }
    }

    /// The value as Get, Set and Changed publish it.
    pub fn published(&self, mut value: Value) -> Value {
        let Some(store) = &self.code_themes else {
            return value;
        };
        for slot in ["light", "dark"] {
            let choice = value[CODE_THEME.name][slot].as_str().unwrap_or(MATERIAL);
            value["status"][slot] = match store.status(choice) {
                Status::Ready => json!({"state": "ready"}),
                Status::Missing => json!({"state": "missing"}),
                Status::Invalid(message) => json!({"state": "invalid", "message": message}),
            };
        }
        value["themes"] = catalog::THEMES
            .iter()
            .map(|theme| json!({"id": theme.id, "name": theme.name, "variant": theme.variant.name()}))
            .collect();
        value
    }

    /// The saved choice for the light or dark slot, or the last valid one.
    pub fn code_theme_choice(&self, dark: bool) -> String {
        let value = self.read().unwrap_or_else(|_| self.value.clone());
        let slot = if dark { "dark" } else { "light" };
        value[CODE_THEME.name][slot]
            .as_str()
            .unwrap_or(MATERIAL)
            .to_owned()
    }

    pub fn name(&self) -> &'static str {
        self.table.name
    }

    pub fn read(&self) -> Result<Value, String> {
        match (load(&self.path)?, &self.initial) {
            (Some(value), _) => self.table.normalize(value),
            (None, Some(initial)) => {
                write(&self.path, initial)?;
                Ok(initial.clone())
            }
            (None, None) => Ok(self.table.defaults()),
        }
    }

    pub fn refresh_theme(&mut self, system_mode: Option<SystemThemeMode>) -> Result<(), String> {
        let mode = match system_mode {
            Some(SystemThemeMode::Dark) => "dark",
            _ => "light",
        };
        self.initial = Some(THEME.with(THEME.defaults(), MODE, mode)?);
        self.refresh().map(|_| ())
    }

    /// Rereads the file; true when the effective value changed.
    pub fn refresh(&mut self) -> Result<bool, String> {
        let next = self
            .read()
            .inspect_err(|error| self.error = Some(error.clone()))?;
        self.error = None;
        let changed = next != self.value;
        self.value = next;
        Ok(changed)
    }

    pub fn set(&mut self, id: &str, value: &str) -> Result<Value, String> {
        let next = self
            .table
            .with(self.read()?, id, value)
            .map_err(|error| invalid(&error))?;
        self.persist(next)
    }

    fn persist(&mut self, next: Value) -> Result<Value, String> {
        write(&self.path, &next)?;
        self.value = next;
        self.error = None;
        Ok(self.value.clone())
    }

    fn read_theme_backup_current(&self) -> Result<Value, String> {
        debug_assert_eq!(self.name(), THEME.name);
        match load(&self.path)? {
            Some(value) => THEME.normalize(value),
            None => Ok(self.initial.clone().expect("initial shared theme")),
        }
    }

    pub fn preview_theme_backup(&self, raw: &str) -> Result<Value, String> {
        let backup = read_theme_backup::<ThemeBackup>(raw)?.validate()?;
        let current = self.read_theme_backup_current()?;
        Ok(json!({"current": current, "backup": backup}))
    }

    pub fn restore_theme_backup(&mut self, raw: &str) -> Result<Value, String> {
        let review = read_theme_backup::<ThemeBackupReview>(raw)?;
        let expected = review.current.validate()?;
        let backup = review.backup.validate()?;
        let current = self.read_theme_backup_current()?;
        if current != expected {
            return Err("OperationFailed:The theme changed. Review the backup again.".into());
        }
        if current == backup {
            self.value = current;
            self.error = None;
            return Ok(self.value.clone());
        }
        self.persist(backup)
    }

    /// `Get(id)` for one of the table's settings.
    pub fn setting(&self, id: &str, reason: &Value) -> Result<Value, String> {
        let field = self.table.field(id).expect("a setting of this table");
        let value = self.read()?;
        Ok(
            json!({"id": id, "availability": "available", "reason": reason, "value": value[self.table.name][field]}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_schema_matches_existing_client_defaults_and_validation() {
        assert_eq!(THEME.defaults()["theme"]["style_variant"], "tonal_spot");
        assert!(
            THEME
                .normalize(json!({"version":1,"theme":{"theme_mode":"system"}}))
                .is_err()
        );
        let older = json!({"version":1,"theme":{"style_variant":"expressive","theme_mode":"dark"}});
        let current = THEME.normalize(older).unwrap();
        assert_eq!(current["theme"]["contrast"], "standard");
        let current = THEME.with(current, CONTRAST, "high").unwrap();
        assert_eq!(THEME.normalize(current.clone()).unwrap(), current);
        for value in [
            json!({"version":2}),
            json!({"version":1,"theme":{"contrast":"maximum"}}),
            json!({"version":1,"theme":{"contrast":0.5}}),
            json!({"version":1,"unknown":true}),
            json!({"version":1,"theme":{"unknown":true}}),
            json!({"version":1,"theme":{"theme_mode":true}}),
        ] {
            assert!(THEME.normalize(value).is_err());
        }
    }

    #[test]
    fn formats_default_to_the_system_locale_and_reject_other_tables() {
        assert_eq!(
            FORMATS.defaults(),
            json!({"version":1,"formats":{"time_format":"system","time_pattern":"","first_weekday":"system","date_format":"system","date_pattern":""}})
        );
        let next = FORMATS
            .with(FORMATS.defaults(), TIME_FORMAT, "24h")
            .unwrap();
        assert_eq!(next["formats"]["time_format"], "24h");
        assert!(FORMATS.with(next.clone(), FIRST_WEEKDAY, "friday").is_err());
        assert!(FORMATS.with(next, MODE, "dark").is_err());
        assert!(FORMATS.normalize(json!({"version":1,"theme":{}})).is_err());
    }

    #[test]
    fn interface_language_defaults_to_the_system_and_rejects_unknown_tags() {
        let defaults = INTERFACE.defaults();
        assert_eq!(defaults["interface"]["language"], "system");
        let next = INTERFACE
            .with(defaults.clone(), LANGUAGE, "zh-Hans")
            .unwrap();
        assert_eq!(next["interface"]["language"], "zh-Hans");
        assert!(INTERFACE.with(defaults, LANGUAGE, "zh_CN").is_err());
        assert_eq!(topic(LANGUAGE), Some("interface"));
    }

    #[test]
    fn custom_formats_take_a_checked_uts35_pattern() {
        let defaults = FORMATS.defaults();
        assert!(
            FORMATS
                .with(defaults.clone(), DATE_FORMAT, "custom")
                .is_err()
        );
        let custom = FORMATS
            .with(defaults.clone(), DATE_PATTERN, "yyyy-MM-dd EEE 'week'")
            .unwrap();
        assert_eq!(custom["formats"]["date_format"], "custom");
        let iso = FORMATS.with(custom, DATE_FORMAT, "iso").unwrap();
        assert_eq!(iso["formats"]["date_pattern"], "yyyy-MM-dd EEE 'week'");
        assert!(FORMATS.with(iso.clone(), DATE_FORMAT, "custom").is_ok());
        assert_eq!(
            FORMATS
                .with(defaults.clone(), TIME_PATTERN, "HH:mm:ss")
                .unwrap()["formats"]["time_format"],
            "custom"
        );
        for pattern in ["", "yyyy-MM-dd T", "'open", "''", "yyyy\n", &"y".repeat(65)] {
            assert!(
                FORMATS
                    .with(defaults.clone(), DATE_PATTERN, pattern)
                    .is_err(),
                "{pattern:?}"
            );
        }
        assert!(check_pattern("h:mm a 'o''clock'").is_ok());
    }

    #[test]
    fn typography_takes_ordered_families_and_restores_defaults() {
        let defaults = TYPOGRAPHY.defaults();
        assert_eq!(
            defaults["typography"],
            json!({
                "display_fonts": ["Inter", "Noto Sans CJK SC", "Noto Sans CJK TC"],
                "monospace_fonts": ["JetBrains Mono", "JetBrainsMono Nerd Font Mono"],
                "emoji_fonts": ["Noto Color Emoji"],
            })
        );
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("typography.toml");
        let mut file = SharedFile::new(&TYPOGRAPHY, path.clone());
        let saved = file
            .set(DISPLAY_FONTS, r#"[" Maple Mono ","霞鹜文楷"]"#)
            .unwrap();
        assert_eq!(
            saved["typography"]["display_fonts"],
            json!(["Maple Mono", "霞鹜文楷"])
        );
        assert_eq!(
            SharedFile::new(&TYPOGRAPHY, path.clone()).read().unwrap(),
            saved
        );
        let nine = json!((0..9).map(|i| i.to_string()).collect::<Vec<_>>()).to_string();
        for value in [
            "Inter",
            r#""Inter""#,
            r#"[1]"#,
            r#"[" "]"#,
            r#"["a","a "]"#,
            r#"["a\u0007b"]"#,
            &nine,
            &json!(["x".repeat(129)]).to_string(),
        ] {
            let error = file.set(DISPLAY_FONTS, value).unwrap_err();
            assert!(error.starts_with("InvalidArgument:"), "{value}");
        }
        assert_eq!(file.set(DISPLAY_FONTS, "[]").unwrap(), defaults);
        std::fs::write(&path, "version = 1\n[typography]\nemoji_fonts = \"x\"\n").unwrap();
        assert!(file.refresh().is_err());
        assert_eq!(file.value, defaults);
    }

    #[test]
    fn shared_formats_read_without_creating_a_file_and_keep_the_last_valid_value() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("formats.toml");
        let mut formats = SharedFile::new(&FORMATS, path.clone());
        assert_eq!(formats.read().unwrap(), FORMATS.defaults());
        assert!(!path.exists());
        let saved = formats.set(FIRST_WEEKDAY, "sunday").unwrap();
        assert_eq!(saved["formats"]["first_weekday"], "sunday");
        assert!(
            formats
                .set(TIME_FORMAT, "auto")
                .unwrap_err()
                .starts_with("InvalidArgument:")
        );
        std::fs::write(&path, "version = 1\n[formats]\ntime_format = 24\n").unwrap();
        assert!(formats.refresh().is_err());
        assert_eq!(formats.value, saved);
    }

    #[test]
    fn reading_theme_does_not_consume_a_pending_external_change() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("theme.toml");
        let mut theme = SharedFile::theme(path.clone());
        theme.refresh_theme(Some(SystemThemeMode::Dark)).unwrap();
        assert_eq!(theme.value["theme"]["theme_mode"], "dark");
        let before = theme.value.clone();

        let next = THEME.defaults();
        write(&path, &next).unwrap();
        assert_eq!(theme.read().unwrap(), next);
        assert_eq!(theme.value, before);

        theme.refresh_theme(None).unwrap();
        assert_eq!(theme.value, next);
        std::fs::write(path, "invalid").unwrap();
        assert!(theme.read().is_err());
        assert!(theme.refresh_theme(None).is_err());
        assert_eq!(theme.value, next);
    }

    #[test]
    fn theme_backup_rejects_invalid_and_stale_reviews_before_writing() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("theme.toml");
        let mut theme = SharedFile::theme(path.clone());
        let backup = json!({
            "version": 1,
            "theme": {"style_variant": "expressive", "theme_mode": "dark", "contrast": "high"}
        });
        for invalid in [
            " ".repeat(THEME_BACKUP_MAX_BYTES + 1),
            r#"{"version":2,"theme":{"style_variant":"expressive","theme_mode":"dark","contrast":"high"}}"#.into(),
            r#"{"version":1,"theme":{"style_variant":"expressive","theme_mode":"dark"}}"#.into(),
            r#"{"version":1,"theme":{"style_variant":"expressive","theme_mode":"dark","contrast":"max"}}"#.into(),
            r##"{"version":1,"theme":{"style_variant":"expressive","theme_mode":"dark","contrast":"high","accent":"#FFFFFF"}}"##.into(),
            r#"{"version":1,"version":1,"theme":{"style_variant":"expressive","theme_mode":"dark","contrast":"high"}}"#.into(),
        ] {
            assert!(
                theme
                    .preview_theme_backup(&invalid)
                    .unwrap_err()
                    .starts_with("InvalidArgument:")
            );
        }
        let review = theme.preview_theme_backup(&backup.to_string()).unwrap();
        assert_eq!(
            review,
            json!({"current": THEME.defaults(), "backup": backup})
        );
        assert!(!path.exists(), "review should never create a theme file");

        let modified = theme.set(MODE, "dark").unwrap();
        let before = std::fs::read(&path).unwrap();
        assert!(
            theme
                .restore_theme_backup(&review.to_string())
                .unwrap_err()
                .starts_with("OperationFailed:The theme changed")
        );
        assert_eq!(std::fs::read(&path).unwrap(), before);

        let review = theme.preview_theme_backup(&backup.to_string()).unwrap();
        assert_eq!(review["current"], modified);
        let mut invalid_review = review.clone();
        invalid_review["backup"]["theme"]["contrast"] = json!("max");
        assert!(
            theme
                .restore_theme_backup(&invalid_review.to_string())
                .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), before);

        assert_eq!(
            theme.restore_theme_backup(&review.to_string()).unwrap(),
            backup
        );
        assert_eq!(theme.read().unwrap(), backup);
    }
}
