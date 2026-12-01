use remya_date_time as clock;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::fs::{self, Metadata};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

#[derive(Serialize, Deserialize)]
#[serde(tag = "operation", deny_unknown_fields)]
pub enum Request {
    PackageCache {
        keep: u8,
        uninstalled: bool,
    },
    RemovePackages {
        packages: Vec<remya_storage::packages::Package>,
    },
    Uninstall {
        removal: remya_applications::Removal,
    },
    Hostname {
        expected_static: String,
        hostname: String,
    },
    Timezone {
        timezone: String,
    },
    Manual {
        local_time: String,
        timezone: String,
    },
    Automatic {
        enabled: bool,
    },
    Servers {
        servers: Vec<String>,
    },
    /// `LANG` and the regional format categories, checked again by `write_locale`.
    Language {
        values: Vec<String>,
    },
    Sync {},
    Restart {},
}

const MAX_FRAME: usize = 64 * 1024;
const READY: &str = "ready-v2\n";
const HELPERS: [&str; 2] = [
    "/usr/lib/remya-core/remyad",
    "/usr/local/libexec/remya-core-privileged",
];
pub const STOPPED: &str =
    "Privileged service stopped; close and reopen the Settings window to authorize again";

fn root_controlled(metadata: &Metadata) -> bool {
    metadata.uid() == 0 && metadata.mode() & 0o022 == 0
}

fn trusted_executable(path: &Path) -> bool {
    path.is_absolute()
        && path.ancestors().skip(1).all(|parent| {
            fs::symlink_metadata(parent).is_ok_and(|data| data.is_dir() && root_controlled(&data))
        })
        && fs::symlink_metadata(path)
            .is_ok_and(|data| data.is_file() && data.mode() & 0o100 != 0 && root_controlled(&data))
}

fn installed_helper() -> Result<&'static str, String> {
    HELPERS
        .into_iter()
        .find(|path| trusted_executable(Path::new(path)))
        .ok_or_else(|| {
            "Unavailable:Core privileged helper is missing or has unsafe permissions. Install the Core package or run sudo python tool/install.py --privileged-helper for a source install.".into()
        })
}

struct Frame(Vec<u8>);

impl Write for Frame {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() >= MAX_FRAME - self.0.len() {
            return Err(io::Error::other("Privilege frame exceeds the size limit"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn encode_frame(message: &impl Serialize) -> serde_json::Result<Vec<u8>> {
    let mut frame = Frame(Vec::with_capacity(256));
    serde_json::to_writer(&mut frame, message)?;
    frame.0.push(b'\n');
    Ok(frame.0)
}

fn read_frame(reader: &mut impl BufRead) -> Result<Option<String>, String> {
    let mut bytes = Vec::new();
    let count = reader
        .take((MAX_FRAME + 1) as u64)
        .read_until(b'\n', &mut bytes)
        .map_err(|e| e.to_string())?;
    if count == 0 {
        return Ok(None);
    }
    if count > MAX_FRAME || bytes.last() != Some(&b'\n') {
        return Err("Invalid or oversized privilege frame".into());
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|e| e.to_string())
}

fn write_reply(
    output: &mut impl Write,
    result: &Result<serde_json::Value, String>,
) -> Result<(), String> {
    let frame = encode_frame(result)
        .or_else(|_| {
            encode_frame(&Err::<(), _>(
                "OperationFailed:Privileged service reply exceeded the size limit; refresh the setting before retrying",
            ))
        })
        .map_err(|e| e.to_string())?;
    output
        .write_all(&frame)
        .and_then(|_| output.flush())
        .map_err(|e| e.to_string())
}

pub fn serve() -> Result<(), String> {
    let status = std::fs::read_to_string("/proc/self/status").map_err(|e| e.to_string())?;
    if status
        .lines()
        .find(|l| l.starts_with("Uid:"))
        .and_then(|l| l.split_whitespace().nth(2))
        != Some("0")
    {
        return Err("Privileged service requires root".into());
    }
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    output
        .write_all(READY.as_bytes())
        .and_then(|_| output.flush())
        .map_err(|e| e.to_string())?;
    while let Some(line) = read_frame(&mut input)? {
        let request = serde_json::from_str::<Request>(&line).map_err(|e| e.to_string())?;
        let result = (|| {
            let state = match request {
                Request::PackageCache { keep, uninstalled } => {
                    return remya_storage::packages::clean_cache(
                        &remya_storage::packages::RealProcess,
                        keep,
                        uninstalled,
                    )
                    .map(|_| serde_json::Value::Null);
                }
                Request::RemovePackages { packages } => {
                    return remya_storage::packages::remove_packages(
                        &remya_storage::packages::RealProcess,
                        &packages,
                    )
                    .map(|_| serde_json::Value::Null);
                }
                Request::Uninstall { removal } => {
                    return remya_applications::uninstall(&removal, true)
                        .map(|_| serde_json::Value::Null);
                }
                Request::Hostname {
                    expected_static,
                    hostname,
                } => {
                    return remya_system_information::hostname::apply(&expected_static, &hostname)
                        .and_then(|state| serde_json::to_value(state).map_err(|e| e.to_string()));
                }
                Request::Timezone { timezone } => clock::set_timezone(timezone),
                Request::Manual {
                    local_time,
                    timezone,
                } => clock::set_manual_time(local_time, timezone),
                Request::Automatic { enabled } => clock::set_automatic_time(enabled),
                Request::Servers { servers } => clock::set_time_servers(servers),
                Request::Language { values } => {
                    return remya_date_time::language::write_locale(&values)
                        .map(|_| serde_json::Value::Null);
                }
                Request::Sync {} => clock::sync_now(),
                Request::Restart {} => {
                    return clock::restart_system().map(|_| serde_json::Value::Null);
                }
            }?;
            serde_json::to_value(state).map_err(|e| e.to_string())
        })();
        write_reply(&mut output, &result)?;
    }
    Ok(())
}

pub struct Session {
    child: Child,
    pipes: Option<(ChildStdin, BufReader<ChildStdout>)>,
}
impl Drop for Session {
    fn drop(&mut self) {
        drop(self.pipes.take());
        let _ = self.child.wait();
    }
}
impl Session {
    pub fn start() -> Result<Self, String> {
        let helper = installed_helper()?;
        let status = Command::new("/usr/bin/systemctl")
            .args(["--user", "start", "plasma-polkit-agent.service"])
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("Cannot start authentication agent; install polkit-kde-agent".into());
        }
        let child = Command::new("/usr/bin/pkexec")
            .arg("--disable-internal-agent")
            .arg(helper)
            .arg("--privileged")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut session = Self::with_child(child);
        let (_, output) = session.pipes.as_mut().unwrap();
        match read_frame(output)?.as_deref() {
            Some(READY) => Ok(session),
            Some(_) => Err("Unavailable:Core privileged helper is incompatible. Update the Core package or rerun sudo python tool/install.py --privileged-helper for a source install.".into()),
            None => Err("Authorization canceled or privileged service unavailable. Reopen Settings to retry.".into()),
        }
    }

    fn with_child(mut child: Child) -> Self {
        Self {
            pipes: Some((
                child.stdin.take().unwrap(),
                BufReader::new(child.stdout.take().unwrap()),
            )),
            child,
        }
    }

    pub fn is_alive(&mut self) -> bool {
        self.pipes.is_some() && self.child.try_wait().is_ok_and(|status| status.is_none())
    }

    pub fn call<T: DeserializeOwned>(&mut self, request: &Request) -> Result<T, String> {
        let (input, output) = self.pipes.as_mut().ok_or(STOPPED)?;
        let frame =
            encode_frame(request).map_err(|_| "InvalidArgument:Privilege request is too large")?;
        let response = (|| {
            input
                .write_all(&frame)
                .and_then(|_| input.flush())
                .map_err(|e| e.to_string())?;
            let line = read_frame(output)?.ok_or("No reply received")?;
            serde_json::from_str::<Result<T, String>>(&line).map_err(|e| e.to_string())
        })();
        match response {
            Ok(result) => result,
            Err(error) => {
                drop(self.pipes.take());
                Err(format!("{STOPPED} ({error})"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scripted_session(script: &str) -> Session {
        Session::with_child(
            Command::new("sh")
                .args(["-c", script])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        )
    }

    #[test]
    fn detects_dead_helper_and_releases_child_on_eof() {
        let mut session = scripted_session("exec cat");
        assert!(session.is_alive());
        session.child.kill().unwrap();
        session.child.wait().unwrap();
        assert!(!session.is_alive());
    }

    #[test]
    fn local_validation_and_api_error_keep_the_session_available() {
        let mut session = scripted_session(
            r#"
            read -r request || exit 1
            printf '%s\n' '{"Err":"InvalidArgument:Choose a valid timezone"}'
            read -r request || exit 1
            printf '%s\n' '{"Ok":null}'
            ! read -r request
            "#,
        );
        let too_large = Request::Timezone {
            timezone: "x".repeat(MAX_FRAME),
        };
        assert_eq!(
            session.call::<()>(&too_large).unwrap_err(),
            "InvalidArgument:Privilege request is too large"
        );
        let request = Request::Restart {};
        assert_eq!(
            session.call::<()>(&request).unwrap_err(),
            "InvalidArgument:Choose a valid timezone"
        );
        assert!(session.is_alive());
        session.call::<()>(&request).unwrap();
    }

    #[test]
    fn failed_transport_or_typed_decode_closes_all_shared_handles() {
        use std::sync::{Arc, Mutex};

        for reply in [":", "printf 'truncated'", "printf '%s\\n' '{\"Ok\":false}'"] {
            let session = Arc::new(Mutex::new(scripted_session(&format!(
                "read -r request || exit 1\n{reply}\nexec 1>&-\n! read -r request"
            ))));
            let other = session.clone();
            let request = Request::Restart {};
            assert!(
                session
                    .lock()
                    .unwrap()
                    .call::<()>(&request)
                    .unwrap_err()
                    .starts_with(STOPPED)
            );
            let mut other = other.lock().unwrap();
            assert!(!other.is_alive());
            assert_eq!(other.call::<()>(&request).unwrap_err(), STOPPED);
            assert!(other.child.wait().unwrap().success());
        }
    }

    #[test]
    fn oversized_reply_is_replaced_with_one_bounded_frame() {
        let boundary = "x".repeat(MAX_FRAME - 3);
        assert_eq!(encode_frame(&boundary).unwrap().len(), MAX_FRAME);
        assert!(encode_frame(&(boundary + "x")).is_err());

        let mut output = Vec::new();
        write_reply(&mut output, &Err("\\".repeat(MAX_FRAME))).unwrap();
        write_reply(&mut output, &Ok(serde_json::Value::Null)).unwrap();
        let mut stream = output.as_slice();
        let error = read_frame(&mut stream).unwrap().unwrap();
        assert!(
            serde_json::from_str::<Result<(), String>>(&error)
                .unwrap()
                .unwrap_err()
                .contains("exceeded the size limit")
        );
        assert_eq!(
            read_frame(&mut stream).unwrap().as_deref(),
            Some("{\"Ok\":null}\n")
        );
        assert!(read_frame(&mut stream).unwrap().is_none());
    }

    #[test]
    fn does_not_accept_a_user_install_or_symlinked_helper() {
        let directory = tempfile::tempdir_in("/tmp").unwrap();
        let binary = directory.path().join("remyad");
        let link = directory.path().join("link");
        fs::write(&binary, b"test").unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink(&binary, &link).unwrap();
        assert!(!trusted_executable(&binary));
        assert!(!trusted_executable(&link));
        assert!(!trusted_executable(Path::new("remyad")));
    }

    #[test]
    fn framing_and_whitelist() {
        let request = Request::RemovePackages {
            packages: (0..500)
                .map(|i| remya_storage::packages::Package {
                    name: format!("package-{i:03}"),
                    version: "1.0.0-1".into(),
                })
                .collect(),
        };
        let frame = encode_frame(&request).unwrap();
        assert!(frame.len() <= MAX_FRAME);
        assert!(read_frame(&mut frame.as_slice()).unwrap().is_some());

        assert!(
            serde_json::from_str::<Request>(
                r#"{"operation":"PackageCache","keep":2,"uninstalled":false,"path":"/tmp"}"#
            )
            .is_err()
        );
        assert!(serde_json::from_str::<Request>(r#"{"operation":"RemovePackages","packages":[{"name":"x","version":"1","command":"id"}]}"#).is_err());
        assert!(read_frame(&mut &b"abc"[..]).is_err());
        assert!(read_frame(&mut &vec![b'x'; MAX_FRAME + 1][..]).is_err());
        assert!(serde_json::from_str::<Request>(r#"{"operation":"Exec","command":"id"}"#).is_err());
        assert!(
            serde_json::from_str::<Request>(r#"{"operation":"Sync","path":"/etc/passwd"}"#)
                .is_err()
        );
        assert!(read_frame(&mut &b""[..]).unwrap().is_none());
    }
}
