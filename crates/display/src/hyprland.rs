use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    os::fd::AsFd,
    os::unix::net::UnixStream,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct HardwareDetails {
    pub hdr: bool,
    pub bt2020: bool,
    pub chroma: bool,
    #[serde(rename = "vrrCapable")]
    pub vrr_capable: bool,
}

/// One entry of `hyprctl monitors all -j`.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Monitor {
    pub id: i64,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub make: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub serial: String,
    pub width: i64,
    pub height: i64,
    #[serde(default)]
    pub physical_width: i64,
    #[serde(default)]
    pub physical_height: i64,
    pub refresh_rate: f64,
    pub x: i64,
    pub y: i64,
    pub scale: f64,
    pub transform: i64,
    pub dpms_status: bool,
    pub vrr: bool,
    pub disabled: bool,
    pub current_format: String,
    pub mirror_of: String,
    pub available_modes: Vec<String>,
    pub color_management_preset: String,
    pub sdr_brightness: f64,
    pub sdr_saturation: f64,
    pub sdr_min_luminance: f64,
    pub sdr_max_luminance: f64,
    #[serde(default)]
    pub hardware_details: HardwareDetails,
}

/// The compositor operations used by the display feature.
pub trait Compositor: Send {
    fn monitors(&self) -> Result<Vec<Monitor>, String>;
    fn eval(&self, code: &str) -> Result<(), String>;
    fn uses_lua_config(&self) -> Result<bool, String>;
    fn global_vrr(&self) -> Result<i64, String>;
}

/// Runs a command without a shell and enforces a deadline.
pub(crate) fn run(program: &str, args: &[&str], timeout: Duration) -> Result<String, String> {
    let bytes = run_bytes(program, args, &[], timeout)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn set_nonblocking(fd: &impl AsFd) -> Result<(), String> {
    let flags = fcntl_getfl(fd).map_err(|e| e.to_string())?;
    fcntl_setfl(fd, flags | OFlags::NONBLOCK).map_err(|e| e.to_string())
}

fn drain_pipe(pipe: &mut impl Read, buffer: &mut Vec<u8>, eof: &mut bool) -> Result<(), String> {
    let mut chunk = [0u8; 8192];
    loop {
        match pipe.read(&mut chunk) {
            Ok(0) => {
                *eof = true;
                return Ok(());
            }
            Ok(len) => buffer.extend_from_slice(&chunk[..len]),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// Like [`run`], with extra environment and raw output for binary-producing tools.
pub fn run_bytes(
    program: &str,
    args: &[&str],
    environment: &[(&str, &str)],
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let mut child = Command::new(program)
        .args(args)
        .envs(environment.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    let mut stdout = child.stdout.take().ok_or("Missing stdout")?;
    let mut stderr = child.stderr.take().ok_or("Missing stderr")?;
    set_nonblocking(&stdout)?;
    set_nonblocking(&stderr)?;
    let deadline = Instant::now() + timeout;
    let mut output = Vec::new();
    let mut error_bytes = Vec::new();
    let mut stdout_eof = false;
    let mut stderr_eof = false;

    while !stdout_eof || !stderr_eof {
        if !stdout_eof {
            drain_pipe(&mut stdout, &mut output, &mut stdout_eof)?;
        }
        if !stderr_eof {
            drain_pipe(&mut stderr, &mut error_bytes, &mut stderr_eof)?;
        }
        if stdout_eof && stderr_eof {
            break;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{program} timed out"));
        }
        let mut fds = Vec::with_capacity(2);
        if !stdout_eof {
            fds.push(PollFd::new(&stdout, PollFlags::IN));
        }
        if !stderr_eof {
            fds.push(PollFd::new(&stderr, PollFlags::IN));
        }
        let wait = Timespec {
            tv_sec: remaining.as_secs() as _,
            tv_nsec: remaining.subsec_nanos().into(),
        };
        match poll(&mut fds, Some(&wait)) {
            Ok(0) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{program} timed out"));
            }
            Ok(_) => {}
            Err(rustix::io::Errno::INTR) => continue,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.to_string());
            }
        }
    }

    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{program} timed out"));
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    let error = String::from_utf8_lossy(&error_bytes);
    if !status.success() && output.iter().all(u8::is_ascii_whitespace) {
        return Err(format!("{program}: {}", error.trim()));
    }
    Ok(output)
}

#[derive(Deserialize)]
struct Instance {
    instance: String,
}

/// Picks the live instance. The inherited signature goes stale when a resident
/// service outlives a compositor restart, so it is checked against the live list.
pub(crate) fn select_instance(inherited: Option<&str>, live: &[String]) -> Result<String, String> {
    if let Some(signature) = inherited.filter(|s| live.iter().any(|i| i == s)) {
        return Ok(signature.to_owned());
    }
    match live {
        [] => Err("Hyprland is not running".into()),
        [only] => Ok(only.clone()),
        _ => Err("Several Hyprland instances are running; cannot choose one".into()),
    }
}

fn instance_socket(signature: &str) -> Option<PathBuf> {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    if !runtime.is_absolute() {
        return None;
    }
    Some(runtime.join("hypr").join(signature).join(".socket.sock"))
}

fn instance_cache() -> &'static Mutex<Option<String>> {
    static CACHE: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

pub struct Hyprctl;

impl Hyprctl {
    pub fn instance() -> Result<String, String> {
        {
            let guard = instance_cache().lock().unwrap_or_else(|e| e.into_inner());
            if let Some(cached) = guard.as_ref()
                && instance_socket(cached).is_some_and(|p| p.exists())
            {
                return Ok(cached.clone());
            }
        }
        let live: Vec<Instance> =
            serde_json::from_str(&run("hyprctl", &["-j", "instances"], TIMEOUT)?)
                .map_err(|e| format!("hyprctl instances: {e}"))?;
        let live = live.into_iter().map(|i| i.instance).collect::<Vec<_>>();
        let inherited = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok();
        let selected = select_instance(inherited.as_deref(), &live)?;
        *instance_cache().lock().unwrap_or_else(|e| e.into_inner()) = Some(selected.clone());
        Ok(selected)
    }

    fn invalidate_instance() {
        *instance_cache().lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Sends a command directly over Hyprland's `.socket.sock`, falling back to `hyprctl` if needed.
    pub fn request_socket(command: &str, hyprctl_args: &[&str]) -> Result<String, String> {
        if let Ok(instance) = Self::instance()
            && let Some(path) = instance_socket(&instance)
            && let Ok(mut stream) = UnixStream::connect(&path)
        {
            let _ = stream.set_read_timeout(Some(TIMEOUT));
            let _ = stream.set_write_timeout(Some(TIMEOUT));
            if stream.write_all(command.as_bytes()).is_ok() {
                let mut reply = String::new();
                if stream.read_to_string(&mut reply).is_ok() {
                    return Ok(reply);
                }
            }
            Self::invalidate_instance();
        }
        Self.call(hyprctl_args)
    }

    fn call(&self, args: &[&str]) -> Result<String, String> {
        let instance = Self::instance()?;
        let mut all = vec!["-i", &instance];
        all.extend_from_slice(args);
        match run("hyprctl", &all, TIMEOUT) {
            Ok(out) => Ok(out),
            Err(err) => {
                Self::invalidate_instance();
                let fresh = Self::instance()?;
                if fresh != instance {
                    let mut retry = vec!["-i", &fresh];
                    retry.extend_from_slice(args);
                    run("hyprctl", &retry, TIMEOUT)
                } else {
                    Err(err)
                }
            }
        }
    }
}

impl Compositor for Hyprctl {
    fn monitors(&self) -> Result<Vec<Monitor>, String> {
        let reply = Self::request_socket("j/monitors all", &["-j", "monitors", "all"])?;
        serde_json::from_str(&reply).map_err(|e| format!("hyprctl monitors: {e}"))
    }
    fn eval(&self, code: &str) -> Result<(), String> {
        let reply = self.call(&["eval", code])?;
        match reply.trim() {
            "ok" => Ok(()),
            other => Err(format!("Hyprland rejected the change: {other}")),
        }
    }
    fn uses_lua_config(&self) -> Result<bool, String> {
        Ok(parse_provider(&self.call(&["status"])?) == Some("lua"))
    }
    fn global_vrr(&self) -> Result<i64, String> {
        let reply: serde_json::Value = serde_json::from_str(&Self::request_socket(
            "j/getoption misc:vrr",
            &["-j", "getoption", "misc:vrr"],
        )?)
        .map_err(|e| format!("hyprctl getoption: {e}"))?;
        reply["int"].as_i64().ok_or("Invalid misc:vrr value".into())
    }
}

fn parse_provider(status: &str) -> Option<&str> {
    status
        .lines()
        .find_map(|line| line.trim().strip_prefix("configProvider:"))
        .map(str::trim)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_signature_falls_back_only_when_unambiguous() {
        let one = vec!["new".to_owned()];
        let two = vec!["a".to_owned(), "b".to_owned()];
        assert_eq!(select_instance(Some("stale"), &one).unwrap(), "new");
        assert_eq!(select_instance(Some("b"), &two).unwrap(), "b");
        assert!(select_instance(Some("stale"), &two).is_err());
        assert!(select_instance(None, &[]).is_err());
    }

    #[test]
    fn provider_is_read_from_status() {
        assert_eq!(
            parse_provider("\nconfigProvider: lua\nbackend: drm\n"),
            Some("lua")
        );
        assert_eq!(parse_provider("backend: drm"), None);
    }
}
