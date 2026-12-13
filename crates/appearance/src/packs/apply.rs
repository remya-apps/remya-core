//! Reading and applying the cursor and icon selection across GNOME, GTK, XCursor,
//! KDE, the shell environments and the running compositor.
use super::catalog::Roots;
use super::{CURSOR_SIZE, CURSOR_THEME, ICON_THEME, SIZES, valid_name};
use crate::files::FileChange;
use crate::system_theme::{AppearancePlan, Context, result, setting_change};
use crate::{ThemeTargetResult, ThemeTargetStatus};
use gio::glib::variant::ToVariant;
use gio::prelude::*;
use remya_display::{Hyprctl, run_bytes};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

const CURSOR_MARKER: &str = "Remy'a Settings cursor";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prefs {
    pub cursor_theme: String,
    pub cursor_size: i32,
    pub icon_theme: String,
}

impl Prefs {
    /// The values under their setting IDs, as the other option features report them.
    pub(super) fn by_id(&self) -> Value {
        json!({
            CURSOR_THEME: self.cursor_theme,
            CURSOR_SIZE: self.cursor_size,
            ICON_THEME: self.icon_theme,
        })
    }
}

fn gnome(context: &Context) -> Result<&gio::Settings, String> {
    let settings = context
        .gnome
        .as_ref()
        .ok_or("The GNOME interface settings schema is not installed")?;
    let schema = settings.settings_schema().ok_or("Missing GNOME schema")?;
    for key in ["cursor-theme", "cursor-size", "icon-theme"] {
        if !schema.has_key(key) {
            return Err(format!("GNOME interface settings have no {key} key"));
        }
    }
    Ok(settings)
}

pub fn read_system() -> Result<Prefs, String> {
    read_context(&Context::current()?)
}

pub(super) fn read_context(context: &Context) -> Result<Prefs, String> {
    let settings = gnome(context)?;
    let prefs = Prefs {
        cursor_theme: settings.string("cursor-theme").into(),
        cursor_size: settings.int("cursor-size"),
        icon_theme: settings.string("icon-theme").into(),
    };
    if !valid_name(&prefs.cursor_theme)
        || !SIZES.contains(&prefs.cursor_size)
        || !valid_name(&prefs.icon_theme)
    {
        return Err("The system cursor or icon selection is outside the supported range".into());
    }
    Ok(prefs)
}

/// One KDE configuration key written with KDE's own tools, with its prior value.
struct KdeChange {
    file: &'static str,
    group: &'static str,
    key: &'static str,
    previous: String,
    value: String,
}

fn kde_tools(context: &Context) -> bool {
    context.config.join("kdeglobals").is_file()
        && ["kreadconfig6", "kwriteconfig6"].iter().all(|tool| {
            Command::new(tool)
                .arg("--help")
                .output()
                .is_ok_and(|o| o.status.success())
        })
}

fn kde_tool(tool: &str, args: &[&str]) -> Result<String, String> {
    let bytes = run_bytes(tool, args, &[], Duration::from_secs(10))?;
    Ok(String::from_utf8_lossy(&bytes)
        .trim_end_matches('\n')
        .to_owned())
}

impl KdeChange {
    fn prepare(
        file: &'static str,
        group: &'static str,
        key: &'static str,
        value: String,
    ) -> Result<Self, String> {
        let previous = kde_tool(
            "kreadconfig6",
            &["--file", file, "--group", group, "--key", key],
        )?;
        Ok(Self {
            file,
            group,
            key,
            previous,
            value,
        })
    }

    fn write(&self, value: &str) -> Result<(), String> {
        let mut args = vec![
            "--file", self.file, "--group", self.group, "--key", self.key,
        ];
        if value.is_empty() {
            args.push("--delete");
        } else {
            args.push(value);
        }
        kde_tool("kwriteconfig6", &args)?;
        let read = kde_tool(
            "kreadconfig6",
            &[
                "--file", self.file, "--group", self.group, "--key", self.key,
            ],
        )?;
        if read != value {
            return Err(format!("KDE {} {} readback failed", self.file, self.key));
        }
        Ok(())
    }
}

/// Cursor or icon changes across GNOME, GTK, XCursor, KDE, the shell environments
/// and the running compositor; every completed step is undone on failure.
struct Change {
    kde: Vec<KdeChange>,
    targets: Vec<ThemeTargetResult>,
}

fn gtk_files(
    context: &Context,
    edits: &[(&str, Option<String>)],
    targets: &mut Vec<ThemeTargetResult>,
) -> Result<Vec<FileChange>, String> {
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
        let file = FileChange::prepare(&context.config.join(toolkit).join("settings.ini"), edits)?;
        targets.push(result(
            name,
            if file.changed() {
                ThemeTargetStatus::Applied
            } else {
                ThemeTargetStatus::Unchanged
            },
            "settings.ini",
        ));
        files.push(file);
    }
    Ok(files)
}

fn status(changed: bool) -> ThemeTargetStatus {
    if changed {
        ThemeTargetStatus::Applied
    } else {
        ThemeTargetStatus::Unchanged
    }
}

fn plan_cursor(
    context: &Context,
    roots: &Roots,
    theme: &str,
    size: i32,
) -> Result<AppearancePlan, String> {
    let settings = gnome(context)?;
    let mut settings_changes = vec![];
    settings_changes.extend(setting_change(
        settings,
        "cursor-theme",
        theme.to_variant(),
    )?);
    settings_changes.extend(setting_change(settings, "cursor-size", size.to_variant())?);
    let mut targets = vec![result(
        "GNOME / GTK",
        status(!settings_changes.is_empty()),
        format!("cursor-theme={theme}, cursor-size={size}"),
    )];
    let mut files = gtk_files(
        context,
        &[
            ("gtk-cursor-theme-name", Some(theme.into())),
            ("gtk-cursor-theme-size", Some(size.to_string())),
        ],
        &mut targets,
    )?;
    // Programs without their own setting use the XCursor "default" theme.
    let defaults: Vec<PathBuf> = [roots.user.clone(), roots.home.join(".icons")]
        .into_iter()
        .map(|r| r.join("default/index.theme"))
        .filter(|p| p.is_file())
        .collect();
    let defaults = if defaults.is_empty() {
        vec![roots.user.join("default/index.theme")]
    } else {
        defaults
    };
    for path in defaults {
        let file =
            FileChange::prepare_group(&path, "Icon Theme", &[("Inherits", Some(theme.into()))])?;
        targets.push(result(
            "XCursor default",
            status(file.changed()),
            path.display().to_string(),
        ));
        files.push(file);
    }
    let size = size.to_string();
    let (environment, environment_targets) = context.environment.prepare_values(
        CURSOR_MARKER,
        &[
            ("XCURSOR_THEME", theme.into()),
            ("XCURSOR_SIZE", size.clone()),
            ("HYPRCURSOR_THEME", theme.into()),
            ("HYPRCURSOR_SIZE", size),
        ],
        "Cursor theme",
    )?;
    files.extend(environment);
    targets.extend(environment_targets);
    Ok(AppearancePlan {
        settings_changes,
        files,
        targets,
    })
}

fn plan_icons(context: &Context, theme: &str) -> Result<AppearancePlan, String> {
    let settings = gnome(context)?;
    let settings_changes: Vec<_> = setting_change(settings, "icon-theme", theme.to_variant())?
        .into_iter()
        .collect();
    let mut targets = vec![result(
        "GNOME / GTK",
        status(!settings_changes.is_empty()),
        format!("icon-theme={theme}"),
    )];
    let files = gtk_files(
        context,
        &[("gtk-icon-theme-name", Some(theme.into()))],
        &mut targets,
    )?;
    Ok(AppearancePlan {
        settings_changes,
        files,
        targets,
    })
}

/// Sets the running compositor's cursor; Ok(false) when no Hyprland session exists.
pub(super) fn set_compositor_cursor(theme: &str, size: i32) -> Result<bool, String> {
    let Ok(instance) = Hyprctl::instance() else {
        return Ok(false);
    };
    let size = size.to_string();
    let output = run_bytes(
        "hyprctl",
        &["-i", &instance, "setcursor", theme, &size],
        &[],
        Duration::from_secs(5),
    )?;
    match String::from_utf8_lossy(&output).trim() {
        "ok" => Ok(true),
        other => Err(format!("Hyprland rejected the cursor theme: {other}")),
    }
}

impl Change {
    fn kde(
        context: &Context,
        keys: &[(&'static str, &'static str, &'static str, String)],
    ) -> Result<Self, String> {
        let mut targets = vec![];
        let kde = if kde_tools(context) {
            keys.iter()
                .map(|(file, group, key, value)| {
                    KdeChange::prepare(file, group, key, value.clone())
                })
                .collect::<Result<Vec<_>, _>>()?
        } else {
            targets.push(result(
                "KDE / Qt",
                ThemeTargetStatus::Unavailable,
                "No KDE configuration or kwriteconfig6; skipped",
            ));
            vec![]
        };
        Ok(Self { kde, targets })
    }

    /// Writes KDE keys, then `plan`; undoes the KDE keys if anything fails.
    fn apply(
        mut self,
        context: &Context,
        plan: impl FnOnce() -> Result<AppearancePlan, String>,
    ) -> Result<Vec<ThemeTargetResult>, String> {
        let mut written = 0;
        let result = (|| {
            for change in &self.kde {
                change.write(&change.value)?;
                written += 1;
            }
            plan()?.apply(context)
        })();
        match result {
            Ok(targets) => {
                if !self.kde.is_empty() {
                    let changed = self.kde.iter().any(|c| c.previous != c.value);
                    self.targets.push(crate::system_theme::result(
                        "KDE / Qt",
                        status(changed),
                        "kdeglobals and kcminputrc",
                    ));
                }
                self.targets.extend(targets);
                Ok(self.targets)
            }
            Err(error) => {
                let failed: Vec<_> = self.kde[..written]
                    .iter()
                    .rev()
                    .filter_map(|c| c.write(&c.previous).err())
                    .collect();
                Err(if failed.is_empty() {
                    error
                } else {
                    format!("{error}. KDE rollback incomplete: {}", failed.join("; "))
                })
            }
        }
    }
}

/// Sets the running compositor's cursor; Ok(false) when there is none.
type Compositor = fn(&str, i32) -> Result<bool, String>;

pub(super) fn apply_cursor_context(
    context: &Context,
    roots: &Roots,
    theme: &str,
    size: i32,
    compositor: Compositor,
) -> Result<Vec<ThemeTargetResult>, String> {
    let _lock = context.lock()?;
    let before = read_context(context)?;
    let live = compositor(theme, size)?;
    let change = Change::kde(
        context,
        &[
            ("kcminputrc", "Mouse", "cursorTheme", theme.into()),
            ("kcminputrc", "Mouse", "cursorSize", size.to_string()),
        ],
    );
    // The compositor may have updated GNOME settings already, so plan only after it.
    let result = change.and_then(|c| c.apply(context, || plan_cursor(context, roots, theme, size)));
    match result {
        Ok(mut targets) => {
            targets.push(result_live(live));
            let after = read_context(context)?;
            if after.cursor_theme != theme || after.cursor_size != size {
                return Err("The cursor theme did not read back".into());
            }
            Ok(targets)
        }
        Err(error) => {
            if live {
                let _ = compositor(&before.cursor_theme, before.cursor_size);
            }
            Err(error)
        }
    }
}

fn result_live(live: bool) -> ThemeTargetResult {
    if live {
        result("Hyprland", ThemeTargetStatus::Applied, "Cursor reloaded")
    } else {
        result(
            "Hyprland",
            ThemeTargetStatus::Unavailable,
            "No running session; applies at the next sign-in",
        )
    }
}

pub(super) fn apply_icons_context(
    context: &Context,
    theme: &str,
) -> Result<Vec<ThemeTargetResult>, String> {
    let _lock = context.lock()?;
    let change = Change::kde(context, &[("kdeglobals", "Icons", "Theme", theme.into())])?;
    let targets = change.apply(context, || plan_icons(context, theme))?;
    if read_context(context)?.icon_theme != theme {
        return Err("The icon theme did not read back".into());
    }
    Ok(targets)
}
