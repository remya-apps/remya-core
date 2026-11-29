use super::*;

pub(super) fn desktop_fields(text: &str) -> Vec<(String, String)> {
    let mut inside = false;
    let mut fields = vec![];
    for line in text.lines() {
        if line.starts_with('[') {
            inside = line.trim() == "[Desktop Entry]";
        } else if inside
            && !line.starts_with('#')
            && let Some((key, value)) = line.split_once('=')
        {
            fields.push((key.trim().to_string(), value.trim().to_string()));
        }
    }
    fields
}
pub(super) fn field<'a>(fields: &'a [(String, String)], key: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}
/// Desktop Exec quoting, then the string-value escaping the specification layers on top.
pub(super) fn exec_quote(path: &Path) -> String {
    let mut value = path.to_string_lossy().replace('%', "%%");
    for c in ['\\', '"', '`', '$'] {
        value = value.replace(c, &format!("\\{c}"));
    }
    format!("\"{}\"", value.replace('\\', "\\\\"))
}
/// The visible entry; hidden ones are the application's own URL or folder handlers.
pub(super) fn launcher<'a>(
    entries: &'a [(PathBuf, Vec<(String, String)>)],
    path: &Path,
) -> Option<&'a (PathBuf, Vec<(String, String)>)> {
    entries
        .iter()
        .find(|(_, f)| desktop_refers(f, path) && field(f, "NoDisplay") != Some("true"))
}
pub(super) fn desktop_refers(fields: &[(String, String)], path: &Path) -> bool {
    field(fields, "Exec").is_some_and(|exec| {
        exec.contains(&*path.to_string_lossy()) || exec.contains(&exec_quote(path))
    })
}
/// Keeps the application's descriptive keys. Exec and actions never come from the image.
pub(super) fn render_entry(
    embedded: &[(String, String)],
    previous: &[(String, String)],
    path: &Path,
    icon: Option<&str>,
) -> String {
    // Descriptive keys only; anything executable or non-standard stays out of the launcher.
    const KEPT: [&str; 13] = [
        "Name",
        "GenericName",
        "Comment",
        "Categories",
        "Keywords",
        "MimeType",
        "StartupWMClass",
        "StartupNotify",
        "Terminal",
        "OnlyShowIn",
        "NotShowIn",
        "PrefersNonDefaultGPU",
        "SingleMainWindow",
    ];
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let code = field(embedded, "Exec")
        .and_then(|exec| {
            ["%F", "%f", "%U", "%u"]
                .into_iter()
                .find(|c| exec.contains(c))
        })
        .map_or(String::new(), |c| format!(" {c}"));
    let mut text = String::from("[Desktop Entry]\nType=Application\n");
    if field(embedded, "Name").is_none() {
        text += &format!("Name={name}\n");
    }
    // The runtime's optional self-integration prompt must not compete with this launcher.
    text += &format!("Exec=env DESKTOPINTEGRATION=1 {}{code}\n", exec_quote(path));
    if let Some(icon) = icon {
        text += &format!("Icon={icon}\n");
    }
    for (key, value) in embedded {
        let base = key.split('[').next().unwrap_or(key);
        if KEPT.contains(&base) || base.starts_with("X-") {
            text += &format!("{key}={value}\n");
        }
    }
    for key in ["X-AppImage-UpdateURL", "X-AppImage-Homepage"] {
        if field(embedded, key).is_none()
            && let Some(value) = field(previous, key)
        {
            text += &format!("{key}={value}\n");
        }
    }
    text
}
pub(super) fn safe_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || "-_.+ ".contains(*c))
        .collect::<String>()
        .trim()
        .trim_start_matches(['.', '-'])
        .replace(' ', "-")
}
pub(super) fn valid_id(id: &str) -> bool {
    !id.starts_with(['.', '-'])
        && !id.contains('/')
        && id.len() <= 255
        && id.to_lowercase().ends_with(".appimage")
}
