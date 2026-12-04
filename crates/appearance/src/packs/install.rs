//! Installing packs into the user's icon folder and removing them.
use super::archive::{self, EXTRACTED_LIMIT};
use super::catalog::{Roots, inspect, valid_name};
use super::invalid;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Checks size and file types. In staging, check each link against its own theme.
fn tree_size(root: Option<&Path>, path: &Path, themes: &[PathBuf]) -> Result<u64, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let kind = meta.file_type();
    if kind.is_symlink() {
        if root.is_some_and(|root| !link_stays_inside(root, path)) {
            return Err(invalid(format!(
                "{} links outside the theme or has an unresolved target",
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
    let root = if themes
        .binary_search_by(|theme| theme.as_path().cmp(path))
        .is_ok()
    {
        Some(path)
    } else {
        root
    };
    let mut total = 0;
    for entry in fs::read_dir(path).map_err(|e| e.to_string())? {
        total += tree_size(root, &entry.map_err(|e| e.to_string())?.path(), themes)?;
        if total > EXTRACTED_LIMIT {
            return Err(invalid("The theme is larger than 2 GiB"));
        }
    }
    Ok(total)
}

fn link_stays_inside(root: &Path, link: &Path) -> bool {
    let Some(base) = link.parent().filter(|parent| parent.starts_with(root)) else {
        return false;
    };
    let Ok(target) = fs::read_link(link) else {
        return false;
    };
    // Linux follows at most 40 symlinks for a lookup, including the starting link.
    resolve_link(root, &mut base.to_owned(), &target, &mut 39) && link.exists()
}

fn resolve_link(root: &Path, path: &mut PathBuf, target: &Path, links_left: &mut usize) -> bool {
    for part in target.components() {
        match part {
            Component::Normal(name) => {
                path.push(name);
                let Ok(meta) = fs::symlink_metadata(&path) else {
                    return false;
                };
                if meta.file_type().is_symlink() {
                    let (Some(next), Ok(target)) =
                        (links_left.checked_sub(1), fs::read_link(&path))
                    else {
                        return false;
                    };
                    *links_left = next;
                    path.pop();
                    if !resolve_link(root, path, &target, links_left) {
                        return false;
                    }
                }
            }
            Component::CurDir => {}
            Component::ParentDir if path.as_path() != root => {
                path.pop();
            }
            _ => return false,
        }
    }
    true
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
    for child in entries.flatten() {
        if child.file_type().is_ok_and(|kind| kind.is_dir()) {
            theme_folders(&child.path(), depth + 1, found);
        }
    }
}

/// Installs every theme in a folder or archive into the user's icon folder.
pub fn install(roots: &Roots, source: &Path) -> Result<Vec<String>, String> {
    if !source.is_absolute() {
        return Err(invalid("Choose a theme folder or archive"));
    }
    let meta = fs::metadata(source).map_err(|e| invalid(format!("{}: {e}", source.display())))?;
    if !meta.is_dir() && !meta.is_file() {
        return Err(invalid("Choose a theme folder or archive"));
    }
    fs::create_dir_all(&roots.user).map_err(|e| format!("{}: {e}", roots.user.display()))?;
    let staging = tempfile::Builder::new()
        .prefix(".remya-settings-theme-")
        .tempdir_in(&roots.user)
        .map_err(|e| e.to_string())?;
    let unpacked = staging.path().join("contents");
    fs::create_dir(&unpacked).map_err(|e| e.to_string())?;
    if meta.is_dir() {
        if source.is_symlink() {
            return Err(invalid("Choose a theme folder"));
        }
        let name = source
            .file_name()
            .ok_or_else(|| invalid("Choose a theme folder"))?;
        let source_path = source.canonicalize().map_err(invalid)?;
        if unpacked
            .canonicalize()
            .map_err(invalid)?
            .starts_with(source_path)
        {
            return Err(invalid(
                "The theme folder contains the installation staging directory",
            ));
        }
        tree_size(None, source, &[])?;
        copy_tree(source, &unpacked.join(name))?;
    } else {
        archive::unpack(source, &staging.path().join("archive"), &unpacked)?;
    }
    let mut folders = vec![];
    theme_folders(&unpacked, 0, &mut folders);
    folders.sort_unstable();
    tree_size(Some(&unpacked), &unpacked, &folders)?;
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
