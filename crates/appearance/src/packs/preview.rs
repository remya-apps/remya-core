//! Cursor preview images for theme cards.
use super::catalog::{Roots, cursor_kinds, index, read_small, valid_name};
use super::invalid;
use base64::Engine;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;

/// The cursor images shown on a theme card, by role and freedesktop cursor names.
const PREVIEW_CURSORS: [(&str, &[&str]); 4] = [
    ("pointer", &["default", "left_ptr"]),
    ("text", &["text", "xterm"]),
    ("link", &["pointer", "hand2", "hand1"]),
    ("busy", &["wait", "watch"]),
];
const LOOKUP_LIMIT: usize = 256;
const PARENT_LIMIT: usize = 4096;
const DEPTH_LIMIT: usize = 8;

fn png(image: &xcursor::parser::Image) -> Result<String, String> {
    let mut bytes = vec![];
    let mut encoder = png::Encoder::new(&mut bytes, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer
        .write_image_data(&image.pixels_rgba)
        .map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

struct CursorLookup<'a> {
    roots: &'a [PathBuf],
    files: [Option<PathBuf>; PREVIEW_CURSORS.len()],
    visited: HashMap<String, usize>,
    lookups_left: usize,
    parents_left: usize,
}

impl CursorLookup<'_> {
    /// Follow parents in order, revisiting a theme only when more depth is available.
    fn find(&mut self, theme: &str, depth: usize) {
        if self.lookups_left == 0 || self.files.iter().all(Option::is_some) {
            return;
        }
        if self.visited.get(theme).is_some_and(|seen| *seen <= depth) {
            return;
        }
        self.visited.insert(theme.to_owned(), depth);
        let root_limit = if depth == 0 {
            self.roots.len()
        } else {
            self.lookups_left
        };
        for root in self.roots.iter().take(root_limit) {
            if depth > 0 {
                self.lookups_left -= 1;
            }
            let dir = root.join(theme).join("cursors");
            for (file, (_, names)) in self.files.iter_mut().zip(PREVIEW_CURSORS) {
                if file.is_none() {
                    *file = names.iter().map(|n| dir.join(n)).find(|p| p.is_file());
                }
            }
            if self.files.iter().all(Option::is_some) {
                return;
            }
        }
        if depth == DEPTH_LIMIT || self.parents_left == 0 {
            return;
        }
        let parents = self.roots.iter().take(self.lookups_left).find_map(|root| {
            self.lookups_left -= 1;
            index(&root.join(theme))?
                .string("Icon Theme", "Inherits")
                .ok()
        });
        let Some(parents) = parents else {
            return;
        };
        for parent in parents.split([',', ';']).map(str::trim) {
            if self.parents_left == 0 || self.lookups_left == 0 {
                break;
            }
            self.parents_left -= 1;
            if valid_name(parent) {
                self.find(parent, depth + 1);
            }
            if self.files.iter().all(Option::is_some) {
                break;
            }
        }
    }
}

/// Preview images of `theme` at the nominal size nearest to `size`.
pub fn cursor_preview(roots: &Roots, theme: &str, size: u32) -> Result<Value, String> {
    if !valid_name(theme) || theme == "default" {
        return Err(invalid("Unknown cursor theme"));
    }
    let roots = &roots.cursors;
    let (has_xcursor, scalable) = roots
        .iter()
        .map(|root| cursor_kinds(&root.join(theme)))
        .fold((false, false), |(xcursor, scalable), (x, s)| {
            (xcursor || x, scalable || s)
        });
    if !has_xcursor && !scalable {
        return Err(invalid("Unknown cursor theme"));
    }
    let mut lookup = CursorLookup {
        roots,
        files: Default::default(),
        visited: HashMap::new(),
        lookups_left: LOOKUP_LIMIT,
        parents_left: PARENT_LIMIT,
    };
    lookup.find(theme, 0);
    let mut sizes = vec![];
    let mut images = vec![];
    for ((role, _), file) in PREVIEW_CURSORS.into_iter().zip(lookup.files) {
        let Some(file) = file else {
            continue;
        };
        let Some(all) =
            read_small(&file, 16 * 1024 * 1024).and_then(|b| xcursor::parser::parse_xcursor(&b))
        else {
            continue;
        };
        let mut nominal: Vec<u32> = all.iter().map(|i| i.size).collect();
        nominal.sort_unstable();
        nominal.dedup();
        if sizes.is_empty() {
            sizes = nominal.clone();
        }
        let pick = nominal
            .iter()
            .copied()
            .find(|s| *s >= size)
            .or(nominal.last().copied());
        let Some(image) = pick.and_then(|s| all.iter().find(|i| i.size == s)) else {
            continue;
        };
        images.push(json!({
            "role": role,
            "png": png(image)?,
            "size": image.size,
            "width": image.width,
            "height": image.height,
            "xhot": image.xhot,
            "yhot": image.yhot,
        }));
    }
    Ok(json!({"id": theme, "sizes": sizes, "images": images, "scalable": scalable}))
}
