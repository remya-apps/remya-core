use super::*;
#[test]
fn automatic_brightness_get_uses_the_published_snapshot() {
    let root = tempfile::tempdir().unwrap();
    let roots = Roots::detect(Some(root.path().into())).unwrap();
    let config = roots.system.join("auto-brightness.toml");
    let state = Mutex::new(State::new(roots));
    let guard = state.lock().unwrap();
    let get = |key: &str| {
        guard
            .requests
            .execute(&state, "Get", &[key.into()])
            .unwrap()
            .unwrap()
    };
    assert_eq!(get("auto-brightness")["enabled"], false);
    assert_eq!(get("auto-brightness.enabled")["value"], false);
    assert_eq!(get("auto-brightness.interval")["value"], "5");
    assert_eq!(get("auto-brightness.output")["value"], json!({}));
    assert_eq!(get("auto-brightness.reset")["value"], Value::Null);
    assert!(!config.exists());
}

#[test]
fn atomic_preferences_preserve_links_permissions_and_reject_malformed_files() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("config");
    let link = root.path().join("link");
    write(
        &target,
        &json!({"version":1,"theme":{"style_variant":"vibrant","theme_mode":"dark"}}),
    )
    .unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();
    write(&link, &json!({"version":1})).unwrap();
    assert!(link.is_symlink());
    assert_eq!(
        fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o640
    );
    fs::write(&target, "bad [").unwrap();
    assert!(load(&target).is_err());
    assert_eq!(fs::read_to_string(&target).unwrap(), "bad [");
}
#[test]
fn gui_desktop_command_resolves_env_wrappers_and_percent_escapes() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("Settings % home");
    fs::create_dir(&dir).unwrap();
    let binary = dir.join("remya_settings");
    fs::write(&binary, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let quoted = gio::glib::shell_quote(binary.to_str().unwrap().replace('%', "%%"));
    let quoted = quoted.to_str().unwrap();
    assert_eq!(
        settings_executable(&format!("/usr/bin/env {quoted} %U")),
        Some(binary.clone())
    );
    assert_eq!(settings_executable(quoted), Some(binary.clone()));
    fs::remove_file(binary).unwrap();
    assert_eq!(settings_executable(quoted), None);
    assert_eq!(settings_executable("'unterminated"), None);
}

#[test]
fn manage_is_explicit_validated_and_returns_the_get_payload() {
    let root = tempfile::tempdir().unwrap();
    let roots = Roots::detect(Some(root.path().into())).unwrap();
    let path = roots.system.join("appimages.toml");
    let mut state = State::new(roots);
    state.execute("Get", &["appimages".into()]).unwrap();
    assert!(!path.exists());
    assert!(
        state
            .execute("Manage", &["unknown".into()])
            .unwrap_err()
            .starts_with("InvalidArgument:")
    );
    let managed = state.execute("Manage", &["appimages".into()]).unwrap();
    assert!(path.is_file());
    assert_eq!(
        managed,
        state.execute("Get", &["appimages".into()]).unwrap()
    );
}

#[test]
fn unlocked_uninstall_preserves_guards_and_clears_them_on_failure() {
    let root = tempfile::tempdir().unwrap();
    let mut state = State::new(Roots::detect(Some(root.path().into())).unwrap());
    let value = json!({"id":"flatpak:user:../bad/stable","token":"test"}).to_string();
    let work = state.prepare_uninstall(&value).unwrap();
    assert!(state.uninstalling);
    assert!(state.prepare_uninstall(&value).is_err());
    for (method, args) in [
        ("Set", vec![updates::CHECK.into(), "check".into()]),
        ("Set", vec!["cleanup.package-cache".into(), "{}".into()]),
        ("Quit", vec![]),
    ] {
        assert!(
            state
                .execute(method, &args)
                .unwrap_err()
                .starts_with("Busy:")
        );
    }
    // The malformed reference fails validation before any package command runs.
    assert!(work().unwrap_err().starts_with("InvalidArgument:"));
    state.uninstalling = false;
    let requests = state.requests.clone();
    let state = Mutex::new(state);
    assert!(
        requests
            .execute(&state, "Set", &[applications::UNINSTALL.into(), value])
            .unwrap()
            .unwrap_err()
            .starts_with("InvalidArgument:")
    );
    assert!(!state.lock().unwrap().uninstalling);
}

#[test]
fn catalog_parity_bounds_and_unknown_operations() {
    let root = tempfile::tempdir().unwrap();
    let mut state = State::new(Roots::detect(Some(root.path().into())).unwrap());
    assert_eq!(
        state.execute("Get", &["page:date-time".into()]).unwrap()["id"],
        "date-time"
    );
    let coverage = &state.execute("Get", &["catalog".into()]).unwrap()["coverage"];
    assert!(coverage["supported"].as_u64().unwrap() > 0);
    assert_eq!(
        coverage["supported"].as_u64().unwrap() + coverage["planned"].as_u64().unwrap(),
        coverage["total"].as_u64().unwrap()
    );
    assert_eq!(
        state.execute("List", &["0".into()]).unwrap()["controls"]
            .as_array()
            .unwrap()
            .len(),
        32
    );
    assert!(
        state
            .execute("List", &["999999".into()])
            .unwrap_err()
            .starts_with("InvalidArgument:")
    );
    assert!(state.requests.is_app_setting("remya-bar.layout"));
    for id in [
        "installed-app:top.remya.bar",
        "font:Family.2",
        "ai.provider/name",
        "sound.volume",
    ] {
        assert!(!state.requests.is_app_setting(id), "{id}");
    }
    assert!(state.execute("Get", &["unknown".into()]).is_err());
}

#[test]
fn child_reaper_reaps_short_lived_processes_and_bounds_concurrency() {
    let short_lived: &'static Mutex<ChildReaper> =
        Box::leak(Box::new(Mutex::new(ChildReaper::new(4))));

    assert!(
        ChildReaper::spawn(
            short_lived,
            &mut Command::new("/nonexistent/remya-test-opener")
        )
        .is_err()
    );
    {
        let mut guard = short_lived.lock().unwrap();
        assert_eq!(guard.reap_finished(), 0);
        assert!(!guard.running);
    }

    for _ in 0..4 {
        ChildReaper::spawn(short_lived, Command::new("/bin/sh").args(["-c", "exit 0"])).unwrap();
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let done = {
            let mut guard = short_lived.lock().unwrap();
            guard.reap_finished() == 0 && !guard.running
        };
        if done {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "reaper did not drain exited children in time"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    let bounded: &'static Mutex<ChildReaper> = Box::leak(Box::new(Mutex::new(ChildReaper::new(2))));
    ChildReaper::spawn(bounded, Command::new("/bin/sleep").arg("5")).unwrap();
    ChildReaper::spawn(bounded, Command::new("/bin/sleep").arg("5")).unwrap();
    let err = ChildReaper::spawn(bounded, Command::new("/bin/sleep").arg("5")).unwrap_err();
    assert!(err.starts_with("Busy:"), "{err}");

    {
        let mut guard = bounded.lock().unwrap();
        guard.kill_all();
    }
    ChildReaper::spawn(bounded, Command::new("/bin/sh").args(["-c", "exit 0"])).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let done = {
            let mut guard = bounded.lock().unwrap();
            guard.reap_finished() == 0 && !guard.running
        };
        if done {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "reaper did not drain recovered child in time"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn code_themes_publish_status_and_highlight_with_the_slot_theme() {
    let root = tempfile::tempdir().unwrap();
    let state = Mutex::new(State::new(Roots::detect(Some(root.path().into())).unwrap()));
    let requests = state.lock().unwrap().requests.clone();
    let call = |method: &str, args: &[&str]| {
        let args: Vec<String> = args.iter().map(|arg| (*arg).into()).collect();
        requests.execute(&state, method, &args).unwrap()
    };
    let value = call("Get", &["code-theme"]).unwrap();
    assert_eq!(
        value["code-theme"],
        json!({"light": "one-light", "dark": "one-dark-pro"})
    );
    assert_eq!(value["status"]["dark"], json!({"state": "ready"}));
    assert_eq!(value["themes"].as_array().unwrap().len(), 8);
    assert_eq!(
        value["themes"][0],
        json!({"id": "catppuccin-latte", "name": "Catppuccin Latte", "variant": "light"})
    );
    assert_eq!(
        call("Get", &["code-theme.dark"]).unwrap()["value"],
        "one-dark-pro"
    );
    for bad in ["http://example.com/t.json", "nord", "https://e.com/a b"] {
        let error = call("Set", &["code-theme.dark", bad]).unwrap_err();
        assert!(error.starts_with("InvalidArgument:"), "{error}");
    }

    let fish = json!({"text": "function greet\n    echo hi\nend", "path": "x.fish", "dark": true});
    let dark = call("Highlight", &[&fish.to_string()]).unwrap();
    assert_eq!(dark["language"], "Fish");
    assert_eq!(dark["theme"]["name"], "One Dark Pro");
    let light = json!({"text": fish["text"], "path": "x.fish"});
    assert_eq!(
        call("Highlight", &[&light.to_string()]).unwrap()["theme"]["name"],
        "One Light"
    );
    assert!(!root.path().join("config/shared/code-theme.toml").exists());
    assert!(!root.path().join("config/data/code-themes").exists());
    let saved = call("Set", &["code-theme.dark", "material"]).unwrap();
    assert_eq!(saved["code-theme"]["dark"], "material");
    let plain = call("Highlight", &[&fish.to_string()]).unwrap();
    assert_eq!(plain["language"], "Fish");
    assert_eq!(plain["theme"], Value::Null);

    // A saved URL theme: the TOML names it and the store holds its file.
    let url = "https://example.com/dark.json";
    remya_code_highlight::Store::new(root.path().join("config/data/code-themes"), remya_display::atomic_write)
        .save(url, br##"{"name":"Dark","colors":{"editor.foreground":"#eeeeee","editor.background":"#111111"}}"##)
        .unwrap();
    fs::write(
        root.path().join("config/shared/code-theme.toml"),
        format!("version = 1\n[code-theme]\ndark = \"{url}\"\n"),
    )
    .unwrap();
    let value = call("Get", &["code-theme"]).unwrap();
    assert_eq!(value["code-theme"]["dark"], url);
    assert_eq!(value["status"]["dark"]["state"], "ready");
    let themed = call("Highlight", &[&fish.to_string()]).unwrap();
    assert_eq!(themed["theme"]["background"], "#111111ff");
    assert_eq!(themed["styles"][0]["fg"], "#eeeeeeff");
    assert_eq!(
        call("Highlight", &[&light.to_string()]).unwrap()["theme"]["name"],
        "One Light"
    );
    assert!(
        call("Highlight", &["{}"])
            .unwrap_err()
            .starts_with("InvalidArgument:")
    );
}
