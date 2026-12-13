use std::fs::{self, File, Metadata};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use rustix::fs::{CWD, Mode, OFlags, ResolveFlags, openat2};

/// Identifies the exact file metadata snapshot used for a preview or action.
pub fn version(m: &Metadata) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}",
        m.dev(),
        m.ino(),
        m.mode(),
        m.len(),
        m.ctime(),
        m.ctime_nsec()
    )
}

/// Opens the allowed target of a path without following replacement symlinks.
pub fn checked_file(
    path: &Path,
    flags: OFlags,
    allowed: &impl Fn(&Path) -> bool,
) -> Result<File, String> {
    if !allowed(path) {
        return Err("Path excluded by Files settings.".into());
    }
    let resolved = fs::canonicalize(path).map_err(|e| e.to_string())?;
    if !allowed(&resolved) {
        return Err("Target excluded by Files settings.".into());
    }
    let flags = if flags.contains(OFlags::PATH) {
        flags
    } else {
        flags | OFlags::NONBLOCK
    };
    let fd = openat2(
        CWD,
        &resolved,
        flags | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )
    .map_err(|e| e.to_string())?;
    let file = File::from(fd);
    if fd_path(&file)? != resolved {
        return Err("Path changed. Refresh and try again.".into());
    }
    Ok(file)
}

/// Resolves an open file descriptor through Linux procfs.
pub fn fd_path(file: &File) -> Result<PathBuf, String> {
    fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd())).map_err(|e| e.to_string())
}
