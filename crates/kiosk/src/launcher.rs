use gio::prelude::*;
use serde::Serialize;
use std::{
    ffi::{OsStr, OsString},
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::Command,
};

pub const CAGE: &str = "/usr/bin/cage";
pub const SESSION_LAUNCHER: &str = "/usr/lib/remya-core/remya-kiosk-session";
pub const SESSION_ENTRY: &str = "/usr/share/wayland-sessions/remya-kiosk.desktop";
const SYSTEM_APPS: &str = "/usr/share/applications";

#[derive(Serialize)]
pub struct Application {
    id: String,
    name: String,
    icon: Option<String>,
}

pub struct Launcher {
    argv: Vec<OsString>,
    working_dir: Option<PathBuf>,
}

pub fn valid_id(id: &str) -> bool {
    id.len() <= 255
        && id.ends_with(".desktop")
        && !id.starts_with(['-', '.'])
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".-_+".contains(&byte))
}

fn argv(entry: &str) -> Result<Vec<OsString>, String> {
    let mut result: Vec<OsString> = Vec::new();
    for (index, argument) in gio::glib::shell_parse_argv(entry)
        .map_err(|error| format!("Invalid desktop Exec: {error}"))?
        .into_iter()
        .enumerate()
    {
        let arg = argument.to_str().ok_or("Desktop Exec is not Unicode")?;
        if matches!(arg, "%f" | "%F" | "%u" | "%U") && index != 0 {
            continue;
        }
        let mut output = String::new();
        let mut chars = arg.chars();
        while let Some(ch) = chars.next() {
            if ch == '%' {
                if chars.next() != Some('%') {
                    return Err("Desktop Exec uses an unsupported field code".into());
                }
                output.push('%');
            } else {
                output.push(ch);
            }
        }
        result.push(output.into());
    }
    if result.first().is_none_or(|program| {
        let path = Path::new(program);
        program.is_empty() || path.file_name().is_none()
    }) {
        return Err("Desktop entry has no valid executable".into());
    }
    Ok(result)
}

impl Launcher {
    fn from_entry(entry: &gio::DesktopAppInfo) -> Result<Self, String> {
        if entry.is_hidden()
            || entry.boolean("NoDisplay")
            || entry.boolean("Terminal")
            || entry.string("Type").as_deref() != Some("Application")
        {
            return Err("Kiosk requires a visible graphical application".into());
        }
        let command = entry.string("Exec").ok_or("Desktop entry has no Exec")?;
        let mut argv = argv(&command)?;
        let program = Path::new(&argv[0]);
        let path = if program.is_absolute() {
            program.to_owned()
        } else if program.file_name() == Some(program.as_os_str()) {
            Path::new("/usr/bin").join(program)
        } else {
            return Err("Desktop Exec has a relative path".into());
        };
        argv[0] = trusted_path(&path)
            .filter(|path| path.starts_with("/usr"))
            .filter(|path| {
                fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.mode() & 0o111 != 0)
            })
            .ok_or("Kiosk requires a trusted system executable")?
            .into_os_string();
        let working_dir = entry
            .string("Path")
            .filter(|s| !s.is_empty())
            .map(|s| PathBuf::from(s.as_str()));
        if working_dir
            .as_ref()
            .is_some_and(|dir| !dir.is_absolute() || !dir.is_dir() || trusted_path(dir).is_none())
        {
            return Err("Desktop application working directory is not trusted".into());
        }
        Ok(Self { argv, working_dir })
    }

    pub fn from_id(id: &str) -> Result<Self, String> {
        if !valid_id(id) {
            return Err("InvalidArgument:Invalid desktop application ID".into());
        }
        let entry = Self::system_entry(id)
            .ok_or("Unavailable:Kiosk requires a system-installed desktop application")?;
        Self::from_entry(&entry).map_err(|error| format!("Unavailable:{error}"))
    }

    fn system_entry(id: &str) -> Option<gio::DesktopAppInfo> {
        let desktop = Path::new(SYSTEM_APPS).join(id);
        let path = trusted_path(&desktop).filter(|path| path.starts_with(SYSTEM_APPS))?;
        gio::DesktopAppInfo::from_filename(path)
    }

    pub fn installed() -> Vec<Application> {
        let Ok(entries) = fs::read_dir(SYSTEM_APPS) else {
            return vec![];
        };
        let mut applications = entries
            .flatten()
            .filter_map(|entry| {
                let id = entry.file_name().into_string().ok()?;
                if !valid_id(&id) {
                    return None;
                }
                let app = Self::system_entry(&id)?;
                Self::from_entry(&app).ok()?;
                Some(Application {
                    id,
                    name: app.display_name().to_string(),
                    icon: app
                        .icon()
                        .and_then(|i| i.to_string())
                        .map(|s| s.to_string()),
                })
            })
            .collect::<Vec<_>>();
        applications.sort_by_cached_key(|app| (app.name.to_lowercase(), app.id.clone()));
        applications
    }

    pub fn cage(&self, executable: &Path) -> Command {
        let mut command = Command::new(executable);
        command.arg("--").args(&self.argv);
        if let Some(path) = &self.working_dir {
            command.current_dir(path);
        }
        command
    }

    pub fn directory(&self) -> Option<&Path> {
        self.working_dir.as_deref()
    }

    pub fn arguments(&self) -> impl Iterator<Item = &OsStr> {
        self.argv.iter().map(OsString::as_os_str)
    }

    #[cfg(test)]
    pub fn probe(arguments: &[&str]) -> Self {
        Self {
            argv: arguments.iter().map(OsString::from).collect(),
            working_dir: None,
        }
    }
}

fn trusted_path(path: &Path) -> Option<PathBuf> {
    let canonical = path.canonicalize().ok()?;
    for item in path.ancestors().chain(canonical.ancestors()) {
        let meta = fs::metadata(item).ok()?;
        if meta.uid() != 0 || meta.mode() & 0o022 != 0 {
            return None;
        }
    }
    Some(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_validates_ids_and_keeps_argv_literal() {
        assert!(valid_id("org.example-player.desktop"));
        assert!(!valid_id("../local.desktop"));
        assert!(!valid_id("-foo.desktop"));
        assert!(!valid_id("a.desktop/b.desktop"));
        assert_eq!(
            argv(r#"browser "--name=a b" "%U" "literal%%path" '$HOME'"#).unwrap(),
            ["browser", "--name=a b", "literal%path", "$HOME"]
        );
        assert!(argv("%u browser").is_err());
        assert!(argv("browser %x").is_err());
        assert!(argv("browser --file=%f").is_err());
    }
}
