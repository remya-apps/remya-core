//! The current account's standalone single-application kiosk profile.
mod launcher;
mod preview;

use launcher::{CAGE, Launcher, SESSION_ENTRY, SESSION_LAUNCHER};
use preview::Preview;
use rustix::fs::{Mode, OFlags};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

pub const NAME: &str = "kiosk.864aff36";
pub const APP: &str = "kiosk.9ec480c1";
pub const PREVIEW: &str = "kiosk.preview";
pub const IDS: &[&str] = &[NAME, APP, PREVIEW];
pub const CONFIG_FILE: &str = "kiosk.json";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    name: String,
    app: Option<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "Kiosk".into(),
            app: None,
        }
    }
}

fn name(input: &str) -> Result<&str, String> {
    let value = input.trim();
    if value.is_empty() || value.chars().count() > 80 || input.chars().any(char::is_control) {
        return Err(
            "InvalidArgument:Use a name of 1 to 80 characters without control characters".into(),
        );
    }
    Ok(value)
}

fn read_profile(path: &Path) -> Result<Option<Profile>, String> {
    let file = match rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(file) => File::from(file),
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(e) => return Err(format!("Could not read kiosk profile: {e}")),
    };
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Kiosk profile is not a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take(8193)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Could not read kiosk profile: {e}"))?;
    if bytes.len() > 8192 {
        return Err("Kiosk profile exceeds 8 KiB".into());
    }
    let profile: Profile =
        serde_json::from_slice(&bytes).map_err(|e| format!("Invalid kiosk profile: {e}"))?;
    name(&profile.name)?;
    if profile
        .app
        .as_deref()
        .is_some_and(|id| !launcher::valid_id(id))
    {
        return Err("Kiosk profile contains an invalid application ID".into());
    }
    Ok(Some(profile))
}

fn write_profile(path: &Path, profile: &Profile) -> Result<(), String> {
    let directory = path.parent().ok_or("No kiosk profile directory")?;
    let mut bytes = serde_json::to_vec_pretty(profile).map_err(|err| err.to_string())?;
    bytes.push(b'\n');
    (|| -> io::Result<()> {
        fs::create_dir_all(directory)?;
        let mut pending = tempfile::NamedTempFile::new_in(directory)?;
        pending.write_all(&bytes)?;
        pending.as_file().sync_all()?;
        pending.persist(path)?;
        Ok(())
    })()
    .map_err(|err| format!("Could not save kiosk profile: {err}"))
}

pub struct Kiosk {
    path: PathBuf,
    preview: Preview,
}

impl Kiosk {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            preview: Preview::default(),
        }
    }

    pub fn read(&mut self) -> Value {
        self.preview.refresh();
        let (saved, error) = match read_profile(&self.path) {
            Ok(profile) => (profile, None),
            Err(error) => (None, Some(error)),
        };
        let reason = preview::environment().err();
        let apps = Launcher::installed();
        json!({
            "available": reason.is_none(),
            "reason": reason,
            "saved": saved,
            "error": error,
            "apps": apps,
            "preview": self.preview.state(),
            "session_installed": Path::new(SESSION_ENTRY).is_file()
                && Path::new(SESSION_LAUNCHER).is_file(),
        })
    }

    pub fn read_setting(&mut self, id: &str) -> Value {
        let mut state = self.read();
        state["id"] = json!(id);
        state["availability"] = json!("available");
        state["value"] = match id {
            NAME => state["saved"]["name"].clone(),
            APP => state["saved"]["app"].clone(),
            PREVIEW => state["preview"].clone(),
            _ => Value::Null,
        };
        state
    }

    pub fn set(&mut self, id: &str, input: &str) -> Result<Value, String> {
        let input: String =
            serde_json::from_str(input).map_err(|_| "InvalidArgument:Expected a JSON string")?;
        match id {
            NAME | APP => {
                let mut profile = read_profile(&self.path)?.unwrap_or_default();
                if id == NAME {
                    profile.name = name(&input)?.into();
                } else {
                    Launcher::from_id(&input)?;
                    profile.app = Some(input);
                }
                write_profile(&self.path, &profile)?;
            }
            PREVIEW => match input.as_str() {
                "start" => {
                    let profile = read_profile(&self.path)?
                        .ok_or("InvalidArgument:Choose a kiosk application first")?;
                    let app = profile
                        .app
                        .ok_or("InvalidArgument:Choose a kiosk application first")?;
                    self.preview.start(Launcher::from_id(&app)?)?;
                }
                "stop" => self.preview.stop()?,
                _ => return Err("InvalidArgument:Expected start or stop".into()),
            },
            _ => return Err("InvalidArgument:Unknown kiosk setting".into()),
        }
        Ok(self.read())
    }

    pub fn stop_preview(&mut self) -> Result<(), String> {
        self.preview.stop()
    }
}

/// Execute the packaged kiosk login session as its logged-in, unprivileged user.
pub fn run_session() -> Result<(), String> {
    if rustix::process::geteuid().is_root() {
        return Err("Kiosk sessions require an unprivileged account".into());
    }
    // Session launchers use the same account-owned XDG configuration as the daemon.
    let root = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|root| root.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|home| home.is_absolute())
                .map(|home| home.join(".config"))
        })
        .ok_or("Absolute HOME or XDG_CONFIG_HOME required")?;
    let profile = read_profile(&root.join("remya/system").join(CONFIG_FILE))?
        .ok_or("Configure a kiosk profile from this account before selecting this session")?;
    let id = profile.app.ok_or("The kiosk profile has no application")?;
    let launcher = Launcher::from_id(&id)?;
    if !Path::new(CAGE).is_file() {
        return Err("Install Cage before starting this session".into());
    }
    let mut command = launcher.cage(Path::new(CAGE));
    command
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .env_remove("WLR_BACKENDS")
        .env("PATH", "/usr/bin")
        .env("XDG_CURRENT_DESKTOP", "RemyaKiosk")
        .env("XDG_SESSION_DESKTOP", "RemyaKiosk");
    use std::os::unix::process::CommandExt;
    Err(format!("Could not start Cage: {}", command.exec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_do_not_initialize_profile_and_bad_writes_preserve_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_FILE);
        let mut kiosk = Kiosk::new(path.clone());
        assert!(read_profile(&path).unwrap().is_none());
        assert!(kiosk.read()["saved"].is_null());
        assert!(!path.exists());
        assert!(kiosk.set(PREVIEW, r#""start""#).is_err());
        let readback = kiosk.set(NAME, r#""  Café  ""#).unwrap();
        assert_eq!(readback["saved"], json!({"name":"Café","app":null}));
        assert!(kiosk.set(NAME, r#""foo\nbar""#).is_err());
        assert!(kiosk.set(APP, r#""../outside.desktop""#).is_err());
        assert_eq!(read_profile(&path).unwrap().unwrap().name, "Café");
        fs::write(&path, b"corrupt").unwrap();
        assert!(kiosk.set(NAME, r#""would overwrite""#).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"corrupt");
    }
}
