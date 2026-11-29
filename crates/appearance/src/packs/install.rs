//! Installing packs into the user's icon folder and removing them.
use super::catalog::{Roots, inspect, valid_name};
use super::invalid;
use remya_display::run_bytes;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const ARCHIVE_LIMIT: u64 = 512 * 1024 * 1024;
const EXTRACTED_LIMIT: u64 = 2 * 1024 * 1024 * 1024;
const ARCHIVE_ENTRIES: usize = 200_000;
const TIMEOUT: Duration = Duration::from_secs(120);

/// Size of a pack folder. Links must be relative and stay inside `root`, as the
/// links between cursor names do.
fn tree_size(root: &Path, path: &Path) -> Result<u64, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let kind = meta.file_type();
    if kind.is_symlink() {
        let target = fs::read_link(path).map_err(|e| e.to_string())?;
        if !link_stays_inside(root, path, &target) {
            return Err(invalid(format!(
                "{} links outside the theme",
                path.display()
            )));
        }
        return Ok(0);
    }
    if kind.is_file() {
        return Ok(meta.len());
    }
    if !kind.is_dir() {
        return Err(invalid(format!(
            "{} is not a regular file or folder",
            path.display()
        )));
    }
    let mut total = 0;
    for entry in fs::read_dir(path).map_err(|e| e.to_string())? {
        total += tree_size(root, &entry.map_err(|e| e.to_string())?.path())?;
        if total > EXTRACTED_LIMIT {
            return Err(invalid("The theme is larger than 2 GiB"));
        }
    }
    Ok(total)
}

fn link_stays_inside(root: &Path, link: &Path, target: &Path) -> bool {
    use std::path::Component;
    let Ok(base) = link.parent().unwrap_or(root).strip_prefix(root) else {
        return false;
    };
    let mut depth = base.components().count();
    for part in target.components() {
        match part {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir if depth > 0 => depth -= 1,
            _ => return false,
        }
    }
    true
}

/// Counts and sizes an archive's entries from `bsdtar -tv` before anything is unpacked.
fn check_archive(from: &str) -> Result<(), String> {
    let listing = run_bytes("bsdtar", &["-t", "-v", "-f", from], &[], TIMEOUT)
        .map_err(|e| invalid(format!("The archive cannot be read: {e}")))?;
    let mut total: u64 = 0;
    for (count, line) in String::from_utf8_lossy(&listing).lines().enumerate() {
        if count >= ARCHIVE_ENTRIES {
            return Err(invalid("The archive has too many files"));
        }
        // Mode, links, owner, group, size, ...
        let size = line
            .split_whitespace()
            .nth(4)
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or_else(|| invalid("The archive cannot be read"))?;
        total = total.saturating_add(size);
        if total > EXTRACTED_LIMIT {
            return Err(invalid("The theme is larger than 2 GiB"));
        }
    }
    Ok(())
}

/// Copies a folder, keeping symbolic links as links (cursor themes rely on them).
fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(from).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() {
        let target = fs::read_link(from).map_err(|e| e.to_string())?;
        return std::os::unix::fs::symlink(target, to).map_err(|e| e.to_string());
    }
    if meta.is_file() {
        return fs::copy(from, to).map(|_| ()).map_err(|e| e.to_string());
    }
    fs::create_dir(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in fs::read_dir(from).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        copy_tree(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

/// Theme folders inside an unpacked pack, without descending into a found theme.
fn theme_folders(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let is_theme = ["index.theme", "cursors", "hyprcursors"]
        .iter()
        .any(|n| fs::symlink_metadata(dir.join(n)).is_ok());
    if is_theme && depth > 0 {
        found.push(dir.to_owned());
        return;
    }
    if depth >= 4 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<_> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    children.sort();
    for child in children {
        theme_folders(&child, depth + 1, found);
    }
}

/// Installs every theme in a folder or archive into the user's icon folder.
pub fn install(roots: &Roots, source: &Path) -> Result<Vec<String>, String> {
    if !source.is_absolute() {
        return Err(invalid("Choose a theme folder or archive"));
    }
    let meta = fs::metadata(source).map_err(|e| invalid(format!("{}: {e}", source.display())))?;
    fs::create_dir_all(&roots.user).map_err(|e| format!("{}: {e}", roots.user.display()))?;
    let staging = tempfile::Builder::new()
        .prefix(".remya-settings-theme-")
        .tempdir_in(&roots.user)
        .map_err(|e| e.to_string())?;
    if meta.is_dir() {
        let name = source
            .file_name()
            .ok_or_else(|| invalid("Choose a theme folder"))?;
        tree_size(source, source)?;
        copy_tree(source, &staging.path().join(name))?;
    } else {
        if meta.len() > ARCHIVE_LIMIT {
            return Err(invalid("The archive is larger than 512 MiB"));
        }
        let (from, to) = (
            source
                .to_str()
                .ok_or_else(|| invalid("Unsupported file name"))?,
            staging.path().to_str().ok_or("Unsupported icon folder")?,
        );
        check_archive(from)?;
        // bsdtar refuses absolute paths, `..` and writes through links unless told otherwise.
        run_bytes(
            "bsdtar",
            &[
                "-x",
                "-f",
                from,
                "-C",
                to,
                "--no-same-owner",
                "--no-same-permissions",
            ],
            &[],
            TIMEOUT,
        )
        .map_err(|e| invalid(format!("The archive cannot be unpacked: {e}")))?;
    }
    tree_size(staging.path(), staging.path())?;
    let mut folders = vec![];
    theme_folders(staging.path(), 0, &mut folders);
    let mut moves = vec![];
    for folder in folders {
        let name = folder
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        let pack = inspect(&folder, &name);
        if !(pack.icons || pack.cursors || pack.scalable) {
            continue;
        }
        if !valid_name(&name) || matches!(name.as_str(), "default" | "hicolor") {
            return Err(invalid(format!(
                "\"{name}\" cannot be used as a theme name"
            )));
        }
        let target = roots.user.join(&name);
        if fs::symlink_metadata(&target).is_ok() || moves.iter().any(|(_, n)| *n == name) {
            return Err(invalid(format!("\"{name}\" is already installed")));
        }
        moves.push((folder, name));
    }
    if moves.is_empty() {
        return Err(invalid("No icon or cursor theme was found"));
    }
    for (folder, name) in &moves {
        fs::rename(folder, roots.user.join(name)).map_err(|e| e.to_string())?;
    }
    Ok(moves.into_iter().map(|(_, n)| n).collect())
}

/// Removes a theme from the user's icon folder.
pub fn remove(roots: &Roots, id: &str) -> Result<(), String> {
    if !valid_name(id) {
        return Err(invalid("Unknown theme"));
    }
    let path = roots.user.join(id);
    let meta = fs::symlink_metadata(&path)
        .map_err(|_| invalid("Only themes in your own icon folder can be removed"))?;
    if meta.file_type().is_symlink() {
        fs::remove_file(&path)
    } else {
        fs::remove_dir_all(&path)
    }
    .map_err(|e| format!("{}: {e}", path.display()))
}
