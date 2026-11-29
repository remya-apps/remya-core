//! Cursor preview images for theme cards.
use super::catalog::{Roots, index, list, read_small, valid_name};
use super::invalid;
use base64::Engine;
use serde_json::{Value, json};
use std::path::PathBuf;

/// The cursor images shown on a theme card, by role and freedesktop cursor names.
const PREVIEW_CURSORS: [(&str, &[&str]); 4] = [
    ("pointer", &["default", "left_ptr"]),
    ("text", &["text", "xterm"]),
    ("link", &["pointer", "hand2", "hand1"]),
    ("busy", &["wait", "watch"]),
];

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

/// Finds a cursor file in `theme`, following `Inherits` like libXcursor.
fn cursor_file(roots: &Roots, theme: &str, names: &[&str], depth: usize) -> Option<PathBuf> {
    if depth > 8 {
        return None;
    }
    for root in &roots.cursors {
        let dir = root.join(theme);
        if let Some(file) = names
            .iter()
            .map(|n| dir.join("cursors").join(n))
            .find(|p| p.is_file())
        {
            return Some(file);
        }
    }
    let parents = roots.cursors.iter().find_map(|r| {
        index(&r.join(theme))?
            .string("Icon Theme", "Inherits")
            .ok()
            .map(|s| s.to_string())
    })?;
    parents
        .split([',', ';'])
        .map(str::trim)
        .filter(|p| valid_name(p) && *p != theme)
        .find_map(|p| cursor_file(roots, p, names, depth + 1))
}

/// Preview images of `theme` at the nominal size nearest to `size`.
pub fn cursor_preview(roots: &Roots, theme: &str, size: u32) -> Result<Value, String> {
    if !valid_name(theme) {
        return Err(invalid("Unknown cursor theme"));
    }
    let pack = list(roots)
        .into_iter()
        .find(|p| p.id == theme && (p.cursors || p.scalable))
        .ok_or_else(|| invalid("Unknown cursor theme"))?;
    let mut sizes = vec![];
    let mut images = vec![];
    for (role, names) in PREVIEW_CURSORS {
        let Some(file) = cursor_file(roots, theme, names, 0) else {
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
    Ok(json!({"id": pack.id, "sizes": sizes, "images": images, "scalable": pack.scalable}))
}
