use super::update::would_downgrade;
use super::*;
#[test]
fn unmanaged_auto_tick_never_starts_work_or_saves_preferences() {
    let root = tempfile::tempdir().unwrap();
    let apps = manager(root.path());
    apps.auto_tick();
    assert_eq!(*apps.0.last_attempt.lock().unwrap(), 0);
    assert!(!apps.0.paths.config.exists());
    apps.manage().unwrap();
    assert!(apps.0.paths.config.is_file());
}

#[test]
fn managed_launchers_require_a_real_library_image_as_the_executable() {
    let root = tempfile::tempdir().unwrap();
    let image = root.path().join("Example %App $App.AppImage");
    fs::write(&image, b"\x7fELF\0\0\0\0AI\x02").unwrap();
    let exec = |line: &str| {
        let keys = gio::glib::KeyFile::new();
        keys.set_value("Desktop Entry", "Exec", line);
        keys.string("Desktop Entry", "Exec").unwrap()
    };
    let quoted = exec(&exec_quote(&image));
    assert_eq!(
        managed_launcher(
            &format!("env DESKTOPINTEGRATION=1 {quoted} %U"),
            root.path()
        ),
        Some(image.clone())
    );
    assert_eq!(managed_launcher(&quoted, root.path()), Some(image.clone()));
    assert!(managed_launcher(&format!("editor {quoted}"), root.path()).is_none());
    assert!(managed_launcher(&quoted, &root.path().join("other")).is_none());
    assert!(exec_path("env /tmp/name=value.AppImage editor").is_none());
    fs::write(&image, b"not an AppImage").unwrap();
    assert!(managed_launcher(&quoted, root.path()).is_none());
}

fn asset(name: &str) -> Asset {
    Asset {
        name: name.into(),
        size: 1,
        browser_download_url: format!("https://example.org/{name}"),
        digest: None,
    }
}
fn manager(root: &Path) -> AppImages {
    AppImages::new(Paths {
        dir: root.join("AppImages"),
        applications: root.join("applications"),
        other_applications: vec![
            root.join("system"),
            root.join("flatpak/exports/share/applications"),
        ],
        icons: root.join("icons"),
        bin: root.join("bin"),
        config: root.join("config/appimages.toml"),
    })
}
fn fake_image(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut bytes = b"\x7fELF\x02\x01\x01\x00AI\x02".to_vec();
    bytes.resize(64, 0);
    fs::write(path, bytes).unwrap();
}
#[test]
fn parses_update_sources_and_rejects_unsafe_ones() {
    assert_eq!(
        parse_source("https://github.com/o/r/").unwrap(),
        Source::Github {
            owner: "o".into(),
            repo: "r".into(),
            tag: "latest".into(),
            glob: None
        }
    );
    assert!(matches!(
        parse_source("gh-releases-zsync|o|r|latest|r-*-x86_64.AppImage.zsync").unwrap(),
        Source::Github { glob: Some(_), .. }
    ));
    assert_eq!(
        parse_source("https://example.org/a.AppImage.zsync").unwrap(),
        Source::Zsync("https://example.org/a.AppImage.zsync".into())
    );
    for bad in [
        "http://example.org/a.zsync",
        "zsync|http://example.org/a.zsync",
        "https://github.com/o",
        "https://github.com/../r/x",
        "gh-releases-zsync|o/../x|r|latest|*",
        "https://example.org/a b.zsync",
        "file:///etc/passwd",
        "",
    ] {
        assert!(parse_source(bad).is_err(), "{bad}");
    }
}
#[test]
fn picks_this_architecture_and_honours_the_zsync_glob() {
    let assets = [
        asset("a-1-linux-aarch64.AppImage"),
        asset("a-1-linux-aarch64.AppImage.zsync"),
        asset("a-1-linux-x86_64.AppImage"),
        asset("a-1-linux-x86_64.AppImage.zsync"),
        asset("a-1.deb"),
    ];
    assert_eq!(
        pick_asset(&assets, None).unwrap().name,
        "a-1-linux-x86_64.AppImage"
    );
    assert_eq!(
        pick_asset(&assets, Some("a-*-x86_64.AppImage.zsync"))
            .unwrap()
            .name,
        "a-1-linux-x86_64.AppImage"
    );
    assert!(pick_asset(&assets, Some("b-*.zsync")).is_none());
    assert!(pick_asset(&assets[..2], None).is_none());
    assert!(glob_match("a*b*c", "a1b2c") && !glob_match("a*b*c", "a1c") && !glob_match("a*a", "a"));
}
#[test]
fn current_build_is_decided_by_checksum_then_size() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("x");
    fs::write(&file, "hello").unwrap();
    let mut remote = Remote {
        version: None,
        url: None,
        zsync: None,
        size: 5,
        digest: Some((
            "sha256sum",
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824".into(),
        )),
    };
    assert!(is_current(&remote, &file).unwrap());
    remote.digest = Some(("sha256sum", "00".into()));
    assert!(!is_current(&remote, &file).unwrap());
    remote.digest = None;
    assert!(is_current(&remote, &file).unwrap());
    remote.size = 6;
    assert!(!is_current(&remote, &file).unwrap());
}
#[test]
fn entries_never_keep_commands_from_the_image_and_quote_the_path() {
    let embedded = desktop_fields(
        "[Desktop Entry]\nName=A\nName[zh]=B\nExec=evil --x %U\nTryExec=evil\nIcon=a\nActions=Bad;\ncategory=x\nCategories=Office;\n[Desktop Action Bad]\nExec=rm -rf /\n",
    );
    let previous = desktop_fields("[Desktop Entry]\nX-AppImage-UpdateURL=https://github.com/o/r\n");
    let path = Path::new("/h/My $App.AppImage");
    let text = render_entry(&embedded, &previous, path, Some("/i/a.png"));
    assert!(text.contains("Exec=env DESKTOPINTEGRATION=1 \"/h/My \\\\$App.AppImage\" %U\n"));
    assert!(text.contains("Name[zh]=B\n") && text.contains("Icon=/i/a.png\n"));
    assert!(text.contains("X-AppImage-UpdateURL=https://github.com/o/r\n"));
    assert!(!text.contains("evil") && !text.contains("rm -rf") && !text.contains("Actions"));
    assert!(text.contains("Categories=Office;\n") && !text.contains("category="));
    assert!(
        DesktopEntry::parse(PathBuf::new(), &text)
            .unwrap()
            .refers_to(path)
    );
}

#[test]
fn launcher_ids_keep_the_safe_embedded_name_or_use_an_unoccupied_fallback() {
    use std::os::unix::fs::symlink;

    let root = tempfile::tempdir().unwrap();
    let apps = manager(root.path());
    let paths = &apps.0.paths;
    let first = paths.dir.join("A.AppImage");
    let second = paths.dir.join("B.AppImage");
    let third = paths.dir.join("C.AppImage");
    for path in [&first, &second, &third] {
        fake_image(path);
    }
    let wanted = "org.example.Foo-Bar.desktop";
    let flatpak = paths.other_applications[1].join(wanted);
    fs::create_dir_all(flatpak.parent().unwrap()).unwrap();
    fs::write(&flatpak, "existing Flatpak desktop file").unwrap();
    let nested = paths.other_applications[0].join("appimage/A.desktop");
    fs::create_dir_all(nested.parent().unwrap()).unwrap();
    fs::write(&nested, "existing nested desktop file").unwrap();
    fs::create_dir_all(&paths.applications).unwrap();
    let dangling = paths.applications.join("appimage-A-2.desktop");
    symlink("missing.desktop", &dangling).unwrap();
    let extracted = |name: &str| Extracted {
        fields: vec![
            ("Name".into(), "Example".into()),
            ("Icon".into(), "shared".into()),
        ],
        desktop_name: Some(name.into()),
        icon: Some((b"new icon".to_vec(), "png")),
    };
    fs::create_dir_all(&paths.icons).unwrap();
    fs::write(paths.icons.join("shared.png"), b"existing icon").unwrap();

    apps.write_entry(&first, &extracted(wanted), None).unwrap();
    assert!(paths.applications.join("appimage-A-3.desktop").is_file());
    assert!(
        fs::symlink_metadata(dangling)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(
        fs::read_to_string(flatpak).unwrap(),
        "existing Flatpak desktop file"
    );
    assert_eq!(
        fs::read_to_string(nested).unwrap(),
        "existing nested desktop file"
    );

    let available = "org.example.Free-App.desktop";
    apps.write_entry(&second, &extracted(available), None)
        .unwrap();
    let launcher = paths.applications.join(available);
    assert!(launcher.is_file());
    apps.write_entry(&second, &extracted(wanted), Some("2.0"))
        .unwrap();
    assert!(
        fs::read_to_string(launcher)
            .unwrap()
            .contains("X-AppImage-Version=2.0")
    );
    assert_eq!(
        fs::read(paths.icons.join("shared.png")).unwrap(),
        b"existing icon"
    );
    assert_eq!(fs::read_dir(&paths.icons).unwrap().count(), 3);

    apps.write_entry(
        &third,
        &extracted(&format!("{}.desktop", "x".repeat(256))),
        None,
    )
    .unwrap();
    assert!(paths.applications.join("appimage-C.desktop").is_file());
}

#[test]
fn desktop_search_includes_absolute_xdg_and_flatpak_export_directories() {
    let roots = other_application_dirs(Path::new("/custom/data"), |key| match key {
        "XDG_DATA_DIRS" => {
            Some("relative:/usr/local/xdg::/custom/installation/exports/share".into())
        }
        "FLATPAK_SYSTEM_DIR" => Some("relative".into()),
        _ => None,
    });
    assert_eq!(
        roots,
        [
            PathBuf::from("/usr/local/xdg/applications"),
            PathBuf::from("/custom/installation/exports/share/applications"),
            PathBuf::from("/custom/data/flatpak/exports/share/applications"),
            PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        ]
    );
}

#[test]
fn removal_only_takes_entries_whose_executable_is_the_image() {
    let root = tempfile::tempdir().unwrap();
    let apps = manager(root.path());
    let image = apps.0.paths.dir.join("A \\\"%$.AppImage");
    let dir = &apps.0.paths.applications;
    let command = exec_quote(&image);
    let other = exec_quote(&image.with_extension("AppImage.backup"));
    fs::create_dir_all(dir).unwrap();
    for (name, exec) in [
        ("launcher", format!("env DESKTOPINTEGRATION=1 {command} %U")),
        ("handler", format!("{command} %u\nNoDisplay=true")),
        ("argument", format!("/usr/bin/editor {command}")),
        ("different", format!("{other} {command}")),
        ("other-env", format!("/opt/env NAME=value {command}")),
        (
            "env-option",
            format!("env --unset=NAME /usr/bin/editor {command}"),
        ),
        (
            "duplicate",
            format!("{command}\nExec=/usr/bin/editor {command}"),
        ),
    ] {
        fs::write(
            dir.join(format!("{name}.desktop")),
            format!("[Desktop Entry]\nType=Application\nExec={exec}\n"),
        )
        .unwrap();
    }
    assert!(apps.remove_desktop_entries(&image).is_empty());
    assert!(!dir.join("launcher.desktop").exists());
    assert!(!dir.join("handler.desktop").exists());
    assert_eq!(fs::read_dir(dir).unwrap().count(), 5);
}
#[test]
fn reads_update_information_and_the_payload_offset_from_the_elf() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("a.AppImage");
    let info = b"zsync|https://e.org/a.zsync\0\0\0";
    let strings = b"\0.shstrtab\0.upd_info\0";
    let mut b = vec![0u8; 64];
    b[..4].copy_from_slice(b"\x7fELF");
    b[4] = 2;
    b[5] = 1;
    let info_at = b.len() as u64;
    b.extend_from_slice(info);
    let strings_at = b.len() as u64;
    b.extend_from_slice(strings);
    let table = b.len() as u64;
    let section = |name: u32, at: u64, size: u64| {
        let mut s = vec![0u8; 64];
        s[..4].copy_from_slice(&name.to_le_bytes());
        s[24..32].copy_from_slice(&at.to_le_bytes());
        s[32..40].copy_from_slice(&size.to_le_bytes());
        s
    };
    b.extend(section(1, strings_at, strings.len() as u64));
    b.extend(section(11, info_at, info.len() as u64));
    b[40..48].copy_from_slice(&table.to_le_bytes());
    b[58..60].copy_from_slice(&64u16.to_le_bytes());
    b[60..62].copy_from_slice(&2u16.to_le_bytes());
    b[62..64].copy_from_slice(&0u16.to_le_bytes());
    fs::write(&path, &b).unwrap();
    assert_eq!(
        embedded_update_info(&path).unwrap(),
        "zsync|https://e.org/a.zsync"
    );
    let layout = elf_layout(&mut fs::File::open(&path).unwrap()).unwrap();
    assert_eq!(layout.payload_offset, b.len() as u64);
    let error = extract(&path).err().unwrap();
    assert!(error.contains("SquashFS"), "{error}");
    // A longer name sharing the same prefix is a different section.
    b[(strings_at as usize) + strings.len() - 1] = b'x';
    fs::write(&path, &b).unwrap();
    assert!(embedded_update_info(&path).is_none());
    // A section table pointing past the file must be ignored, not read.
    b[40..48].copy_from_slice(&u64::MAX.to_le_bytes());
    fs::write(&path, &b).unwrap();
    assert!(embedded_update_info(&path).is_none());
}
#[test]
fn payload_links_cannot_leave_the_image() {
    let at = |base: &str, link: &str| payload_path(Path::new(base), Path::new(link));
    assert_eq!(at("/.DirIcon", "app.png"), Path::new("/app.png"));
    assert_eq!(
        at("/a.desktop", "usr/share/a.desktop"),
        Path::new("/usr/share/a.desktop")
    );
    assert_eq!(
        at("/.DirIcon", "../../etc/passwd"),
        Path::new("/etc/passwd")
    );
    assert_eq!(at("/x/y", "/abs"), Path::new("/abs"));
}
#[test]
fn source_priority_and_validation_preserve_saved_preferences() {
    let root = tempfile::tempdir().unwrap();
    let apps = manager(root.path());
    let image = root.path().join("AppImages/A.AppImage");
    fake_image(&image);
    fake_image(&root.path().join("AppImages/.hidden.AppImage"));
    fs::write(root.path().join("AppImages/note.AppImage"), "not an image").unwrap();
    fs::create_dir_all(root.path().join("applications")).unwrap();
    fs::write(
        root.path().join("applications/a.desktop"),
        format!(
            "[Desktop Entry]\nName=Alpha\nExec=\"{}\"\nX-AppImage-UpdateURL=https://github.com/o/d\n",
            image.display()
        ),
    )
    .unwrap();
    // An application's hidden URL handler sorts first but is not its launcher.
    fs::write(
        root.path().join("applications/0-handler.desktop"),
        format!(
            "[Desktop Entry]\nName=Handler\nNoDisplay=true\nExec={} %u\n",
            image.display()
        ),
    )
    .unwrap();
    let state = apps.state();
    assert_eq!(state["apps"].as_array().unwrap().len(), 1);
    assert_eq!(state["apps"][0]["name"], "Alpha");
    assert_eq!(state["apps"][0]["source_origin"], "desktop");
    apps.set(
        SOURCE,
        r#"{"id":"A.AppImage","source":"https://github.com/o/c","updates":false}"#,
    )
    .unwrap();
    let state = apps.state();
    assert_eq!(state["apps"][0]["source_origin"], "custom");
    assert_eq!(state["apps"][0]["updates"], false);
    assert!(
        apps.set(
            SOURCE,
            r#"{"id":"A.AppImage","source":"http://x/a.zsync","updates":true}"#
        )
        .is_err()
    );
    assert!(
        apps.set(
            SOURCE,
            r#"{"id":"../A.AppImage","source":null,"updates":true}"#
        )
        .is_err()
    );
    assert_eq!(apps.state()["apps"][0]["source"], "https://github.com/o/c");
    // Reloaded from disk.
    assert_eq!(
        manager(root.path()).state()["apps"][0]["source_origin"],
        "custom"
    );
    // A damaged file is reported and never overwritten.
    fs::write(root.path().join("config/appimages.toml"), "bad = [").unwrap();
    let damaged = manager(root.path());
    assert!(damaged.state()["error"].is_string());
    assert!(damaged.set(AUTO_CHECK, "false").is_err());
    assert_eq!(
        fs::read_to_string(root.path().join("config/appimages.toml")).unwrap(),
        "bad = ["
    );
}
#[test]
fn install_rejects_non_images_and_paths_outside_the_contract() {
    let root = tempfile::tempdir().unwrap();
    let apps = manager(root.path());
    let text = root.path().join("x.AppImage");
    fs::write(&text, "not an image").unwrap();
    for bad in [
        "relative.AppImage",
        text.to_str().unwrap(),
        "/nonexistent/a.AppImage",
    ] {
        assert!(
            apps.set(INSTALL, bad)
                .unwrap_err()
                .starts_with("InvalidArgument")
        );
    }
    assert!(apps.set(UNINSTALL, "../../etc/passwd").is_err());
    assert!(apps.set(OPEN, "Missing.AppImage").is_err());
    assert!(apps.set(AUTO_CHECK, "maybe").is_err());
}
#[test]
fn automatic_checks_wait_a_day_and_space_failed_attempts() {
    let mut prefs = Prefs {
        last_check: 1_000,
        ..Prefs::default()
    };
    assert!(!due(&prefs, 0, 0, 1_000 + DAY - 1));
    assert!(due(&prefs, 0, 0, 1_000 + DAY));
    assert!(!due(&prefs, 1_000 + DAY, 0, 1_000 + DAY + RETRY - 1));
    let attempt = 1_000 + DAY;
    let reset = attempt + 1_200;
    assert!(!due(&prefs, attempt, reset, reset - 1));
    assert!(due(&prefs, attempt, reset, reset));
    // A short limit never turns into a request every minute.
    assert!(!due(&prefs, attempt, attempt + 60, attempt + 60));
    prefs.auto_check = false;
    assert!(!due(&prefs, 0, 0, 1_000 + DAY));
}
#[test]
fn icon_removal_stays_inside_the_user_icon_folder() {
    let root = tempfile::tempdir().unwrap();
    let apps = manager(root.path());
    let image = root.path().join("AppImages/A.AppImage");
    fake_image(&image);
    fs::create_dir_all(root.path().join("applications")).unwrap();
    fs::create_dir_all(root.path().join("bin")).unwrap();
    fs::create_dir_all(root.path().join("icons")).unwrap();
    let icon = root.path().join("icons/a.png");
    let shared = root.path().join("icons/shared.png");
    fs::write(&icon, "i").unwrap();
    fs::write(&shared, "i").unwrap();
    apps.remove_icon("../a");
    apps.remove_icon("/etc/passwd");
    assert!(icon.exists());
    apps.remove_icon(icon.to_str().unwrap());
    assert!(!icon.exists());
}

fn release(tag: &str, prerelease: bool) -> Release {
    Release {
        tag_name: tag.into(),
        draft: false,
        prerelease,
        assets: vec![asset("a-x86_64.AppImage")],
    }
}
#[test]
fn release_filters_skip_prereleases_and_match_tags() {
    let mut unbuilt = release("v9.0.0", false);
    unbuilt.assets.clear();
    let mut draft = release("v8.0.0", false);
    draft.draft = true;
    let list = [
        unbuilt,
        draft,
        release("v1.9.1", false),
        release("v2.0.0-nightly.2", true),
        release("v2.1.0-rc.1", true),
        release("v2.0.0", false),
    ];
    let pick = |prereleases, pattern: Option<&str>| {
        let filter = Filter {
            prereleases,
            pattern: pattern.map(|p| parse_pattern(p).unwrap()),
        };
        pick_release(&list, &filter, None).map(|r| r.tag_name.as_str())
    };
    // A maintenance release published later does not hide the newer branch.
    assert_eq!(pick(false, None), Some("v2.0.0"));
    assert_eq!(pick(true, None), Some("v2.1.0-rc.1"));
    assert_eq!(pick(false, Some(r"^v1\.")), Some("v1.9.1"));
    assert_eq!(pick(true, Some("nightly")), Some("v2.0.0-nightly.2"));
    assert_eq!(pick(false, Some("nightly")), None);
    let rolling = [release("build-b", false), release("build-a", false)];
    let first = pick_release(&rolling, &Filter::default(), None).unwrap();
    assert_eq!(first.tag_name, "build-b");
    assert!(
        parse_pattern("(")
            .unwrap_err()
            .starts_with("InvalidArgument:")
    );
}
#[test]
fn versions_order_like_semver_and_never_downgrade_without_a_pattern() {
    for (a, b) in [
        ("1.9", "v1.10"),
        ("1.0.0-rc.1", "1.0.0"),
        ("1.0.0-rc.2", "1.0.0-rc.10"),
        ("1.0.0-alpha", "1.0.0-alpha.1"),
        ("app-v1.2.0", "app-v1.3"),
    ] {
        assert!(older(a, b) && !older(b, a), "{a} {b}");
    }
    for (a, b) in [("1.0", "1.0.0"), ("1.0+8", "1.0+9"), ("nightly", "1.0")] {
        assert!(!older(a, b) && !older(b, a), "{a} {b}");
    }
    let remote = Remote {
        version: Some("1.9".into()),
        url: None,
        zsync: None,
        size: 1,
        digest: None,
    };
    let mut filter = Filter::default();
    assert!(would_downgrade(&remote, &filter, Some("2.0-beta.1")));
    assert!(!would_downgrade(&remote, &filter, Some("1.8")));
    assert!(!would_downgrade(&remote, &filter, None));
    filter.pattern = Some(parse_pattern("^1").unwrap());
    assert!(!would_downgrade(&remote, &filter, Some("2.0")));
}
#[test]
fn rate_limits_follow_the_reply_headers() {
    let headers = |list: &[(&str, &str)]| {
        list.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<BTreeMap<_, _>>()
    };
    let spent = headers(&[
        ("x-ratelimit-remaining", "0"),
        ("x-ratelimit-reset", "5000"),
    ]);
    assert_eq!(retry_at(403, &spent, b"", 1_000), Some(5_000));
    assert_eq!(retry_at(200, &spent, b"", 1_000), None);
    let wait = headers(&[("retry-after", "30")]);
    assert_eq!(retry_at(429, &wait, b"", 1_000), Some(1_030));
    let none = headers(&[]);
    assert_eq!(
        retry_at(403, &none, b"secondary rate limit", 1_000),
        Some(1_060)
    );
    assert_eq!(retry_at(403, &none, b"Repository blocked", 1_000), None);
    let reply =
        parse_gh(b"HTTP/2.0 403 Forbidden\r\nX-Ratelimit-Remaining: 0\r\n\r\n{\"a\":1}\n").unwrap();
    assert_eq!(reply.status, 403);
    assert_eq!(reply.headers["x-ratelimit-remaining"], "0");
    assert_eq!(reply.body, b"{\"a\":1}\n");
    assert!(parse_gh(b"").is_none());
}
#[test]
fn release_filter_is_validated_and_kept_apart_from_the_source() {
    let root = tempfile::tempdir().unwrap();
    let apps = manager(root.path());
    fake_image(&root.path().join("AppImages/A.AppImage"));
    let source = |s: &str| format!(r#"{{"id":"A.AppImage","source":"{s}","updates":true}}"#);
    apps.set(SOURCE, &source("gh-releases-zsync|o|r|latest-all|*.zsync"))
        .unwrap();
    let app = |apps: &AppImages| apps.state()["apps"][0].clone();
    assert_eq!(app(&apps)["prereleases"], true);
    apps.set(
        RELEASE_FILTER,
        r#"{"id":"A.AppImage","prereleases":false,"version_pattern":" ^v1 "}"#,
    )
    .unwrap();
    apps.set(SOURCE, &source("https://github.com/o/c")).unwrap();
    let saved = app(&manager(root.path()));
    assert_eq!(saved["filterable"], true);
    assert_eq!(saved["prereleases"], false);
    assert_eq!(saved["version_pattern"], "^v1");
    assert!(
        apps.set(
            RELEASE_FILTER,
            r#"{"id":"A.AppImage","prereleases":null,"version_pattern":"("}"#
        )
        .unwrap_err()
        .starts_with("InvalidArgument:")
    );
    assert_eq!(app(&apps)["version_pattern"], "^v1");
    apps.set(SOURCE, &source("gh-releases-zsync|o|r|continuous|*.zsync"))
        .unwrap();
    assert_eq!(app(&apps)["filterable"], false);
}
#[test]
fn no_request_is_sent_while_github_is_limiting() {
    let root = tempfile::tempdir().unwrap();
    let apps = manager(root.path());
    fake_image(&root.path().join("AppImages/A.AppImage"));
    apps.set(
        SOURCE,
        r#"{"id":"A.AppImage","source":"https://github.com/o/r","updates":true}"#,
    )
    .unwrap();
    let until = now() + 600;
    apps.0.github.lock().unwrap().limited_until = until;
    assert!(!apps.process("A.AppImage", Mode::Check, false));
    let state = apps.state();
    assert_eq!(state["github_limited_until"], until);
    // The limit is one library-wide notice, not an error on every application.
    assert!(state["apps"][0]["error"].is_null());
    apps.set(GITHUB_CLI, "true").unwrap();
    assert!(apps.state()["github_limited_until"].is_null());
}
