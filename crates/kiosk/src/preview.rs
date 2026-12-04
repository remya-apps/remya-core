use crate::launcher::{CAGE, Launcher};
use remya_display::run_bytes;
use serde_json::{Value, json};
use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    io::Read,
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt},
        net::UnixStream,
    },
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

const SYSTEMD_RUN: &str = "/usr/bin/systemd-run";
const SYSTEMCTL: &str = "/usr/bin/systemctl";
const DBUS_RUN_SESSION: &str = "/usr/bin/dbus-run-session";
const START_DEADLINE: Duration = Duration::from_secs(4);
const STOP_DEADLINE: Duration = Duration::from_secs(4);

#[derive(Clone)]
pub struct Environment {
    runtime: PathBuf,
    wayland: PathBuf,
}

fn socket(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|metadata| metadata.file_type().is_socket())
}

pub fn environment() -> Result<Environment, String> {
    if !Path::new(CAGE).is_file() {
        return Err("Install Cage to preview a kiosk session".into());
    }
    if [SYSTEMD_RUN, SYSTEMCTL, DBUS_RUN_SESSION]
        .iter()
        .any(|path| !Path::new(path).is_file())
    {
        return Err("Kiosk preview requires the systemd user manager and D-Bus".into());
    }
    let runtime = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_dir())
        .ok_or("Kiosk preview needs a live per-user runtime directory")?;
    let wayland = env::var_os("WAYLAND_DISPLAY")
        .map(|name| runtime.join(name))
        .filter(|path| socket(path))
        .ok_or("Kiosk preview needs an active Wayland desktop")?;
    Ok(Environment { runtime, wayland })
}

#[derive(Default)]
pub struct Preview {
    active: Option<Running>,
    error: Option<String>,
}

impl Preview {
    pub fn start(&mut self, app: Launcher) -> Result<(), String> {
        self.refresh();
        if self.active.is_some() {
            return Err("Conflict:A kiosk preview is already running".into());
        }
        self.error = None;
        let result = (|| {
            let env = environment().map_err(|error| format!("Unavailable:{error}"))?;
            let mut running = Running::spawn(env, app, Path::new(CAGE))?;
            if let Err(error) = running.ready() {
                if let Err(stop_error) = running.stop() {
                    self.active = Some(running);
                    return Err(format!("{error}; could not clean up: {stop_error}"));
                }
                return Err(error);
            }
            self.active = Some(running);
            Ok(())
        })();
        if let Err(error) = &result {
            self.error = Some(error.clone());
        }
        result
    }

    pub fn stop(&mut self) -> Result<(), String> {
        if let Some(running) = &mut self.active
            && let Err(error) = running.stop()
        {
            self.error = Some(error.clone());
            return Err(error);
        }
        self.active = None;
        self.error = None;
        Ok(())
    }

    pub fn refresh(&mut self) {
        let Some(running) = &mut self.active else {
            return;
        };
        let result = match running.child.try_wait() {
            Ok(None) => return,
            Ok(Some(status)) if status.success() => None,
            Ok(Some(status)) => Some(running.failure(&status)),
            Err(error) => Some(format!("Could not read kiosk preview status: {error}")),
        };
        match running.stop() {
            Ok(()) => {
                self.error = result;
                self.active = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    pub fn state(&self) -> Value {
        let state = if self.active.is_some() {
            "running"
        } else if self.error.is_some() {
            "failed"
        } else {
            "idle"
        };
        json!({"state": state,"error": self.error})
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

struct Running {
    temp: TempDir,
    unit: String,
    child: Child,
    stderr: Arc<Mutex<Vec<u8>>>,
}

impl Running {
    fn spawn(env: Environment, app: Launcher, cage: &Path) -> Result<Self, String> {
        let temp = tempfile::Builder::new()
            .prefix("remya-kiosk-")
            .tempdir_in(env.runtime)
            .map_err(|err| format!("Could not create the kiosk preview socket directory: {err}"))?;
        let home = temp.path().join("home");
        fs::create_dir(&home).map_err(|error| format!("Could not create preview home: {error}"))?;
        let runtime = temp.path().join("runtime");
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&runtime)
            .map_err(|error| format!("Could not create preview runtime directory: {error}"))?;
        let unit = format!(
            "{}.scope",
            temp.path().file_name().unwrap().to_string_lossy()
        );
        let mut command = Command::new(SYSTEMD_RUN);
        command
            .args([
                "--user",
                "--scope",
                "--quiet",
                "--collect",
                "--expand-environment=no",
                "--property=TimeoutStopSec=2s",
                "--property=PartOf=top.remya.core.service",
                "--unit",
                &unit,
                "--",
                "/usr/bin/env",
                "-i",
                "PATH=/usr/bin",
            ])
            .arg(variable("HOME", &home))
            .arg(variable("XDG_CONFIG_HOME", home.join(".config")))
            .arg(variable("XDG_DATA_HOME", home.join(".local/share")))
            .arg(variable("XDG_STATE_HOME", home.join(".local/state")))
            .arg(variable("XDG_CACHE_HOME", home.join(".cache")))
            .arg(variable("XDG_RUNTIME_DIR", &runtime))
            .arg(variable("WAYLAND_DISPLAY", &env.wayland))
            .arg("WLR_BACKENDS=wayland")
            .arg("WLR_WL_OUTPUTS=1");
        for key in ["LANG", "LANGUAGE", "LC_ALL", "LC_CTYPE", "LC_MESSAGES"] {
            if let Some(value) = env::var_os(key) {
                command.arg(variable(key, &value));
            }
        }
        command
            .arg(DBUS_RUN_SESSION)
            .arg("--")
            .arg(cage)
            .arg("--")
            .args(app.arguments())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        command.current_dir(app.directory().unwrap_or(&home));

        let mut child = command
            .spawn()
            .map_err(|err| format!("Could not start kiosk preview: {err}"))?;
        let mut pipe = child.stderr.take().expect("stderr is piped");
        let stderr = Arc::new(Mutex::new(Vec::new()));
        let captured = stderr.clone();
        thread::spawn(move || {
            let mut buffer = [0; 512];
            while let Ok(count) = pipe.read(&mut buffer) {
                if count == 0 {
                    break;
                }
                let Ok(mut output) = captured.lock() else {
                    break;
                };
                let remaining = 2048usize.saturating_sub(output.len());
                output.extend_from_slice(&buffer[..count.min(remaining)]);
            }
        });
        Ok(Self {
            temp,
            unit,
            child,
            stderr,
        })
    }

    fn ready(&mut self) -> Result<(), String> {
        let deadline = Instant::now() + START_DEADLINE;
        let mut ready = false;
        while Instant::now() < deadline {
            if let Some(status) = self.child.try_wait().map_err(|err| err.to_string())? {
                return Err(self.failure(&status));
            }
            if ready {
                return Ok(());
            }
            ready = self
                .temp
                .path()
                .join("runtime")
                .read_dir()
                .is_ok_and(|entries| {
                    entries.flatten().any(|entry| {
                        entry
                            .file_name()
                            .as_encoded_bytes()
                            .starts_with(b"wayland-")
                            && socket(&entry.path())
                            && UnixStream::connect(entry.path()).is_ok()
                    })
                });
            thread::sleep(Duration::from_millis(80));
        }
        Err("Cage did not open a nested Wayland socket".into())
    }

    fn failure(&self, status: &ExitStatus) -> String {
        let details = self.stderr.lock().ok().map_or_else(String::new, |output| {
            String::from_utf8_lossy(&output).trim().to_owned()
        });
        if details.is_empty() {
            format!("Kiosk preview exited ({status})")
        } else {
            format!("Kiosk preview exited ({status}): {details}")
        }
    }

    fn stop(&mut self) -> Result<(), String> {
        let exited = self
            .child
            .try_wait()
            .map_err(|err| err.to_string())?
            .is_some();
        let stop = run_bytes(
            SYSTEMCTL,
            &["--user", "stop", &self.unit],
            &[],
            STOP_DEADLINE,
        );
        if let Err(error) = stop {
            if !exited {
                return Err(format!("Could not stop kiosk preview: {error}"));
            }
            // The scope is collected as soon as its final process exits.
            if scope_active(&self.unit)? {
                return Err(format!("Could not stop kiosk preview: {error}"));
            }
        }
        let deadline = Instant::now() + STOP_DEADLINE;
        while self
            .child
            .try_wait()
            .map_err(|err| err.to_string())?
            .is_none()
        {
            if Instant::now() >= deadline {
                return Err("Kiosk preview did not exit after its process scope stopped".into());
            }
            thread::sleep(Duration::from_millis(25));
        }
        Ok(())
    }
}

fn variable(key: &str, value: impl AsRef<OsStr>) -> OsString {
    let mut entry = OsString::from(format!("{key}="));
    entry.push(value);
    entry
}

fn scope_active(unit: &str) -> Result<bool, String> {
    let output = run_bytes(
        SYSTEMCTL,
        &["--user", "show", "--property=ActiveState", "--value", unit],
        &[],
        STOP_DEADLINE,
    )?;
    Ok(!matches!(output.trim_ascii(), b"inactive" | b"failed"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires Cage, a Wayland compositor and the systemd user manager"]
    fn nested_cage_lifecycle_and_profile_isolation() {
        let cage =
            env::var_os("REMYA_KIOSK_TEST_CAGE").map_or_else(|| PathBuf::from(CAGE), PathBuf::from);
        let runtime = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").unwrap());
        let wayland = runtime.join(env::var_os("WAYLAND_DISPLAY").unwrap());
        assert!(socket(&wayland));
        let id = env::var("REMYA_KIOSK_TEST_APP").expect("a system desktop ID for a native app");
        let app = Launcher::from_id(&id).unwrap();
        let binary = Path::new(app.arguments().next().unwrap())
            .file_name()
            .unwrap()
            .as_encoded_bytes()
            .to_vec();
        let environment = Environment { runtime, wayland };
        let mut preview = Preview::default();
        let running = Running::spawn(environment.clone(), app, &cage).unwrap();
        let scope = running.unit.clone();
        let temporary = running.temp.path().to_owned();
        preview.active = Some(running);
        preview.active.as_mut().unwrap().ready().unwrap();
        assert!(scope_active(&scope).unwrap());
        assert_eq!(preview.state()["state"], "running");
        let group = run_bytes(
            SYSTEMCTL,
            &[
                "--user",
                "show",
                "--property=ControlGroup",
                "--value",
                &scope,
            ],
            &[],
            STOP_DEADLINE,
        )
        .unwrap();
        let group = std::str::from_utf8(group.trim_ascii()).unwrap();
        assert!(group.starts_with('/'));
        let members = Path::new("/sys/fs/cgroup")
            .join(group.trim_start_matches('/'))
            .join("cgroup.procs");
        let deadline = Instant::now() + START_DEADLINE;
        loop {
            let pids = fs::read_to_string(&members).unwrap();
            let process = pids.lines().find(|pid| {
                fs::read(format!("/proc/{pid}/comm")).is_ok_and(|name| name.trim_ascii() == binary)
            });
            if let Some(pid) = process {
                let environment = fs::read(format!("/proc/{pid}/environ")).unwrap();
                let expected = variable("HOME", temporary.join("home"));
                assert!(
                    environment
                        .split(|b| *b == 0)
                        .any(|value| value == expected.as_encoded_bytes())
                );
                break;
            }
            assert!(
                Instant::now() < deadline,
                "kiosk application did not start in the scope"
            );
            thread::sleep(Duration::from_millis(50));
        }
        preview.stop().unwrap();
        assert!(!scope_active(&scope).unwrap());
        assert!(!temporary.exists());
        assert_eq!(preview.state()["state"], "idle");

        let mut started = Running::spawn(
            environment.clone(),
            Launcher::probe(&["/usr/bin/sleep", "1"]),
            &cage,
        )
        .unwrap();
        started.ready().unwrap();
        let scope = started.unit.clone();
        preview.active = Some(started);
        let deadline = Instant::now() + START_DEADLINE;
        loop {
            preview.refresh();
            if preview.active.is_none() {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "Cage stayed up after its application exited"
            );
            thread::sleep(Duration::from_millis(50));
        }
        assert!(!scope_active(&scope).unwrap());
        assert_eq!(preview.state()["state"], "idle");

        let mut failed =
            Running::spawn(environment, Launcher::probe(&["/usr/bin/false"]), &cage).unwrap();
        assert!(failed.ready().is_err());
        failed.stop().unwrap();
        assert!(!scope_active(&failed.unit).unwrap());
    }
}
