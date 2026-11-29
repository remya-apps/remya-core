//! AppImage library: one folder, desktop integration and updates from release sources.
//! Long work runs on worker threads because the service state lock must stay available.
//! Images are read with `backhand` as SquashFS, so none is executed; deltas use `zsync-rs`.
use backhand::{FilesystemReader, InnerNode, Node, SquashfsFileReader};
use gio::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufReader, Read, Seek, SeekFrom, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

mod desktop;
mod image;
mod library;
mod source;
#[cfg(test)]
mod tests;
mod update;

use desktop::*;
pub(crate) use image::managed_launcher;
use image::*;
use source::*;

pub const INSTALL: &str = "appimages.install";
pub const CHECK: &str = "appimages.check";
pub const UPDATE: &str = "appimages.update";
pub const CANCEL: &str = "appimages.cancel";
pub const SOURCE: &str = "appimages.source";
pub const INTEGRATE: &str = "appimages.integrate";
pub const OPEN: &str = "appimages.open";
pub const UNINSTALL: &str = "appimages.uninstall";
pub const AUTO_CHECK: &str = "appimages.auto-check";
pub const AUTO_UPDATE: &str = "appimages.auto-update";
const DAY: u64 = 86_400;
const RETRY: u64 = 3_600;

pub fn is_setting(id: &str) -> bool {
    id.starts_with("appimages.")
}
fn invalid(message: &str) -> String {
    format!("InvalidArgument:{message}")
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct AppPrefs {
    source: Option<String>,
    updates_disabled: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Prefs {
    auto_check: bool,
    auto_update: bool,
    last_check: u64,
    apps: BTreeMap<String, AppPrefs>,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            auto_check: true,
            auto_update: false,
            last_check: 0,
            apps: BTreeMap::new(),
        }
    }
}

fn atomic_write(path: &Path, content: &[u8], mode: u32) -> Result<(), String> {
    let parent = path.parent().ok_or("Path has no parent")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    file.as_file()
        .set_permissions(fs::Permissions::from_mode(mode))
        .map_err(|e| e.to_string())?;
    file.write_all(content)
        .and_then(|_| file.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    file.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Clone, Default, Serialize)]
struct Job {
    status: String,
    bytes: u64,
    total: u64,
    speed: u64,
    #[serde(skip)]
    cancel: Arc<AtomicBool>,
}
#[derive(Clone, Default)]
struct Outcome {
    latest: Option<Remote>,
    checked: bool,
    error: Option<String>,
}
struct Paths {
    dir: PathBuf,
    applications: PathBuf,
    system_applications: PathBuf,
    icons: PathBuf,
    bin: PathBuf,
    config: PathBuf,
}
struct Inner {
    paths: Paths,
    prefs: Mutex<Prefs>,
    config_error: Mutex<Option<String>>,
    jobs: Mutex<BTreeMap<String, Job>>,
    outcomes: Mutex<BTreeMap<String, Outcome>>,
    installing: Mutex<Vec<String>>,
    error: Mutex<Option<String>>,
    last_attempt: Mutex<u64>,
    dirty: AtomicBool,
}
/// Cloned into worker threads and the service main loop.
#[derive(Clone)]
pub struct AppImages(Arc<Inner>);
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Check,
    Update,
}
struct Row {
    id: String,
    path: PathBuf,
    size: u64,
    desktop: Option<(PathBuf, Vec<(String, String)>)>,
    source: Option<(String, &'static str)>,
    updates: bool,
}

impl AppImages {
    pub fn real(config: PathBuf) -> Result<Self, String> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or("Absolute HOME required")?;
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local/share"));
        Ok(Self::new(Paths {
            dir: home.join("AppImages"),
            applications: data.join("applications"),
            system_applications: "/usr/share/applications".into(),
            icons: data.join("icons"),
            bin: home.join(".local/bin"),
            config,
        }))
    }
    fn new(paths: Paths) -> Self {
        let (prefs, config_error) = match fs::read_to_string(&paths.config) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Prefs::default(), None),
            Err(e) => (Prefs::default(), Some(e.to_string())),
            Ok(text) => match toml::from_str(&text) {
                Ok(prefs) => (prefs, None),
                Err(e) => (Prefs::default(), Some(format!("Invalid {e}"))),
            },
        };
        Self(Arc::new(Inner {
            paths,
            prefs: Mutex::new(prefs),
            config_error: Mutex::new(config_error),
            jobs: Mutex::default(),
            outcomes: Mutex::default(),
            installing: Mutex::default(),
            error: Mutex::default(),
            last_attempt: Mutex::new(0),
            dirty: AtomicBool::new(false),
        }))
    }
    fn touch(&self) {
        self.0.dirty.store(true, Ordering::Relaxed);
    }
    /// True once per change so the one-second service tick publishes live progress.
    pub fn take_dirty(&self) -> bool {
        self.0.dirty.swap(false, Ordering::Relaxed)
    }
    fn save(&self, change: impl FnOnce(&mut Prefs)) -> Result<(), String> {
        if let Some(error) = self.0.config_error.lock().unwrap().clone() {
            return Err(format!("AppImage preferences were not changed: {error}"));
        }
        let mut prefs = self.0.prefs.lock().unwrap();
        let mut next = prefs.clone();
        change(&mut next);
        let text = toml::to_string(&next).map_err(|e| e.to_string())?;
        atomic_write(&self.0.paths.config, text.as_bytes(), 0o600)?;
        *prefs = next;
        self.touch();
        Ok(())
    }
    pub fn manage(&self) -> Result<(), String> {
        if !self
            .0
            .paths
            .config
            .try_exists()
            .map_err(|e| e.to_string())?
        {
            self.save(|_| ())?;
        }
        Ok(())
    }

    fn entries(&self) -> Vec<(PathBuf, Vec<(String, String)>)> {
        let mut entries = fs::read_dir(&self.0.paths.applications)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "desktop"))
            .filter_map(|e| {
                let text = fs::read_to_string(e.path()).ok()?;
                Some((e.path(), desktop_fields(&text)))
            })
            .collect::<Vec<_>>();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        entries
    }
    fn rows(&self) -> Vec<Row> {
        let entries = self.entries();
        let prefs = self.0.prefs.lock().unwrap().clone();
        let mut rows = fs::read_dir(&self.0.paths.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let id = entry.file_name().to_string_lossy().into_owned();
                let path = entry.path();
                if !valid_id(&id) || !is_appimage(&path) {
                    return None;
                }
                let desktop = launcher(&entries, &path).cloned();
                let saved = prefs.apps.get(&id).cloned().unwrap_or_default();
                let source = saved
                    .source
                    .map(|s| (s, "custom"))
                    .or_else(|| embedded_update_info(&path).map(|s| (s, "embedded")))
                    .or_else(|| {
                        desktop
                            .as_ref()
                            .and_then(|(_, f)| field(f, "X-AppImage-UpdateURL"))
                            .map(|s| (s.to_string(), "desktop"))
                    });
                Some(Row {
                    size: entry.metadata().ok()?.len(),
                    id,
                    path,
                    desktop,
                    source,
                    updates: !saved.updates_disabled,
                })
            })
            .collect::<Vec<_>>();
        rows.sort_by_cached_key(|r| r.id.to_lowercase());
        rows
    }
    pub fn state(&self) -> Value {
        let prefs = self.0.prefs.lock().unwrap().clone();
        let jobs = self.0.jobs.lock().unwrap().clone();
        let outcomes = self.0.outcomes.lock().unwrap().clone();
        let apps = self
            .rows()
            .into_iter()
            .map(|row| {
                let fields = row.desktop.as_ref().map(|(_, f)| f.as_slice()).unwrap_or(&[]);
                let outcome = outcomes.get(&row.id).cloned().unwrap_or_default();
                json!({
                    "id": row.id,
                    "name": field(fields, "Name").map(str::to_string).unwrap_or_else(|| {
                        row.path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
                    }),
                    "icon": field(fields, "Icon"),
                    "version": field(fields, "X-AppImage-Version"),
                    "path": row.path,
                    "size": row.size,
                    "integrated": row.desktop.is_some(),
                    "source": row.source.as_ref().map(|s| &s.0),
                    "source_origin": row.source.as_ref().map(|s| s.1),
                    "updates": row.updates,
                    "job": jobs.get(&row.id),
                    "checked": outcome.checked,
                    "available": outcome.latest.as_ref().map(|r| json!({"version": r.version, "size": r.size})),
                    "error": outcome.error,
                })
            })
            .collect::<Vec<_>>();
        json!({
            "api_version": 1,
            "directory": self.0.paths.dir,
            "auto_check": prefs.auto_check,
            "auto_update": prefs.auto_update,
            "last_check": prefs.last_check,
            "installing": *self.0.installing.lock().unwrap(),
            "error": self.0.error.lock().unwrap().clone().or(self.0.config_error.lock().unwrap().clone()),
            "apps": apps,
        })
    }
    pub fn read_setting(&self, id: &str) -> Value {
        let state = self.state();
        let value = match id {
            AUTO_CHECK => state["auto_check"].clone(),
            AUTO_UPDATE => state["auto_update"].clone(),
            _ => Value::Null,
        };
        json!({"id": id, "availability": "available", "value": value, "state": state})
    }
    pub fn set(&self, id: &str, value: &str) -> Result<Value, String> {
        let state = self.set_inner(id, value)?;
        self.manage()?;
        Ok(state)
    }

    fn set_inner(&self, id: &str, value: &str) -> Result<Value, String> {
        match id {
            INSTALL => self.install(value),
            CHECK => self.start(value, Mode::Check, false),
            UPDATE => self.start(value, Mode::Update, false),
            CANCEL => self.cancel(value),
            SOURCE => self.set_source(value),
            INTEGRATE => self.integrate_now(value),
            OPEN => self.open(value),
            UNINSTALL => self.uninstall(value),
            AUTO_CHECK | AUTO_UPDATE => {
                let enabled: bool =
                    serde_json::from_str(value).map_err(|_| invalid("Use true or false"))?;
                self.save(|p| {
                    if id == AUTO_CHECK {
                        p.auto_check = enabled;
                    } else {
                        p.auto_update = enabled;
                    }
                })?;
                Ok(json!({"id": id, "value": enabled}))
            }
            _ => Err(invalid("Unknown AppImage setting")),
        }
    }
    fn row(&self, id: &str) -> Result<Row, String> {
        if !valid_id(id) {
            return Err(invalid("Invalid AppImage ID"));
        }
        self.rows()
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| invalid("Unknown AppImage"))
    }
    fn idle(&self, id: &str) -> Result<(), String> {
        if self.0.jobs.lock().unwrap().contains_key(id) {
            return Err(format!("Conflict:{id} is busy"));
        }
        Ok(())
    }
    /// Called periodically by the service; attempts are spaced so failures do not hammer servers.
    pub fn auto_tick(&self) {
        match self.0.paths.config.try_exists() {
            Ok(true) => (),
            Ok(false) => return,
            Err(error) => {
                *self.0.config_error.lock().unwrap() = Some(error.to_string());
                self.touch();
                return;
            }
        }
        let prefs = self.0.prefs.lock().unwrap().clone();
        let mut attempt = self.0.last_attempt.lock().unwrap();
        if due(&prefs, *attempt, now()) {
            *attempt = now();
            drop(attempt);
            let mode = if prefs.auto_update {
                Mode::Update
            } else {
                Mode::Check
            };
            let _ = self.start("all", mode, true);
        }
    }
    /// Lets workers notice cancellation so a service exit leaves no partial file behind.
    pub fn shutdown(&self) {
        for job in self.0.jobs.lock().unwrap().values_mut() {
            job.cancel.store(true, Ordering::Relaxed);
        }
        for _ in 0..20 {
            if self.0.jobs.lock().unwrap().is_empty() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
fn due(prefs: &Prefs, attempt: u64, now: u64) -> bool {
    prefs.auto_check
        && now.saturating_sub(prefs.last_check) >= DAY
        && now.saturating_sub(attempt) >= RETRY
}
