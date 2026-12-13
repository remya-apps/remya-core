use super::apply::read_context;
use super::catalog::inspect;
use super::*;
use crate::ThemeTargetStatus;
use std::process::Command;

#[test]
fn refresh_adopts_the_selected_packs_and_size_only_after_management() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("themes.toml");
    let mut manager = ThemePacks::new(path.clone());
    let before = Prefs {
        cursor_theme: "Adwaita".into(),
        cursor_size: 24,
        icon_theme: "Adwaita".into(),
    };
    let after = Prefs {
        cursor_theme: "Breeze".into(),
        cursor_size: 48,
        icon_theme: "Papirus".into(),
    };
    manager.read_selection(Ok(before.clone()), true).unwrap();
    assert!(!path.exists());

    manager.save(&before).unwrap();
    manager.read_selection(Ok(after.clone()), true).unwrap();
    assert_eq!(manager.state()["saved"], after.by_id());
    assert_eq!(manager.state()["system"], after.by_id());
    assert_eq!(manager.state()["conflict"], false);
    assert_eq!(
        toml::from_str::<Prefs>(&fs::read_to_string(&path).unwrap()).unwrap(),
        after
    );

    let saved = fs::read_to_string(&path).unwrap();
    assert!(
        manager
            .read_selection(Err("Unavailable".into()), true)
            .is_err()
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), saved);
    assert_eq!(manager.state()["saved"], after.by_id());
}

fn roots(dir: &Path) -> Roots {
    Roots::new(
        dir.join("home"),
        dir.join("home/.local/share"),
        &format!("{}:relative", dir.join("usr").display()),
        None,
    )
}

fn theme(root: &Path, id: &str, index: &str, cursor: bool) {
    let dir = root.join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("index.theme"), index).unwrap();
    if cursor {
        fs::create_dir_all(dir.join("cursors")).unwrap();
        fs::write(dir.join("cursors/left_ptr"), xcursor_file()).unwrap();
        std::os::unix::fs::symlink("left_ptr", dir.join("cursors/default")).unwrap();
    }
}

/// A one-image XCursor file: 2x2 pixels, nominal size 24.
fn xcursor_file() -> Vec<u8> {
    let mut b = vec![];
    let u = |b: &mut Vec<u8>, v: u32| b.extend_from_slice(&v.to_le_bytes());
    b.extend_from_slice(b"Xcur");
    u(&mut b, 16);
    u(&mut b, 0x10000);
    u(&mut b, 1);
    u(&mut b, 0xfffd0002);
    u(&mut b, 24);
    u(&mut b, 28);
    for v in [36, 0xfffd0002, 24, 1, 2, 2, 0, 0, 50] {
        u(&mut b, v);
    }
    for _ in 0..4 {
        u(&mut b, 0xff336699);
    }
    b
}

#[test]
fn search_path_order_and_xcursor_path() {
    let r = Roots::new(
        "/h".into(),
        "/h/data".into(),
        "/usr/share:rel",
        Some("~/c:/x:rel"),
    );
    assert_eq!(
        r.icons,
        [
            "/h/data/icons",
            "/h/.icons",
            "/usr/share/icons",
            "/usr/share/pixmaps"
        ]
        .map(PathBuf::from)
    );
    assert_eq!(r.cursors, ["/h/c", "/x"].map(PathBuf::from));
    assert!(!valid_name("../x") && !valid_name(".hidden") && !valid_name("a\"b"));
    assert!(valid_name("Bibata-Modern Classic"));
}

#[test]
fn lists_icon_and_cursor_themes_with_precedence_and_previews() {
    let dir = tempfile::tempdir().unwrap();
    let r = roots(dir.path());
    let system = dir.path().join("usr/icons");
    theme(
        &system,
        "Papirus",
        "[Icon Theme]\nName=Papirus\nDirectories=48x48/apps\n",
        false,
    );
    theme(
        &system,
        "hicolor",
        "[Icon Theme]\nName=Hicolor\nDirectories=48x48/apps\n",
        false,
    );
    theme(
        &system,
        "Hidden",
        "[Icon Theme]\nName=H\nHidden=true\nDirectories=a\n",
        false,
    );
    theme(&system, "Bare", "[Icon Theme]\nName=Bare\n", false);
    theme(&system, "Bibata", "[Icon Theme]\nName=Bibata\n", true);
    theme(&r.user, "Papirus", "[Icon Theme]\nName=My Papirus\n", true);
    let packs = list(&r);
    let ids: Vec<_> = packs.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["Bibata", "Hidden", "Papirus"]);
    assert!(packs[1].hidden);
    let papirus = &packs[2];
    assert!(papirus.user && papirus.icons && papirus.cursors);
    assert_eq!(papirus.name, "My Papirus");
    let preview = cursor_preview(&r, "Bibata", 48).unwrap();
    assert_eq!(preview["sizes"], json!([24]));
    assert_eq!(preview["images"][0]["role"], "pointer");
    assert!(!preview["images"][0]["png"].as_str().unwrap().is_empty());
    assert!(cursor_preview(&r, "../Bibata", 24).is_err());
    assert!(cursor_preview(&r, "Papirus2", 24).is_err());
}

#[test]
fn previews_follow_parent_order_and_revisit_a_theme_from_a_shallower_path() {
    let dir = tempfile::tempdir().unwrap();
    let r = roots(dir.path());
    theme(
        &r.user,
        "Start",
        "[Icon Theme]\nInherits=Long0,Shared,Other\n",
        true,
    );
    for i in 0..7 {
        let parent = if i == 6 {
            "Shared".to_owned()
        } else {
            format!("Long{}", i + 1)
        };
        theme(
            &r.user,
            &format!("Long{i}"),
            &format!("[Icon Theme]\nInherits={parent}\n"),
            false,
        );
    }
    theme(
        &r.user,
        "Shared",
        "[Icon Theme]\nInherits=Start,Shared,Good\n",
        false,
    );
    theme(&r.user, "Good", "[Icon Theme]\n", true);
    fs::write(r.user.join("Good/cursors/text"), xcursor_file()).unwrap();
    theme(&r.user, "Other", "[Icon Theme]\n", true);
    fs::write(r.user.join("Other/cursors/text"), b"not a cursor").unwrap();

    let preview = cursor_preview(&r, "Start", 24).unwrap();
    assert_eq!(preview["images"][1]["role"], "text");
}

#[test]
fn previews_bound_repeated_parent_references() {
    let dir = tempfile::tempdir().unwrap();
    let r = roots(dir.path());
    let index = |repeats| format!("[Icon Theme]\nInherits={}Good\n", "Start,".repeat(repeats));
    theme(&r.user, "Start", &index(4095), true);
    theme(&r.user, "Good", "[Icon Theme]\n", true);
    fs::write(r.user.join("Good/cursors/text"), xcursor_file()).unwrap();
    let images = |preview: Value| preview["images"].as_array().unwrap().len();
    assert_eq!(images(cursor_preview(&r, "Start", 24).unwrap()), 2);

    fs::write(r.user.join("Start/index.theme"), index(4096)).unwrap();
    assert_eq!(images(cursor_preview(&r, "Start", 24).unwrap()), 1);
}

#[test]
fn preview_finds_the_selected_theme_in_later_configured_roots() {
    let dir = tempfile::tempdir().unwrap();
    let mut r = roots(dir.path());
    r.cursors = (0..300).map(|i| dir.path().join(i.to_string())).collect();
    r.cursors.push(r.user.clone());
    theme(&r.user, "Late", "[Icon Theme]\n", true);
    let preview = cursor_preview(&r, "Late", 24).unwrap();
    assert_eq!(preview["images"][0]["role"], "pointer");
}

#[test]
fn install_copies_folders_with_links_and_refuses_duplicates_and_empty_packs() {
    let dir = tempfile::tempdir().unwrap();
    let r = roots(dir.path());
    let download = dir.path().join("download");
    theme(&download, "Cool", "[Icon Theme]\nName=Cool\n", true);
    assert_eq!(install(&r, &download.join("Cool")).unwrap(), ["Cool"]);
    assert!(r.user.join("Cool/cursors/default").is_symlink());
    assert!(
        install(&r, &download.join("Cool"))
            .unwrap_err()
            .contains("already installed")
    );
    // A folder holding several themes installs each of them.
    theme(
        &download,
        "Two",
        "[Icon Theme]\nName=Two\nDirectories=a\n",
        false,
    );
    fs::create_dir_all(download.join("pack")).unwrap();
    fs::rename(download.join("Two"), download.join("pack/Two")).unwrap();
    assert_eq!(install(&r, &download.join("pack")).unwrap(), ["Two"]);
    fs::create_dir_all(download.join("empty/x")).unwrap();
    assert!(install(&r, &download.join("empty")).is_err());
    assert!(install(&r, Path::new("relative")).is_err());
    assert_eq!(
        fs::read_dir(&r.user).unwrap().count(),
        2,
        "no staging folder is left behind"
    );
    remove(&r, "Two").unwrap();
    assert!(remove(&r, "Two").is_err());
    assert!(remove(&r, "../download").is_err());
}

#[test]
fn untrusted_packs_cannot_escape_or_make_reads_unbounded() {
    let dir = tempfile::tempdir().unwrap();
    let r = roots(dir.path());
    let download = dir.path().join("download");
    for (id, target) in [("Abs", "/etc/hostname"), ("Up", "../../../outside")] {
        theme(&download, id, "[Icon Theme]\nName=x\n", true);
        std::os::unix::fs::symlink(target, download.join(id).join("cursors/text")).unwrap();
        assert!(
            install(&r, &download.join(id))
                .unwrap_err()
                .contains("links outside the theme"),
            "{id}"
        );
    }
    // An index.theme that is a device is ignored instead of read forever.
    fs::create_dir_all(download.join("Dev")).unwrap();
    std::os::unix::fs::symlink("/dev/zero", download.join("Dev/index.theme")).unwrap();
    let pack = inspect(&download.join("Dev"), "Dev");
    assert!(!pack.icons && pack.name == "Dev");
    assert!(!valid_name("-x") && !valid_name("--delete"));
}

#[test]
fn theme_links_stay_within_each_independent_theme_after_resolving_all_hops() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let r = roots(dir.path());
    let pack = dir.path().join("pack");
    theme(&pack, "First", "[Icon Theme]\n", true);
    theme(&pack, "Second", "[Icon Theme]\n", true);
    let first = pack.join("First");
    // `nested/../Second` looks in `First/cursors` until `nested` is resolved.
    fs::create_dir(first.join("cursors/Second")).unwrap();
    fs::write(first.join("cursors/Second/value"), b"local").unwrap();
    fs::write(pack.join("Second/value"), b"sibling").unwrap();
    symlink("..", first.join("cursors/nested")).unwrap();
    let link = first.join("cursors/text");
    for target in ["nested/../Second/value", "missing", "text"] {
        symlink(target, &link).unwrap();
        assert!(
            install(&r, &pack)
                .unwrap_err()
                .contains("unresolved target")
        );
        assert_eq!(fs::read_dir(&r.user).unwrap().count(), 0);
        fs::remove_file(&link).unwrap();
    }
    symlink("nested/cursors/default", &link).unwrap();
    assert_eq!(install(&r, &pack).unwrap(), ["First", "Second"]);
    assert_eq!(
        fs::read(r.user.join("First/cursors/text")).unwrap(),
        xcursor_file()
    );
}

#[test]
fn cursor_and_icon_themes_reach_gnome_gtk_and_the_xcursor_default() {
    let dir = tempfile::tempdir().unwrap();
    let context = crate::system_theme::tests::context(&dir.path().join("config"));
    let r = roots(dir.path());
    fs::create_dir_all(context.config.join("gtk-3.0")).unwrap();
    fs::write(
        context.config.join("gtk-3.0/settings.ini"),
        "[Settings]\ngtk-font-name=Keep 11\ngtk-cursor-theme-name=Old\n",
    )
    .unwrap();
    fs::create_dir_all(r.home.join(".icons/default")).unwrap();
    fs::write(
        r.home.join(".icons/default/index.theme"),
        "[Icon Theme]\nInherits=Old\n",
    )
    .unwrap();
    let targets = apply_cursor_context(&context, &r, "Bibata", 32, |_, _| Ok(false)).unwrap();
    assert!(
        targets
            .iter()
            .any(|t| t.name == "Hyprland" && t.status == ThemeTargetStatus::Unavailable)
    );
    let prefs = read_context(&context).unwrap();
    assert_eq!(
        (prefs.cursor_theme.as_str(), prefs.cursor_size),
        ("Bibata", 32)
    );
    let gtk3 = fs::read_to_string(context.config.join("gtk-3.0/settings.ini")).unwrap();
    assert!(
        gtk3.contains("gtk-font-name=Keep 11") && gtk3.contains("gtk-cursor-theme-name=Bibata")
    );
    assert!(gtk3.contains("gtk-cursor-theme-size=32"));
    // An existing default theme file is updated; none is created beside it.
    assert!(
        fs::read_to_string(r.home.join(".icons/default/index.theme"))
            .unwrap()
            .contains("Inherits=Bibata")
    );
    assert!(!r.user.join("default").exists());
    apply_icons_context(&context, "Papirus").unwrap();
    assert_eq!(read_context(&context).unwrap().icon_theme, "Papirus");
    assert!(
        fs::read_to_string(context.config.join("gtk-4.0/settings.ini"))
            .unwrap()
            .contains("gtk-icon-theme-name=Papirus")
    );
    // A compositor failure leaves everything as it was.
    let before = read_context(&context).unwrap();
    assert!(apply_cursor_context(&context, &r, "Other", 24, |_, _| Err("no".into())).is_err());
    assert_eq!(read_context(&context).unwrap(), before);
}

#[test]
fn archives_install_through_bsdtar() {
    if Command::new("bsdtar").arg("--version").output().is_err() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let r = roots(dir.path());
    let download = dir.path().join("download");
    theme(&download, "Packed", "[Icon Theme]\nName=Packed\n", true);
    let archive = dir.path().join("packed.tar.gz");
    let status = Command::new("bsdtar")
        .args([
            "-czf",
            archive.to_str().unwrap(),
            "-C",
            download.to_str().unwrap(),
            "Packed",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(install(&r, &archive).unwrap(), ["Packed"]);
    assert!(r.user.join("Packed/cursors/default").is_symlink());
    fs::write(dir.path().join("broken.tar.gz"), b"not an archive").unwrap();
    assert!(install(&r, &dir.path().join("broken.tar.gz")).is_err());
}
