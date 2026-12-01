use super::*;
use std::{collections::BTreeSet, ffi::OsString, io::ErrorKind, os::unix::fs::MetadataExt};

pub(super) fn desktop_fields(text: &str) -> Vec<(String, String)> {
    let mut inside = false;
    let mut fields = vec![];
    for line in text.lines() {
        if line.starts_with('[') {
            inside = line.trim() == "[Desktop Entry]";
        } else if inside
            && !line.starts_with('#')
            && let Some((key, value)) = line.split_once('=')
        {
            fields.push((key.trim().to_string(), value.trim().to_string()));
        }
    }
    fields
}
pub(super) fn field<'a>(fields: &'a [(String, String)], key: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}
/// Desktop Exec quoting, then the string-value escaping the specification layers on top.
pub(super) fn exec_quote(path: &Path) -> String {
    let mut value = path.to_string_lossy().replace('%', "%%");
    for c in ['\\', '"', '`', '$'] {
        value = value.replace(c, &format!("\\{c}"));
    }
    format!("\"{}\"", value.replace('\\', "\\\\"))
}
/// Takes an Exec value after the desktop file's string escapes have been decoded.
pub(super) fn exec_path(exec: &str) -> Option<PathBuf> {
    if exec.contains('\0') {
        return None;
    }
    let args = gio::glib::shell_parse_argv(exec).ok()?;
    let mut args = args.iter().peekable();
    let first = args.next()?.to_str()?;
    let executable = if matches!(first, "env" | "/usr/bin/env" | "/bin/env") {
        args.next_if(|arg| arg.as_os_str() == "--");
        args.find(|arg| {
            let Some((name, value)) = arg.to_str().and_then(|arg| arg.split_once('=')) else {
                return true;
            };
            !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || value.contains('%')
        })?
        .to_str()?
    } else {
        first
    };
    if executable.contains('=') {
        return None;
    }
    let mut parts = executable.split('%');
    let mut path = parts.next()?.to_string();
    while let Some(part) = parts.next() {
        if !part.is_empty() {
            return None;
        }
        path.push('%');
        path.push_str(parts.next()?);
    }
    let path = PathBuf::from(path);
    path.is_absolute().then_some(path)
}

#[derive(Clone)]
pub(super) struct DesktopEntry {
    pub(super) file: PathBuf,
    pub(super) fields: Vec<(String, String)>,
    executable: Option<PathBuf>,
    visible: bool,
}

impl DesktopEntry {
    pub(super) fn read(file: PathBuf) -> Option<Self> {
        let text = fs::read_to_string(&file).ok()?;
        Self::parse(file, &text)
    }

    pub(super) fn parse(file: PathBuf, text: &str) -> Option<Self> {
        use gio::glib::{KeyFile, KeyFileFlags};

        let keys = KeyFile::new();
        keys.load_from_data(text, KeyFileFlags::NONE).ok()?;
        let group = "Desktop Entry";
        let executable = keys
            .string(group, "Exec")
            .ok()
            .and_then(|exec| exec_path(&exec));
        let visible = !["Hidden", "NoDisplay"]
            .iter()
            .any(|key| keys.boolean(group, key).unwrap_or(false));
        Some(Self {
            file,
            fields: desktop_fields(text),
            executable,
            visible,
        })
    }

    pub(super) fn refers_to(&self, path: &Path) -> bool {
        self.executable
            .as_ref()
            .is_some_and(|executable| executable.as_os_str() == path.as_os_str())
    }

    pub(super) fn is_launcher_for(&self, path: &Path) -> bool {
        self.visible && self.refers_to(path)
    }
}

/// The visible entry; hidden ones include the application's URL or folder handlers.
pub(super) fn launcher<'a>(entries: &'a [DesktopEntry], path: &Path) -> Option<&'a DesktopEntry> {
    entries.iter().find(|entry| entry.is_launcher_for(path))
}

pub(super) fn other_application_dirs(
    data: &Path,
    env: impl Fn(&str) -> Option<OsString>,
) -> Vec<PathBuf> {
    let dirs = env("XDG_DATA_DIRS")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let flatpak_dir = |key, fallback| {
        env(key)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or(fallback)
    };
    std::env::split_paths(&dirs)
        .filter(|path| path.is_absolute())
        .map(|path| path.join("applications"))
        .chain(
            [
                flatpak_dir("FLATPAK_USER_DIR", data.join("flatpak")),
                flatpak_dir("FLATPAK_SYSTEM_DIR", "/var/lib/flatpak".into()),
            ]
            .map(|path| path.join("exports/share/applications")),
        )
        .collect()
}

pub(super) fn embedded_desktop_id(name: &str) -> bool {
    name.len() <= 255 && name.ends_with(".desktop") && safe_name(name) == name
}

pub(super) fn desktop_id_taken(directory: &Path, id: &str) -> std::io::Result<bool> {
    fn missing(error: &std::io::Error) -> bool {
        matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
    }
    fn search(
        directory: &Path,
        id: &str,
        seen: &mut BTreeSet<(u64, u64, usize)>,
    ) -> std::io::Result<bool> {
        let metadata = match fs::metadata(directory) {
            Ok(metadata) if metadata.is_dir() => metadata,
            Ok(_) => return Ok(false),
            Err(error) if missing(&error) => return Ok(false),
            Err(error) => return Err(error),
        };
        if !seen.insert((metadata.dev(), metadata.ino(), id.len())) {
            return Ok(false);
        }
        if seen.len() > 4096 {
            return Err(std::io::Error::other(
                "Too many matching desktop directories to check",
            ));
        }
        match fs::symlink_metadata(directory.join(id)) {
            Ok(_) => return Ok(true),
            Err(error) if missing(&error) => (),
            Err(error) => return Err(error),
        }
        // A nested file's ID is its relative path with slashes replaced by dashes.
        for (split, _) in id.match_indices('-') {
            let (prefix, suffix) = (&id[..split], &id[split + 1..]);
            if !matches!(prefix, "" | "." | "..") && search(&directory.join(prefix), suffix, seen)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
    search(directory, id, &mut BTreeSet::new())
}
/// Keeps the application's descriptive keys. Exec and actions never come from the image.
pub(super) fn render_entry(
    embedded: &[(String, String)],
    previous: &[(String, String)],
    path: &Path,
    icon: Option<&str>,
) -> String {
    // Descriptive keys only; anything executable or non-standard stays out of the launcher.
    const KEPT: [&str; 13] = [
        "Name",
        "GenericName",
        "Comment",
        "Categories",
        "Keywords",
        "MimeType",
        "StartupWMClass",
        "StartupNotify",
        "Terminal",
        "OnlyShowIn",
        "NotShowIn",
        "PrefersNonDefaultGPU",
        "SingleMainWindow",
    ];
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let code = field(embedded, "Exec")
        .and_then(|exec| {
            ["%F", "%f", "%U", "%u"]
                .into_iter()
                .find(|c| exec.contains(c))
        })
        .map_or(String::new(), |c| format!(" {c}"));
    let mut text = String::from("[Desktop Entry]\nType=Application\n");
    if field(embedded, "Name").is_none() {
        text += &format!("Name={name}\n");
    }
    // The runtime's optional self-integration prompt must not compete with this launcher.
    text += &format!("Exec=env DESKTOPINTEGRATION=1 {}{code}\n", exec_quote(path));
    if let Some(icon) = icon {
        text += &format!("Icon={icon}\n");
    }
    for (key, value) in embedded {
        let base = key.split('[').next().unwrap_or(key);
        if KEPT.contains(&base) || base.starts_with("X-") {
            text += &format!("{key}={value}\n");
        }
    }
    for key in ["X-AppImage-UpdateURL", "X-AppImage-Homepage"] {
        if field(embedded, key).is_none()
            && let Some(value) = field(previous, key)
        {
            text += &format!("{key}={value}\n");
        }
    }
    text
}
pub(super) fn safe_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || "-_.+ ".contains(*c))
        .collect::<String>()
        .trim()
        .trim_start_matches(['.', '-'])
        .replace(' ', "-")
}
pub(super) fn valid_id(id: &str) -> bool {
    !id.starts_with(['.', '-'])
        && !id.contains('/')
        && id.len() <= 255
        && id.to_lowercase().ends_with(".appimage")
}
