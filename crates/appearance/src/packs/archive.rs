//! Bounded theme archive preflight and extraction.
use super::invalid;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::OFlags;
use rustix::process::{Pid, PidfdFlags, Signal, kill_process_group, pidfd_open};
use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::{fs::OpenOptionsExt, process::CommandExt};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const ARCHIVE_LIMIT: u64 = 512 * 1024 * 1024;
pub(super) const EXTRACTED_LIMIT: u64 = 2 * 1024 * 1024 * 1024;
const ARCHIVE_ENTRIES: usize = 200_000;
const LISTING_LINE_LIMIT: usize = 64 * 1024;
const DIAGNOSTIC_LIMIT: usize = 16 * 1024;
const TIMEOUT: Duration = Duration::from_secs(120);

pub(super) fn unpack(source: &Path, snapshot: &Path, destination: &Path) -> Result<(), String> {
    let input = OpenOptions::new()
        .read(true)
        .custom_flags(OFlags::NONBLOCK.bits() as i32)
        .open(source)
        .map_err(invalid)?;
    let meta = input.metadata().map_err(invalid)?;
    if !meta.is_file() {
        return Err(invalid("Choose a theme folder or archive"));
    }
    let oversized = || invalid("The archive is larger than 512 MiB");
    if meta.len() > ARCHIVE_LIMIT {
        return Err(oversized());
    }
    {
        // List and extract the same bytes even if the selected file changes.
        let mut copy = File::create(snapshot).map_err(|e| e.to_string())?;
        if io::copy(&mut input.take(ARCHIVE_LIMIT + 1), &mut copy).map_err(|e| e.to_string())?
            > ARCHIVE_LIMIT
        {
            return Err(oversized());
        }
    }

    let mut listing = Listing::default();
    run(
        Command::new("bsdtar")
            .args(["-t", "-v", "--numeric-owner", "-f"])
            .arg(snapshot),
        TIMEOUT,
        Some(&mut listing),
    )
    .map_err(|e| invalid(format!("The archive cannot be read: {e}")))?;

    // bsdtar's default checks forbid escaping paths and extraction through symlinks.
    run(
        Command::new("bsdtar")
            .args(["-x", "-f"])
            .arg(snapshot)
            .arg("-C")
            .arg(destination)
            .args(["--no-same-owner", "--no-same-permissions"]),
        TIMEOUT,
        None,
    )
    .map_err(|e| invalid(format!("The archive cannot be unpacked: {e}")))
}

#[derive(Default)]
struct Listing {
    line: Vec<u8>,
    count: usize,
    size: u64,
}

impl Listing {
    fn read(&mut self, output: &[u8]) -> Result<(), String> {
        for chunk in output.split_inclusive(|b| *b == b'\n') {
            let complete = chunk.strip_suffix(b"\n");
            let bytes = complete.unwrap_or(chunk);
            if self.line.len() + bytes.len() > LISTING_LINE_LIMIT {
                return Err("The archive listing contains an overlong entry".into());
            }
            self.line.extend_from_slice(bytes);
            if complete.is_none() {
                continue;
            }
            self.count += 1;
            if self.count > ARCHIVE_ENTRIES {
                return Err("The archive has too many files".into());
            }
            // Mode, links, numeric owner, numeric group, size, ...
            let size = self
                .line
                .split(u8::is_ascii_whitespace)
                .filter(|field| !field.is_empty())
                .nth(4)
                .and_then(|field| std::str::from_utf8(field).ok())
                .and_then(|field| field.parse::<u64>().ok())
                .ok_or("Invalid archive listing entry")?;
            self.size = self.size.saturating_add(size);
            if self.size > EXTRACTED_LIMIT {
                return Err("The theme is larger than 2 GiB".into());
            }
            self.line.clear();
        }
        Ok(())
    }
}

fn run(
    command: &mut Command,
    timeout: Duration,
    listing: Option<&mut Listing>,
) -> Result<(), String> {
    let stdout = if listing.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    };
    let mut child = command
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(Stdio::piped())
        .env("LC_ALL", "C")
        .process_group(0)
        .spawn()
        .map_err(|e| format!("bsdtar: {e}"))?;
    let (status, diagnostics) = match read_command(&mut child, timeout, listing) {
        Ok(output) => output,
        Err(error) => {
            let _ = kill_process_group(Pid::from_child(&child), Signal::KILL);
            let _ = child.wait();
            return Err(error);
        }
    };
    if status.success() {
        return Ok(());
    }
    let diagnostics = String::from_utf8_lossy(&diagnostics);
    let diagnostics = diagnostics.trim();
    Err(if diagnostics.is_empty() {
        format!("bsdtar exited with {status}")
    } else {
        diagnostics.into()
    })
}

fn read_command(
    child: &mut Child,
    timeout: Duration,
    mut listing: Option<&mut Listing>,
) -> Result<(ExitStatus, Vec<u8>), String> {
    let mut pipes = [
        child.stdout.take().map(OwnedFd::from).map(File::from),
        child.stderr.take().map(OwnedFd::from).map(File::from),
    ];
    let mut diagnostics = Vec::new();
    let mut buffer = [0; 8192];
    let deadline = Instant::now() + timeout;
    loop {
        if pipes.iter().all(Option::is_none) {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                return Ok((status, diagnostics));
            }
            let process = pidfd_open(Pid::from_child(child), PidfdFlags::empty())
                .map_err(|e| e.to_string())?;
            let mut fds = [PollFd::new(&process, PollFlags::IN)];
            wait_ready(&mut fds, deadline)?;
            if !fds[0].revents().intersects(PollFlags::IN | PollFlags::HUP) {
                return Err("Could not wait for bsdtar to exit".into());
            }
            return child
                .wait()
                .map(|status| (status, diagnostics))
                .map_err(|e| e.to_string());
        }

        let ready = {
            let mut fds: Vec<_> = pipes
                .iter()
                .flatten()
                .map(|pipe| PollFd::new(pipe, PollFlags::IN))
                .collect();
            wait_ready(&mut fds, deadline)?;
            let mut flags = fds.iter().map(|fd| !fd.revents().is_empty());
            pipes
                .each_ref()
                .map(|pipe| pipe.is_some() && flags.next() == Some(true))
        };
        for (index, (pipe, ready)) in pipes.iter_mut().zip(ready).enumerate() {
            let Some(file) = pipe.as_mut().filter(|_| ready) else {
                continue;
            };
            match file.read(&mut buffer) {
                Ok(0) => {
                    *pipe = None;
                    if index == 0
                        && listing
                            .as_ref()
                            .is_some_and(|listing| !listing.line.is_empty())
                    {
                        return Err("Incomplete archive listing entry".into());
                    }
                }
                Ok(len) if index == 0 => {
                    if let Some(listing) = &mut listing {
                        listing.read(&buffer[..len])?;
                    }
                }
                Ok(len) => {
                    let len = len.min(DIAGNOSTIC_LIMIT - diagnostics.len());
                    diagnostics.extend_from_slice(&buffer[..len]);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.to_string()),
            }
        }
    }
}

fn wait_ready(fds: &mut [PollFd<'_>], deadline: Instant) -> Result<(), String> {
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("bsdtar timed out".into());
        }
        let wait = Timespec {
            tv_sec: remaining.as_secs() as _,
            tv_nsec: remaining.subsec_nanos().into(),
        };
        match poll(fds, Some(&wait)) {
            Ok(0) => return Err("bsdtar timed out".into()),
            Ok(_) => return Ok(()),
            Err(rustix::io::Errno::INTR) => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_limits_apply_while_reading() {
        let mut listing = Listing {
            count: ARCHIVE_ENTRIES - 1,
            ..Listing::default()
        };
        listing.read(b"-rw-r--r-- 1 0 0 2").unwrap();
        listing.read(b"4 Jan 1 theme/cursor\n").unwrap();
        assert_eq!(listing.size, 24);
        assert!(
            listing
                .read(b"-rw-r--r-- 1 0 0 0 Jan 1 theme/extra\n")
                .is_err()
        );

        let oversized = format!(
            "-rw-r--r-- 1 0 0 {} Jan 1 theme/file\n",
            EXTRACTED_LIMIT + 1
        );
        assert!(Listing::default().read(oversized.as_bytes()).is_err());
        assert!(
            Listing::default()
                .read(&vec![b'a'; LISTING_LINE_LIMIT + 1])
                .is_err()
        );
    }

    #[test]
    fn archive_process_rejects_early_and_limits_diagnostics() {
        let timeout = Duration::from_secs(2);
        let mut listing = Listing::default();
        let error = run(
            Command::new("sh").args(["-c", "printf 'invalid listing\\n'; sleep 10"]),
            timeout,
            Some(&mut listing),
        )
        .unwrap_err();
        assert_eq!(error, "Invalid archive listing entry");

        let error = run(
            Command::new("sh").args(["-c", "head -c 50000 /dev/zero >&2; exit 1"]),
            timeout,
            None,
        )
        .unwrap_err();
        assert_eq!(error.len(), DIAGNOSTIC_LIMIT);

        let error = run(
            Command::new("sh").args(["-c", "exec 2>&-; exec sleep 10"]),
            Duration::from_millis(100),
            None,
        )
        .unwrap_err();
        assert_eq!(error, "bsdtar timed out");
    }
}
