use std::fs::{self, File};
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use rustix::fs::OFlags;
use serde_json::{Value, json};

use crate::image_worker::{SVG_MAX_BYTES, supported, thumbnail};
use crate::path::{checked_file, version};

const PREFIX: usize = 8192;
const SVG_MIME: &str = "image/svg+xml";

/// Limits and selection for a single file or directory preview.
pub struct PreviewOptions<'a> {
    pub show_preview: bool,
    pub show_hidden: bool,
    pub text_max_bytes: u64,
    pub image_max_bytes: u64,
    pub version: Option<&'a str>,
    pub line: Option<u64>,
}

impl Default for PreviewOptions<'_> {
    fn default() -> Self {
        Self {
            show_preview: true,
            show_hidden: false,
            text_max_bytes: 10 << 20,
            image_max_bytes: 50 << 20,
            version: None,
            line: None,
        }
    }
}

/// Reads bounded metadata or a preview using the caller's path policy.
///
/// The policy must accept both the requested and resolved paths before their
/// contents are read. To enable image previews, dispatch `--preview-image`
/// to [`crate::image_worker`] before the current executable's usual startup.
pub fn read(
    path: &Path,
    options: &PreviewOptions<'_>,
    allowed: impl Fn(&Path) -> bool,
) -> Result<Value, String> {
    if !allowed(path) {
        return Err("Path excluded by Files settings.".into());
    }
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    let initial_version = version(&meta);
    if options.version.is_some_and(|v| v != initial_version) {
        return Err("File changed. Refresh and try again.".into());
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mime = if meta.is_dir() {
        "inode/directory".into()
    } else {
        gio::content_type_guess(Some(path), None).0.to_string()
    };
    let mut result = json!({"kind":"metadata","name":name,"path":path.to_string_lossy(),"hidden":name.starts_with('.'),"mime":mime,"size":meta.len(),"modified":meta.mtime(),"version":initial_version,"truncated":false});
    if !options.show_preview {
        return Ok(result);
    }
    if meta.is_dir() {
        let dir = checked_file(path, OFlags::DIRECTORY | OFlags::RDONLY, &allowed)?;
        let changed = "Directory changed. Refresh and try again.";
        if version(&dir.metadata().map_err(|e| e.to_string())?) != initial_version {
            return Err(changed.into());
        }
        let entries = fs::read_dir(format!("/proc/self/fd/{}", dir.as_raw_fd()))
            .map_err(|e| e.to_string())?;
        let mut children = Vec::new();
        let mut complete = true;
        let mut hidden_count = 0;
        for (index, entry) in entries.take(257).enumerate() {
            if index == 256 {
                complete = false;
                break;
            }
            let Ok(entry) = entry else {
                complete = false;
                continue;
            };
            let name = entry.file_name();
            if !allowed(&path.join(&name)) {
                continue;
            }
            if name.as_encoded_bytes().starts_with(b".") {
                hidden_count += 1;
                if !options.show_hidden {
                    continue;
                }
            }
            children.push((!entry.file_type().is_ok_and(|t| t.is_dir()), name));
        }
        if !unchanged(path, &dir, &initial_version)? {
            return Err(changed.into());
        }
        children.sort_unstable();
        if complete {
            result["childCount"] = children.len().into();
            result["hiddenCount"] = hidden_count.into();
        }
        result["truncated"] = (!complete || children.len() > 8).into();
        result["children"] = children
            .into_iter()
            .take(8)
            .map(|(file, name)| json!({"name":name.to_string_lossy(),"directory":!file}))
            .collect::<Vec<_>>()
            .into();
        result["kind"] = "directory".into();
        return Ok(result);
    }
    if !meta.is_file() {
        return Ok(result);
    }
    let text_limit = options.text_max_bytes.min(128 << 20);
    let image_limit = options.image_max_bytes.min(512 << 20);
    if meta.len() > text_limit.max(image_limit) {
        return Ok(result);
    }
    let handle = checked_file(path, OFlags::PATH, &allowed)?;
    if version(&handle.metadata().map_err(|e| e.to_string())?) != initial_version {
        return Err("File changed. Refresh and try again.".into());
    }
    let mut file =
        File::open(format!("/proc/self/fd/{}", handle.as_raw_fd())).map_err(|e| e.to_string())?;
    let mut prefix = Vec::new();
    (&mut file)
        .take(PREFIX as u64)
        .read_to_end(&mut prefix)
        .map_err(|e| e.to_string())?;
    let raster = supported(image::guess_format(&prefix).ok());
    let svg = !raster
        && (mime == SVG_MIME
            || path
                .extension()
                .is_some_and(|ext| ext.as_encoded_bytes().eq_ignore_ascii_case(b"svg"))
            || gio::content_type_guess(None::<&Path>, Some(prefix.as_slice())).0 == SVG_MIME);
    if raster || svg {
        if svg {
            result["mime"] = SVG_MIME.into();
        }
        let limit = if svg {
            image_limit.min(SVG_MAX_BYTES)
        } else {
            image_limit
        };
        if meta.len() <= limit {
            if let Some(image) = thumbnail(&mut file).map_err(|e| e.to_string())? {
                result["kind"] = "image".into();
                result["width"] = image.width.into();
                result["height"] = image.height.into();
                result["imageBase64"] = image.png_base64.into();
            } else {
                result["note"] = "Image preview unavailable within decoder limits.".into();
            }
        }
    } else if meta.len() <= text_limit && !prefix.contains(&0) {
        let selected = options.line.filter(|n| *n > 0);
        if selected.is_some_and(|n| {
            prefix.iter().filter(|&&b| b == b'\n').count() < n.saturating_add(4) as usize
        }) {
            (&mut file)
                .take(256 * 1024)
                .read_to_end(&mut prefix)
                .map_err(|e| e.to_string())?;
        }
        let text = match std::str::from_utf8(&prefix) {
            Ok(text) => Some(text),
            Err(err) if err.error_len().is_none() && (prefix.len() as u64) < meta.len() => {
                std::str::from_utf8(&prefix[..err.valid_up_to()]).ok()
            }
            Err(_) => None,
        };
        if let Some(text) = text.filter(|s| {
            !s.chars()
                .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
        }) {
            let start = selected.unwrap_or(1).saturating_sub(4) as usize;
            let begin = if start == 0 {
                Some(0)
            } else {
                text.match_indices('\n')
                    .nth(start - 1)
                    .map(|(at, _)| at + 1)
            };
            if let Some(begin) = begin {
                let tail = &text[begin..];
                let end = tail.floor_char_boundary(PREFIX.min(tail.len()));
                let lines: Vec<_> = tail[..end].lines().take(8).collect();
                result["truncated"] = (start > 0
                    || meta.len() > prefix.len() as u64
                    || end < tail.len()
                    || tail.lines().nth(8).is_some())
                .into();
                result["text"] = lines.join("\n").into();
                result["kind"] = "text".into();
                result["startLine"] = (start + 1).into();
                if let Some(selected) = selected {
                    result["selectedLine"] = selected.into();
                }
            } else {
                result["note"] = "Match is beyond the bounded text preview.".into();
            }
        }
    }
    if !unchanged(path, &file, &initial_version)? {
        return Err("File changed. Refresh and try again.".into());
    }
    Ok(result)
}

fn unchanged(path: &Path, file: &File, expected: &str) -> Result<bool, String> {
    Ok(
        version(&file.metadata().map_err(|e| e.to_string())?) == expected
            && fs::symlink_metadata(path).is_ok_and(|m| version(&m) == expected),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn bounded_text_and_special_file() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("sample.txt");
        fs::write(&path, "line\n".repeat(3000)).unwrap();
        let options = PreviewOptions {
            line: Some(9),
            ..Default::default()
        };
        let preview = read(&path, &options, |_| true).unwrap();
        assert_eq!(preview["truncated"], true);
        assert_eq!(preview["startLine"], 6);
        assert_eq!(preview["text"].as_str().unwrap().lines().count(), 8);
        fs::write(&path, b"x\0y").unwrap();
        assert_eq!(
            read(&path, &PreviewOptions::default(), |_| true).unwrap()["kind"],
            "metadata"
        );
        symlink("/dev/zero", tmp.path().join("link")).unwrap();
        assert_eq!(
            read(&tmp.path().join("link"), &PreviewOptions::default(), |_| {
                true
            })
            .unwrap()["kind"],
            "metadata"
        );
    }

    #[test]
    fn oversized_svg_never_falls_back_to_source_text() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("sample.SVG");
        fs::write(&path, r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#).unwrap();
        let preview = read(
            &path,
            &PreviewOptions {
                image_max_bytes: 1,
                ..Default::default()
            },
            |_| true,
        )
        .unwrap();
        assert_eq!(preview["kind"], "metadata");
        assert_eq!(preview["mime"], SVG_MIME);
        assert!(preview.get("text").is_none());
    }

    #[test]
    fn directory_visibility_policy_and_versions_are_checked() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("folder");
        fs::create_dir(&target).unwrap();
        symlink(&target, tmp.path().join("alias")).unwrap();
        for name in ["child.txt", ".hidden", "excluded.txt"] {
            fs::write(target.join(name), "contents").unwrap();
        }
        let options = PreviewOptions::default();
        let visible = read(&target, &options, |path| !path.ends_with("excluded.txt")).unwrap();
        assert_eq!(
            visible["children"],
            json!([{"name":"child.txt", "directory":false}])
        );
        assert_eq!(visible["childCount"], 1);
        assert_eq!(visible["hiddenCount"], 1);
        let all = read(
            &target,
            &PreviewOptions {
                show_hidden: true,
                ..options
            },
            |_| true,
        )
        .unwrap();
        assert_eq!(all["childCount"], 3);

        let path = tmp.path().join("alias/child.txt");
        let options = PreviewOptions::default();
        assert_eq!(
            read(&path, &options, |path| !path.starts_with(&target)),
            Err("Target excluded by Files settings.".into())
        );
        assert_eq!(
            read(
                &path,
                &PreviewOptions {
                    version: Some(visible["version"].as_str().unwrap()),
                    ..options
                },
                |_| true,
            ),
            Err("File changed. Refresh and try again.".into())
        );
    }
}
