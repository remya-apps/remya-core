//! Icon and cursor theme packs: discovery in the icon search path, cursor previews,
//! installation into the user's icon folder, and the selected cursor and icon themes.
//!
//! The selection is stored by GNOME's interface settings, which GTK and Hyprland
//! (`cursor:sync_gsettings_theme`) follow; Settings keeps its own copy in
//! `themes.toml` for reconciliation and writes the documented toolkit settings too.
mod apply;
mod archive;
mod catalog;
mod install;
mod preview;
#[cfg(test)]
mod tests;

pub use apply::{Prefs, read_system};
pub use catalog::{Pack, Roots, list, valid_name};
pub use install::{install, remove};
pub use preview::cursor_preview;

use crate::ThemeTargetResult;
use crate::files::FileChange;
use crate::system_theme::Context;
use apply::{apply_cursor_context, apply_icons_context, set_compositor_cursor};
use remya_display::atomic_write;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

pub const CURSOR_THEME: &str = "cursor.theme";
pub const CURSOR_SIZE: &str = "cursor.size";
pub const CURSOR_INSTALL: &str = "cursor.install";
pub const CURSOR_REMOVE: &str = "cursor.remove";
pub const CURSOR_FOLDERS: &str = "cursor.folders";
pub const ICON_THEME: &str = "themes.icon-theme";
pub const ICON_INSTALL: &str = "themes.icon-install";
pub const ICON_REMOVE: &str = "themes.icon-remove";
/// `Get cursor-preview:<theme>` returns the theme's preview images.
pub const PREVIEW: &str = "cursor-preview:";
pub const IDS: [&str; 8] = [
    CURSOR_THEME,
    CURSOR_SIZE,
    CURSOR_INSTALL,
    CURSOR_REMOVE,
    CURSOR_FOLDERS,
    ICON_THEME,
    ICON_INSTALL,
    ICON_REMOVE,
];
pub const SIZES: std::ops::RangeInclusive<i32> = 8..=256;

fn invalid(message: impl std::fmt::Display) -> String {
    format!("InvalidArgument:{message}")
}

/// Saved selection, live selection and the installed packs.
pub struct ThemePacks {
    saved_path: PathBuf,
    saved: Option<Prefs>,
    system: Option<Prefs>,
    packs: Vec<Pack>,
    roots: Option<Roots>,
    targets: Vec<ThemeTargetResult>,
    error: Option<String>,
    write_error: Option<String>,
}

pub fn is_setting(id: &str) -> bool {
    IDS.contains(&id)
}

impl ThemePacks {
    pub fn new(saved_path: PathBuf) -> Self {
        Self {
            saved_path,
            saved: None,
            system: None,
            packs: vec![],
            roots: None,
            targets: vec![],
            error: None,
            write_error: None,
        }
    }

    fn read(&mut self, adopt: bool) -> Result<(), String> {
        let roots = Roots::current()?;
        self.packs = list(&roots);
        self.roots = Some(roots);
        self.read_selection(read_system(), adopt)
    }

    fn read_selection(&mut self, system: Result<Prefs, String>, adopt: bool) -> Result<(), String> {
        self.system = system.as_ref().ok().cloned();
        match fs::read_to_string(&self.saved_path) {
            Ok(text) => {
                let saved: Prefs = toml::from_str(&text)
                    .map_err(|e| format!("{}: {e}", self.saved_path.display()))?;
                self.saved = Some(saved);
                if adopt
                    && self.write_error.is_none()
                    && let Ok(system) = &system
                    && self.saved.as_ref() != Some(system)
                {
                    let updated = toml::to_string(system).map_err(|e| e.to_string())?;
                    FileChange::replace_text(&self.saved_path, &text, updated)?;
                    self.saved = Some(system.clone());
                }
            }
            // Until managed, the snapshot follows the live system.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.saved = self.system.clone();
            }
            Err(e) => return Err(format!("{}: {e}", self.saved_path.display())),
        }
        system.map(|_| ())
    }

    pub fn refresh(&mut self) -> Result<(), String> {
        let result = self.read(true);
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
                    .ok_or("System themes cannot be detected")?,
            )?;
        }
        Ok(())
    }

    fn save(&self, prefs: &Prefs) -> Result<(), String> {
        let text = toml::to_string(prefs).map_err(|e| e.to_string())?;
        atomic_write(&self.saved_path, text.as_bytes())
    }

    fn conflicts(&self) -> Vec<&'static str> {
        let (Some(saved), Some(system)) = (&self.saved, &self.system) else {
            return vec![];
        };
        let mut ids = vec![];
        if saved.cursor_theme != system.cursor_theme {
            ids.push(CURSOR_THEME);
        }
        if saved.cursor_size != system.cursor_size {
            ids.push(CURSOR_SIZE);
        }
        if saved.icon_theme != system.icon_theme {
            ids.push(ICON_THEME);
        }
        ids
    }

    pub fn state(&self) -> Value {
        let saved = self.saved.as_ref();
        let in_use = |id: &str| {
            [saved, self.system.as_ref()]
                .into_iter()
                .flatten()
                .any(|p| p.cursor_theme == id || p.icon_theme == id)
        };
        let packs = |f: fn(&Pack) -> bool| {
            self.packs
                .iter()
                .filter(|p| f(p) && (!p.hidden || in_use(&p.id)))
                .collect::<Vec<_>>()
        };
        json!({
            "options": saved.map(Prefs::by_id),
            "saved": saved.map(Prefs::by_id),
            "system": self.system.as_ref().map(Prefs::by_id),
            "conflict": !self.conflicts().is_empty(),
            "conflicts": self.conflicts(),
            "cursor_themes": packs(|p| p.cursors || p.scalable),
            "icon_themes": packs(|p| p.icons),
            "folders": self.roots.as_ref().map(Roots::folders),
            "user_folder": self.roots.as_ref().map(|r| r.user.display().to_string()),
            "targets": self.targets,
            "error": self.error.as_ref().or(self.write_error.as_ref()),
        })
    }

    pub fn setting_value(&self, id: &str) -> Value {
        let state = self.state();
        match id {
            CURSOR_FOLDERS => state["folders"].clone(),
            CURSOR_INSTALL | ICON_INSTALL => state["user_folder"].clone(),
            CURSOR_REMOVE | ICON_REMOVE => json!(
                self.packs
                    .iter()
                    .filter(|p| p.user)
                    .map(|p| &p.id)
                    .collect::<Vec<_>>()
            ),
            _ => state["options"][id].clone(),
        }
    }

    pub fn preview(&mut self, request: &str) -> Result<Value, String> {
        let (theme, size) = match request.rsplit_once('@') {
            Some((theme, size)) => (theme, size.parse().map_err(|_| invalid("Unknown size"))?),
            None => (request, 24),
        };
        let roots = Roots::current()?;
        cursor_preview(&roots, theme, size)
    }

    fn selection(&mut self) -> Result<Prefs, String> {
        self.refresh()?;
        if !self.conflicts().is_empty() {
            return Err(self
                .write_error
                .clone()
                .unwrap_or_else(|| "The saved theme selection could not be updated".into()));
        }
        self.system
            .clone()
            .ok_or_else(|| "Theme settings are not initialized".into())
    }

    fn pack(&self, id: &str, cursor: bool) -> Result<(), String> {
        self.packs
            .iter()
            .any(|p| {
                p.id == id
                    && if cursor {
                        p.cursors || p.scalable
                    } else {
                        p.icons
                    }
            })
            .then_some(())
            .ok_or_else(|| {
                invalid(if cursor {
                    "Unknown cursor theme"
                } else {
                    "Unknown icon theme"
                })
            })
    }

    fn apply(&mut self, next: &Prefs, current: &Prefs) -> Result<(), String> {
        let result = self.write_selection(next, current);
        self.write_error = result.as_ref().err().cloned();
        result
    }

    fn write_selection(&mut self, next: &Prefs, current: &Prefs) -> Result<(), String> {
        let context = Context::current()?;
        let roots = Roots::current()?;
        let mut targets = vec![];
        if next.cursor_theme != current.cursor_theme || next.cursor_size != current.cursor_size {
            targets.extend(apply_cursor_context(
                &context,
                &roots,
                &next.cursor_theme,
                next.cursor_size,
                set_compositor_cursor,
            )?);
        }
        if next.icon_theme != current.icon_theme {
            targets.extend(apply_icons_context(&context, &next.icon_theme)?);
        }
        self.save(next)?;
        self.targets = targets;
        Ok(())
    }

    fn change(&mut self, id: &str, value: &Value) -> Result<Value, String> {
        let text = || {
            value
                .as_str()
                .ok_or_else(|| invalid("Expected a JSON string"))
        };
        match id {
            CURSOR_FOLDERS => {
                return Err(
                    "ReadOnly:The theme folders follow the XDG and XCursor search paths".into(),
                );
            }
            CURSOR_INSTALL | ICON_INSTALL => {
                let installed = install(&Roots::current()?, Path::new(text()?))?;
                let _ = self.refresh();
                let mut state = self.state();
                state["installed"] = json!(installed);
                return Ok(state);
            }
            CURSOR_REMOVE | ICON_REMOVE => {
                let name = text()?;
                self.refresh()?;
                if let Some(saved) = &self.saved
                    && (saved.cursor_theme == name || saved.icon_theme == name)
                {
                    return Err(invalid("Choose another theme before removing this one"));
                }
                remove(&Roots::current()?, name)?;
                let _ = self.refresh();
                return Ok(self.state());
            }
            _ => {}
        }
        let current = self.selection()?;
        let mut next = current.clone();
        match id {
            CURSOR_THEME => {
                let theme = text()?;
                self.pack(theme, true)?;
                next.cursor_theme = theme.into();
            }
            CURSOR_SIZE => {
                next.cursor_size = value
                    .as_i64()
                    .and_then(|v| i32::try_from(v).ok())
                    .filter(|v| SIZES.contains(v))
                    .ok_or_else(|| {
                        invalid(format!(
                            "Use a size from {} to {}",
                            SIZES.start(),
                            SIZES.end()
                        ))
                    })?;
            }
            ICON_THEME => {
                let theme = text()?;
                self.pack(theme, false)?;
                next.icon_theme = theme.into();
            }
            _ => return Err(invalid("Unknown setting")),
        }
        self.apply(&next, &current)?;
        let _ = self.refresh();
        Ok(self.state())
    }

    pub fn set(&mut self, id: &str, input: &str) -> Result<Value, String> {
        let value: Value = serde_json::from_str(input).map_err(|_| invalid("Expected JSON"))?;
        let result = self.change(id, &value).and_then(|mut changed| {
            self.manage()?;
            let mut state = self.state();
            if let Some(installed) = changed.get_mut("installed") {
                state["installed"] = installed.take();
            }
            Ok(state)
        });
        if let Err(error) = &result
            && !error.starts_with("InvalidArgument:")
        {
            let _ = self.refresh();
            self.error = Some(error.clone());
        }
        result
    }

    pub fn resolve(&mut self, source: &str) -> Result<Value, String> {
        self.read(false)?;
        let system = self
            .system
            .clone()
            .ok_or("The system themes cannot be read")?;
        match source {
            "system" => self.save(&system)?,
            "settings" => {
                let saved = self.saved.clone().ok_or("Nothing is saved yet")?;
                self.pack(&saved.cursor_theme, true)?;
                self.pack(&saved.icon_theme, false)?;
                self.apply(&saved, &system)?;
            }
            _ => return Err(invalid("Unknown resolution")),
        }
        self.write_error = None;
        self.refresh()?;
        Ok(self.state())
    }
}
