//! Theme discovery in the icon and XCursor search paths.
use gio::glib;
use rustix::fs::OFlags;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// Reads a regular file of at most `limit` bytes; links are followed, devices and
/// FIFOs refused, so a theme cannot make the service read without end.
pub(super) fn read_small(path: &Path, limit: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(OFlags::NONBLOCK.bits() as i32)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    let mut bytes = vec![];
    file.take(limit + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}

/// A theme folder name Settings may place in configuration and paths.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !matches!(name, "." | "..")
        && !name.starts_with('.')
        // A leading '-' would be read as an option by kwriteconfig6 and hyprctl.
        && !name.starts_with('-')
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '"' | '\\' | '$' | '`'))
}

/// The folders searched for themes, in priority order.
#[derive(Clone, Debug)]
pub struct Roots {
    /// Where Settings installs packs: `$XDG_DATA_HOME/icons`.
    pub user: PathBuf,
    pub home: PathBuf,
    /// The freedesktop icon theme search path.
    pub icons: Vec<PathBuf>,
    /// The XCursor search path: `XCURSOR_PATH` when set, otherwise the icon path.
    pub cursors: Vec<PathBuf>,
}

impl Roots {
    pub fn current() -> Result<Self, String> {
        let absolute = |name: &str| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        let home = absolute("HOME").ok_or("An absolute HOME is required")?;
        let data = absolute("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        let dirs = std::env::var("XDG_DATA_DIRS")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let cursor_path = std::env::var("XCURSOR_PATH").ok();
        Ok(Self::new(home, data, &dirs, cursor_path.as_deref()))
    }

    pub fn new(home: PathBuf, data: PathBuf, data_dirs: &str, cursor_path: Option<&str>) -> Self {
        let user = data.join("icons");
        let mut icons = vec![user.clone(), home.join(".icons")];
        icons.extend(
            data_dirs
                .split(':')
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join("icons")),
        );
        icons.push("/usr/share/pixmaps".into());
        dedupe(&mut icons);
        let mut cursors = match cursor_path.filter(|p| !p.is_empty()) {
            Some(path) => path
                .split(':')
                .filter_map(|p| match p.strip_prefix("~/") {
                    Some(rest) => Some(home.join(rest)),
                    None => Some(PathBuf::from(p)).filter(|p| p.is_absolute()),
                })
                .collect(),
            None => icons.clone(),
        };
        dedupe(&mut cursors);
        Self {
            user,
            home,
            icons,
            cursors,
        }
    }

    /// Every searched folder with its purpose, for the folder list on the pages.
    pub fn folders(&self) -> Vec<Value> {
        let mut all = self.icons.clone();
        all.extend(self.cursors.iter().cloned());
        dedupe(&mut all);
        all.iter()
            .map(|path| {
                json!({
                    "path": path.display().to_string(),
                    "icons": self.icons.contains(path),
                    "cursors": self.cursors.contains(path),
                    "user": *path == self.user,
                    "exists": path.is_dir(),
                })
            })
            .collect()
    }
}

fn dedupe(paths: &mut Vec<PathBuf>) {
    let mut seen = vec![];
    paths.retain(|p| {
        let fresh = !seen.contains(p);
        seen.push(p.clone());
        fresh
    });
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub comment: String,
    /// An icon theme: `index.theme` lists icon directories.
    pub icons: bool,
    /// An XCursor theme: a `cursors` folder.
    pub cursors: bool,
    /// A Hyprcursor theme: a `hyprcursors` folder with a manifest.
    pub scalable: bool,
    /// `Hidden=true`: a fallback theme left out of pickers unless it is in use.
    pub hidden: bool,
    /// Installed in the user's folder, so Settings may remove it.
    pub user: bool,
    pub path: String,
}

pub(super) fn index(dir: &Path) -> Option<glib::KeyFile> {
    let bytes = read_small(&dir.join("index.theme"), 1024 * 1024)?;
    let file = glib::KeyFile::new();
    file.load_from_bytes(&glib::Bytes::from_owned(bytes), glib::KeyFileFlags::NONE)
        .ok()?;
    Some(file)
}

pub(super) fn cursor_kinds(dir: &Path) -> (bool, bool) {
    let cursors = dir.join("cursors");
    let xcursor = ["default", "left_ptr"]
        .iter()
        .any(|n| cursors.join(n).exists());
    let scalable = dir.join("hyprcursors").is_dir()
        && ["manifest.hl", "manifest.toml"]
            .iter()
            .any(|m| dir.join(m).is_file());
    (xcursor, scalable)
}

pub(super) fn inspect(dir: &Path, id: &str) -> Pack {
    let theme = index(dir);
    let text = |key: &str| {
        theme
            .as_ref()
            .and_then(|t| t.locale_string("Icon Theme", key, None).ok())
            .map(|s| s.to_string())
            .unwrap_or_default()
    };
    let hidden = theme
        .as_ref()
        .and_then(|t| t.boolean("Icon Theme", "Hidden").ok())
        .unwrap_or(false);
    let (cursors, scalable) = cursor_kinds(dir);
    Pack {
        id: id.into(),
        name: Some(text("Name"))
            .filter(|n| !n.is_empty())
            .unwrap_or(id.into()),
        comment: text("Comment"),
        icons: id != "hicolor" && !text("Directories").trim().is_empty(),
        cursors,
        scalable,
        hidden,
        user: false,
        path: dir.display().to_string(),
    }
}

/// Installed themes by folder name; earlier roots take precedence, as in lookups.
pub fn list(roots: &Roots) -> Vec<Pack> {
    let mut found: BTreeMap<String, Pack> = BTreeMap::new();
    let mut all = roots.icons.clone();
    all.extend(roots.cursors.iter().cloned());
    dedupe(&mut all);
    for root in &all {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let Some(id) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !valid_name(&id) || id == "default" || !entry.path().is_dir() {
                continue;
            }
            let mut pack = inspect(&entry.path(), &id);
            pack.icons &= roots.icons.contains(root);
            pack.cursors &= roots.cursors.contains(root);
            pack.scalable &= roots.cursors.contains(root);
            pack.user = *root == roots.user;
            match found.get_mut(&id) {
                Some(first) => {
                    // A theme may be split over several roots; the first one names it.
                    first.icons |= pack.icons;
                    first.cursors |= pack.cursors;
                    first.scalable |= pack.scalable;
                }
                None => {
                    found.insert(id, pack);
                }
            }
        }
    }
    let mut packs: Vec<_> = found
        .into_values()
        .filter(|p| p.icons || p.cursors || p.scalable)
        .collect();
    packs.sort_by_key(|p| p.name.to_lowercase());
    packs
}
