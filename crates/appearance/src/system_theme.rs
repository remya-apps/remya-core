use crate::environment::Environment;
use crate::files::{FileChange, key_file, read_optional};
use crate::{SystemThemeMode, SystemThemeState, ThemeTargetResult, ThemeTargetStatus};
use gio::glib::{self, variant::ToVariant};
use gio::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const SCHEMA: &str = "org.gnome.desktop.interface";

pub(crate) struct Context {
    pub config: PathBuf,
    pub themes: Vec<PathBuf>,
    pub gtk4: bool,
    pub gnome: Option<gio::Settings>,
    pub verify_backend: bool,
    pub environment: Environment,
}

impl Context {
    pub fn current() -> Result<Self, String> {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute());
        let config = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| home.as_ref().map(|path| path.join(".config")))
            .ok_or("An absolute HOME or XDG_CONFIG_HOME is required")?;
        let mut themes = vec![];
        if let Some(data) = env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
        {
            themes.push(data.join("themes"));
        } else if let Some(home) = &home {
            themes.push(home.join(".local/share/themes"));
        }
        if let Some(home) = &home {
            themes.push(home.join(".themes"));
        }
        let data_dirs = env::var("XDG_DATA_DIRS")
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        themes.extend(
            data_dirs
                .split(':')
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|path| path.join("themes")),
        );
        static GTK4_INSTALLED: OnceLock<bool> = OnceLock::new();
        let gtk4 = config.join("gtk-4.0/settings.ini").exists()
            || *GTK4_INSTALLED.get_or_init(|| {
                Command::new("ldconfig")
                    .arg("-p")
                    .output()
                    .is_ok_and(|output| {
                        output.status.success()
                            && String::from_utf8_lossy(&output.stdout).contains("libgtk-4.so.1")
                    })
            });
        let gnome = gio::SettingsSchemaSource::default()
            .and_then(|source| source.lookup(SCHEMA, true))
            .map(|schema| gio::Settings::new_full(&schema, None::<&gio::SettingsBackend>, None));
        let environment = Environment::current(&config)?;
        Ok(Self {
            config,
            themes,
            gtk4,
            gnome,
            verify_backend: true,
            environment,
        })
    }

    pub fn lock(&self) -> Result<UpdateLock, String> {
        let directory = self.config.join("remya/shared");
        fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(directory.join(".system-theme.lock"))
            .map_err(|error| error.to_string())?;
        lock.try_lock()
            .map_err(|error| format!("Another appearance update is in progress: {error}"))?;
        Ok(UpdateLock(lock))
    }
}

/// Unlocks explicitly: closing the file is not enough while a child process
/// forked by another thread still holds a copy of it.
pub(crate) struct UpdateLock(File);

impl Drop for UpdateLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

impl SystemThemeMode {
    fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
    fn scheme(self) -> &'static str {
        match self {
            Self::Light => "prefer-light",
            Self::Dark => "prefer-dark",
        }
    }
    fn gtk3(self) -> &'static str {
        match self {
            Self::Light => "0",
            Self::Dark => "1",
        }
    }
}

pub(crate) fn result(
    name: &str,
    status: ThemeTargetStatus,
    detail: impl Into<String>,
) -> ThemeTargetResult {
    ThemeTargetResult {
        name: name.into(),
        status,
        detail: detail.into(),
    }
}

pub(crate) fn gtk_settings(context: &Context, toolkit: &str) -> Result<glib::KeyFile, String> {
    let path = context.config.join(toolkit).join("settings.ini");
    let bytes = read_optional(&path)?.unwrap_or_default();
    let text =
        std::str::from_utf8(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    key_file(text).map_err(|error| format!("{}: {error}", path.display()))
}

fn gtk_mode(settings: &glib::KeyFile, gtk4: bool) -> Option<SystemThemeMode> {
    if gtk4 {
        match settings
            .string("Settings", "gtk-interface-color-scheme")
            .ok()?
            .as_str()
        {
            "dark" | "2" => Some(SystemThemeMode::Dark),
            "light" | "3" => Some(SystemThemeMode::Light),
            _ => None,
        }
    } else {
        match settings
            .string("Settings", "gtk-application-prefer-dark-theme")
            .ok()
            .as_deref()
        {
            Some("1" | "true") => Some(SystemThemeMode::Dark),
            Some("0" | "false") => Some(SystemThemeMode::Light),
            _ => None,
        }
    }
}

fn read_context(context: &Context) -> Result<(SystemThemeState, Option<SystemThemeMode>), String> {
    let mut mode = None;
    let mut targets = vec![];
    if let Some(settings) = &context.gnome {
        if settings
            .settings_schema()
            .is_some_and(|schema| schema.has_key("color-scheme"))
        {
            let value = settings.string("color-scheme");
            mode = match value.as_str() {
                "prefer-dark" => Some(SystemThemeMode::Dark),
                "prefer-light" => Some(SystemThemeMode::Light),
                _ => None,
            };
            targets.push(result(
                "GNOME / libadwaita",
                ThemeTargetStatus::Detected,
                format!("color-scheme={value}"),
            ));
        } else {
            targets.push(result(
                "GNOME / libadwaita",
                ThemeTargetStatus::Unavailable,
                "Color-scheme schema key is not installed",
            ));
        }
    } else {
        targets.push(result(
            "GNOME / libadwaita",
            ThemeTargetStatus::Unavailable,
            "GNOME settings schema is not installed",
        ));
    }
    let mut gtk_modes = [None; 2];
    for (index, (name, toolkit, is_gtk4)) in
        [("GTK 3", "gtk-3.0", false), ("GTK 4", "gtk-4.0", true)]
            .into_iter()
            .enumerate()
    {
        if is_gtk4 && !context.gtk4 {
            targets.push(result(
                name,
                ThemeTargetStatus::Unavailable,
                "Toolkit is not installed",
            ));
            continue;
        }
        let settings = gtk_settings(context, toolkit)?;
        let detected = gtk_mode(&settings, is_gtk4);
        gtk_modes[index] = detected;
        let detail = detected
            .map(|value| format!("{} preference", value.name()))
            .unwrap_or_else(|| "No explicit user color preference".into());
        targets.push(result(name, ThemeTargetStatus::Detected, detail));
    }
    let explicit = mode.or(match gtk_modes {
        [Some(first), Some(second)] if first != second => None,
        [first, second] => first.or(second),
    });
    mode = mode.or(gtk_modes[0]).or(gtk_modes[1]);
    if mode.is_none()
        && let Some(settings) = &context.gnome
        && settings
            .settings_schema()
            .is_some_and(|schema| schema.has_key("gtk-theme"))
    {
        let theme = settings.string("gtk-theme");
        mode = Some(if theme.to_lowercase().ends_with("-dark") {
            SystemThemeMode::Dark
        } else {
            SystemThemeMode::Light
        });
    }
    targets.extend(context.environment.read()?);
    Ok((SystemThemeState { mode, targets }, explicit))
}

fn theme_exists(name: &str, roots: &[PathBuf]) -> bool {
    if name.contains('/') || matches!(name, "." | "..") {
        return false;
    }
    matches!(name, "Adwaita" | "Adwaita-dark")
        || roots.iter().any(|root| {
            ["gtk-3.0/gtk.css", "gtk-4.0/gtk.css"]
                .iter()
                .any(|css| root.join(name).join(css).is_file())
        })
}

fn theme_variant(current: &str, mode: SystemThemeMode, roots: &[PathBuf]) -> Option<String> {
    if current.contains('/')
        || current.chars().any(char::is_control)
        || matches!(current, "." | ".." | "")
    {
        return None;
    }
    let lower = current.to_lowercase();
    let candidates = match mode {
        SystemThemeMode::Dark if lower.ends_with("-dark") => return Some(current.into()),
        SystemThemeMode::Dark => {
            let base = if lower.ends_with("-light") {
                &current[..current.len() - 6]
            } else {
                current
            };
            vec![format!("{base}-dark"), format!("{base}-Dark")]
        }
        SystemThemeMode::Light if lower.ends_with("-dark") => {
            let base = &current[..current.len() - 5];
            vec![
                base.into(),
                format!("{base}-light"),
                format!("{base}-Light"),
            ]
        }
        SystemThemeMode::Light => return Some(current.into()),
    };
    candidates
        .into_iter()
        .find(|candidate| theme_exists(candidate, roots))
}

pub(crate) struct SettingChange {
    key: &'static str,
    original: Option<glib::Variant>,
    previous: glib::Variant,
    value: glib::Variant,
}

pub(crate) fn setting_change(
    settings: &gio::Settings,
    key: &'static str,
    value: glib::Variant,
) -> Result<Option<SettingChange>, String> {
    let schema = settings
        .settings_schema()
        .ok_or("Missing GNOME settings schema")?;
    if !schema.has_key(key) {
        return Ok(None);
    }
    if settings.value(key) == value {
        return Ok(None);
    }
    if !settings.is_writable(key) {
        return Err(format!(
            "GNOME {key} is locked; no appearance settings were changed"
        ));
    }
    if !schema.key(key).range_check(&value) {
        return Err(format!("GNOME {key} rejects the requested value"));
    }
    Ok(Some(SettingChange {
        key,
        original: settings.user_value(key),
        previous: settings.value(key),
        value,
    }))
}

/// GNOME settings and file edits applied together, or rolled back together.
pub(crate) struct AppearancePlan {
    pub settings_changes: Vec<SettingChange>,
    pub files: Vec<FileChange>,
    pub targets: Vec<ThemeTargetResult>,
}

fn prepare_context(context: &Context, mode: SystemThemeMode) -> Result<AppearancePlan, String> {
    let mut settings_changes = vec![];
    let mut targets = vec![];
    if let Some(settings) = &context.gnome {
        let schema = settings.settings_schema().ok_or("Missing GNOME schema")?;
        if schema.has_key("color-scheme") {
            let change = setting_change(settings, "color-scheme", mode.scheme().to_variant())?;
            targets.push(result(
                "GNOME / libadwaita",
                if change.is_some() {
                    ThemeTargetStatus::Applied
                } else {
                    ThemeTargetStatus::Unchanged
                },
                format!("color-scheme={}", mode.scheme()),
            ));
            settings_changes.extend(change);
        } else {
            targets.push(result(
                "GNOME / libadwaita",
                ThemeTargetStatus::Unavailable,
                "Color-scheme schema key is not installed",
            ));
        }
        if schema.has_key("gtk-theme") {
            let current = settings.string("gtk-theme");
            if let Some(name) = theme_variant(&current, mode, &context.themes) {
                let change = setting_change(settings, "gtk-theme", name.to_variant())?;
                targets.push(result(
                    "GTK theme variant",
                    if change.is_some() {
                        ThemeTargetStatus::Applied
                    } else {
                        ThemeTargetStatus::Unchanged
                    },
                    name,
                ));
                settings_changes.extend(change);
            } else {
                targets.push(result(
                    "GTK theme variant",
                    ThemeTargetStatus::Unavailable,
                    "No matching installed theme variant; the selected theme is retained",
                ));
            }
        }
    } else {
        targets.push(result(
            "GNOME / libadwaita",
            ThemeTargetStatus::Unavailable,
            "GNOME settings schema is not installed",
        ));
    }
    let mut files = vec![];
    for (name, toolkit, is_gtk4) in [("GTK 3", "gtk-3.0", false), ("GTK 4", "gtk-4.0", true)] {
        if is_gtk4 && !context.gtk4 {
            targets.push(result(
                name,
                ThemeTargetStatus::Unavailable,
                "Toolkit is not installed",
            ));
            continue;
        }
        let settings = gtk_settings(context, toolkit)?;
        let mut edits = if is_gtk4 {
            vec![
                ("gtk-interface-color-scheme", Some(mode.name().into())),
                ("gtk-application-prefer-dark-theme", None),
            ]
        } else {
            vec![(
                "gtk-application-prefer-dark-theme",
                Some(mode.gtk3().into()),
            )]
        };
        if let Ok(current) = settings.string("Settings", "gtk-theme-name")
            && let Some(name) = theme_variant(&current, mode, &context.themes)
        {
            edits.push(("gtk-theme-name", Some(name)));
        }
        let file = FileChange::prepare(&context.config.join(toolkit).join("settings.ini"), &edits)?;
        targets.push(result(
            name,
            if file.changed() {
                ThemeTargetStatus::Applied
            } else {
                ThemeTargetStatus::Unchanged
            },
            format!(
                "{}={}",
                if is_gtk4 {
                    "gtk-interface-color-scheme"
                } else {
                    "gtk-application-prefer-dark-theme"
                },
                if is_gtk4 { mode.name() } else { mode.gtk3() }
            ),
        ));
        files.push(file);
    }
    let (environment_files, environment_targets) = context.environment.prepare(mode)?;
    files.extend(environment_files);
    targets.extend(environment_targets);
    Ok(AppearancePlan {
        settings_changes,
        files,
        targets,
    })
}

fn verify_setting(
    settings: &gio::Settings,
    key: &str,
    expected: &glib::Variant,
    fresh_process: bool,
) -> Result<(), String> {
    if settings.value(key) != *expected || read_setting(settings, key, fresh_process)? != *expected
    {
        return Err(format!("GNOME {key} readback failed"));
    }
    Ok(())
}

fn read_setting(
    settings: &gio::Settings,
    key: &str,
    fresh_process: bool,
) -> Result<glib::Variant, String> {
    if fresh_process {
        let read = Command::new("gsettings")
            .args(["get", SCHEMA, key])
            .output()
            .map_err(|error| format!("Cannot independently verify GNOME {key}: {error}"))?;
        if !read.status.success() {
            return Err(format!("Cannot independently verify GNOME {key}"));
        }
        let text = String::from_utf8(read.stdout).map_err(|error| error.to_string())?;
        glib::Variant::parse(None, text.trim()).map_err(|error| error.to_string())
    } else {
        Ok(settings.value(key))
    }
}

impl AppearancePlan {
    pub fn apply(self, context: &Context) -> Result<Vec<ThemeTargetResult>, String> {
        let Self {
            settings_changes,
            files,
            targets,
        } = self;
        let mut attempted_files = 0;
        let mut settings_attempted = false;
        let update = (|| -> Result<(), String> {
            for file in &files {
                attempted_files += 1;
                if file.changed() {
                    file.apply()?;
                }
            }
            if let Some(settings) = &context.gnome {
                for change in &settings_changes {
                    if read_setting(settings, change.key, context.verify_backend)?
                        != change.previous
                    {
                        return Err(format!(
                            "GNOME {} changed externally; not overwritten",
                            change.key
                        ));
                    }
                }
                settings.delay();
                settings_attempted = true;
                for change in &settings_changes {
                    settings
                        .set_value(change.key, &change.value)
                        .map_err(|error| error.to_string())?;
                }
                settings.apply();
                gio::Settings::sync();
                for change in &settings_changes {
                    verify_setting(settings, change.key, &change.value, context.verify_backend)?;
                }
            }
            Ok(())
        })();
        if let Err(error) = update {
            let mut rollback_errors = vec![];
            if settings_attempted && let Some(settings) = &context.gnome {
                settings.revert();
                for change in &settings_changes {
                    match read_setting(settings, change.key, context.verify_backend) {
                        Ok(current) if current == change.previous => continue,
                        Ok(current) if current == change.value => {}
                        _ => {
                            rollback_errors.push(format!(
                                "GNOME {} changed externally or cannot be read; retained",
                                change.key
                            ));
                            continue;
                        }
                    }
                    if let Some(original) = &change.original {
                        if let Err(error) = settings.set_value(change.key, original) {
                            rollback_errors.push(error.to_string());
                        }
                    } else {
                        settings.reset(change.key);
                    }
                }
                settings.apply();
                gio::Settings::sync();
                for change in &settings_changes {
                    if let Err(error) = verify_setting(
                        settings,
                        change.key,
                        &change.previous,
                        context.verify_backend,
                    ) {
                        rollback_errors.push(error);
                    }
                }
            }
            for file in files[..attempted_files]
                .iter()
                .rev()
                .filter(|file| file.changed())
            {
                if let Err(error) = file.rollback() {
                    rollback_errors.push(error);
                }
            }
            return Err(if rollback_errors.is_empty() {
                format!("{error}. Changes were rolled back")
            } else {
                format!(
                    "{error}. Rollback incomplete: {}",
                    rollback_errors.join("; ")
                )
            });
        }
        Ok(targets)
    }
}

fn apply_context(
    context: &Context,
    mode: SystemThemeMode,
    snapshot: Option<&Path>,
) -> Result<SystemThemeState, String> {
    let _lock = context.lock()?;
    let mut plan = prepare_context(context, mode)?;
    if let Some(path) = snapshot {
        plan.files.push(snapshot_change(path, mode)?);
    }
    let targets = plan.apply(context)?;
    Ok(SystemThemeState {
        mode: Some(mode),
        targets,
    })
}

pub const APPLY_TO_SYSTEM: &str = "themes.apply-to-system";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    mode: SystemThemeMode,
}

fn snapshot_change(path: &Path, mode: SystemThemeMode) -> Result<FileChange, String> {
    let exists = path.try_exists().map_err(|error| error.to_string())?;
    FileChange::prepare_text(path, |original| {
        if exists || !original.is_empty() {
            toml::from_str::<Snapshot>(original).map_err(|error| error.to_string())?;
        }
        toml::to_string(&Snapshot { mode }).map_err(|error| error.to_string())
    })
}

/// Tracks explicitly managed desktop appearance independently of the Remya theme.
pub struct DesktopTheme {
    path: PathBuf,
    saved: Option<SystemThemeMode>,
    system: SystemThemeState,
    detected: Option<SystemThemeMode>,
    error: Option<String>,
    write_error: Option<String>,
}

impl DesktopTheme {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            saved: None,
            system: SystemThemeState {
                mode: None,
                targets: vec![],
            },
            detected: None,
            error: None,
            write_error: None,
        }
    }

    fn read(&mut self, context: &Context) -> Result<Option<String>, String> {
        (self.system, self.detected) = read_context(context)?;
        let original = read_optional(&self.path)?
            .map(String::from_utf8)
            .transpose()
            .map_err(|error| format!("{}: {error}", self.path.display()))?;
        self.saved = original
            .as_deref()
            .map(|text| {
                toml::from_str::<Snapshot>(text)
                    .map(|snapshot| snapshot.mode)
                    .map_err(|error| format!("{}: {error}", self.path.display()))
            })
            .transpose()?;
        Ok(original)
    }

    pub fn refresh(&mut self) {
        let result = Context::current().and_then(|context| self.refresh_with(&context));
        self.error = result.err();
    }

    fn refresh_with(&mut self, context: &Context) -> Result<(), String> {
        let original = self.read(context)?;
        if let (Some(original), Some(saved), Some(detected)) = (original, self.saved, self.detected)
            && saved != detected
            && self.write_error.is_none()
        {
            let updated =
                toml::to_string(&Snapshot { mode: detected }).map_err(|error| error.to_string())?;
            FileChange::replace_text(&self.path, &original, updated)?;
            self.saved = Some(detected);
        }
        Ok(())
    }

    pub fn system(&self) -> &SystemThemeState {
        &self.system
    }

    pub fn state(&self) -> Value {
        let live = self.system.mode;
        json!({
            "saved": self.saved,
            "system": live,
            "conflict": matches!((self.saved, self.detected), (Some(saved), Some(detected)) if saved != detected),
            "error": self.error.as_ref().or(self.write_error.as_ref()),
            "targets": self.system.targets,
        })
    }

    pub fn manage(&mut self) -> Result<Value, String> {
        self.refresh();
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        if self.saved.is_none() {
            return self.resolve("system");
        }
        Ok(self.state())
    }

    pub fn apply(&mut self, mode: SystemThemeMode) -> Result<Value, String> {
        self.apply_with(&Context::current()?, mode)
    }

    fn apply_with(&mut self, context: &Context, mode: SystemThemeMode) -> Result<Value, String> {
        self.system = match apply_context(context, mode, Some(&self.path)) {
            Ok(system) => system,
            Err(error) => {
                let _ = self.read(context);
                self.write_error = Some(error.clone());
                return Err(error);
            }
        };
        self.detected = Some(mode);
        self.saved = Some(mode);
        self.error = None;
        self.write_error = None;
        Ok(self.state())
    }

    pub fn resolve(&mut self, source: &str) -> Result<Value, String> {
        let context = Context::current()?;
        self.read(&context)?;
        match source {
            "system" => {
                let mode = self
                    .system
                    .mode
                    .ok_or("System appearance cannot be detected")?;
                let _lock = context.lock()?;
                snapshot_change(&self.path, mode)?.apply()?;
                self.saved = Some(mode);
                self.error = None;
                self.write_error = None;
                Ok(self.state())
            }
            "settings" => self.apply_with(
                &context,
                self.saved.ok_or("Desktop appearance is not managed")?,
            ),
            _ => Err("InvalidArgument:Unknown appearance resolution".into()),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
