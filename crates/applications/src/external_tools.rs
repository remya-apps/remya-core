//! Fixed external configuration launchers; configuration remains owned by each tool.
use serde_json::{Value, json};
use std::{
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Stdio},
};
const TOOLS: &[(&str, &str, &str, &str)] = &[
    (
        "time-more.fcitx5",
        "Fcitx 5 Configuration",
        "fcitx5-configtool",
        "fcitx",
    ),
    (
        "time-more.ibus",
        "IBus Preferences",
        "ibus-setup",
        "ibus-setup",
    ),
    (
        "system-more.kde",
        "KDE System Settings",
        "systemsettings",
        "systemsettings",
    ),
    (
        "system-more.gnome",
        "GNOME Settings",
        "gnome-control-center",
        "org.gnome.Settings",
    ),
    (
        "system-more.localsend",
        "LocalSend",
        "localsend",
        "localsend",
    ),
    (
        "system-more.kdeconnect",
        "KDE Connect",
        "kdeconnect-app",
        "kdeconnect",
    ),
    ("system-more.rustdesk", "RustDesk", "rustdesk", "rustdesk"),
    (
        "system-more.pomodoro",
        "Pomodoro",
        "gnome-pomodoro",
        "gnome-pomodoro",
    ),
    (
        "appearance-more.qt6ct",
        "Qt 6 Settings",
        "qt6ct",
        "preferences-desktop-theme",
    ),
    (
        "appearance-more.kvantum",
        "Kvantum Manager",
        "kvantummanager",
        "kvantum",
    ),
    (
        "appearance-more.gtk",
        "GTK Settings",
        "nwg-look",
        "nwg-look",
    ),
    (
        "appearance-more.gnome-tweaks",
        "GNOME Tweaks",
        "gnome-tweaks",
        "org.gnome.tweaks",
    ),
    (
        "appearance-more.openrgb",
        "OpenRGB",
        "openrgb",
        "org.openrgb.OpenRGB",
    ),
    (
        "accessibility-more.orca",
        "Orca screen reader",
        "orca",
        "orca",
    ),
];

pub fn is_setting(id: &str) -> bool {
    TOOLS.iter().any(|tool| tool.0 == id)
}

fn launch_error(id: &str) -> Option<&'static str> {
    if id == "system-more.gnome"
        && !std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .split(':')
            .any(|d| d.eq_ignore_ascii_case("GNOME") || d.eq_ignore_ascii_case("Unity"))
    {
        Some("GNOME Settings only supports GNOME or Unity sessions")
    } else {
        None
    }
}
fn detected(root: &Path, group: &str) -> Value {
    let prefix = format!("{group}-more.");
    let tools = TOOLS.iter()
        .filter(|(id, _, binary, _)| id.starts_with(&prefix) &&
            root.join(binary).metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
        .map(|(id, name, _, icon)| json!({"id":id,"name":name,"icon":icon,"launch_error":launch_error(id)}))
        .collect::<Vec<_>>();
    json!({"tools": tools})
}
pub fn read(group: &str) -> Result<Value, String> {
    if !["time", "system", "appearance", "accessibility"].contains(&group) {
        return Err("InvalidArgument:Unknown external settings group".into());
    }
    Ok(detected(Path::new("/usr/bin"), group))
}
pub fn read_setting(id: &str) -> Result<Value, String> {
    if !is_setting(id) {
        return Err("InvalidArgument:Unknown external settings tool".into());
    }
    read(id.split_once("-more.").unwrap().0)
}
pub fn open(id: &str) -> Result<Value, String> {
    if let Some(error) = launch_error(id) {
        return Err(format!("Unavailable:{error}"));
    }
    let (_, _, binary, _) = TOOLS
        .iter()
        .find(|(key, _, _, _)| *key == id)
        .ok_or("InvalidArgument:Unknown external settings tool")?;
    if !read_setting(id)?["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["id"] == id)
    {
        return Err("Unavailable:External configuration tool is not installed".into());
    }
    let mut command = Command::new(Path::new("/usr/bin").join(binary));
    if id == "accessibility-more.orca" {
        command.arg("--setup");
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Cannot open external configuration: {e}"))?;
    let pid = child.id();
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(json!({"opened":id,"pid":pid}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_installed_executable_tools_are_exposed() {
        let root = tempfile::tempdir().unwrap();
        assert!(
            detected(root.path(), "time")["tools"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        let file = root.path().join("fcitx5-configtool");
        std::fs::write(&file, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(
            detected(root.path(), "time")["tools"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            detected(root.path(), "time")["tools"][0]["id"],
            "time-more.fcitx5"
        );
        let localsend = root.path().join("localsend");
        std::fs::write(&localsend, "").unwrap();
        assert!(
            detected(root.path(), "system")["tools"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        std::fs::set_permissions(localsend, std::fs::Permissions::from_mode(0o700)).unwrap();
        let tools = detected(root.path(), "system");
        assert_eq!(tools["tools"][0]["id"], "system-more.localsend");
        assert_eq!(tools["tools"][0]["name"], "LocalSend");
        assert_eq!(tools["tools"].as_array().unwrap().len(), 1);
        assert!(open("../../bin/sh").is_err());
        assert!(read("../../bin").is_err());
        assert!(
            detected(root.path(), "appearance")["tools"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}
