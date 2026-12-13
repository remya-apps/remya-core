use super::*;

#[test]
fn existing_and_new_options_adopt_the_live_value() {
    let mut s = setup();
    s.input.manage().unwrap();
    let path = &s.input.saved_path;
    let mut saved: Saved = toml::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    saved.options.remove("mouse.pointer-speed");
    saved
        .options
        .insert("mouse.natural-scroll".into(), json!(true));
    fs::write(path, toml::to_string(&saved).unwrap()).unwrap();
    s.input.refresh().unwrap();
    let state = s.input.state();
    assert_eq!(state["saved"]["mouse.pointer-speed"], json!(0.1));
    assert_eq!(state["saved"]["mouse.natural-scroll"], false);
    assert_eq!(state["conflict"], false);
    let persisted: Saved =
        toml::from_str(&fs::read_to_string(&s.input.saved_path).unwrap()).unwrap();
    assert_eq!(persisted.options["mouse.pointer-speed"], json!(0.1));
    assert_eq!(persisted.options["mouse.natural-scroll"], false);
}

#[test]
fn managed_refresh_adopts_only_exact_live_preferences() {
    let mut s = setup();
    s.input.set("mouse.pointer-speed", "0.5").unwrap();
    let owned = fs::read(s.input.file_path()).unwrap();
    let main = fs::read(s.input.main_path()).unwrap();
    {
        let mut world = s.world.0.lock().unwrap();
        world.options.insert("input:sensitivity", json!(-0.4));
        world.options.insert("input:follow_mouse", json!(44));
    }

    s.input.refresh().unwrap();
    let state = s.input.state();
    assert_eq!(state["saved"]["mouse.pointer-speed"], json!(-0.4));
    assert_eq!(state["saved"]["mouse.focus-follows"], 0);
    assert_eq!(state["conflicts"], json!(["mouse.focus-follows"]));
    assert_eq!(fs::read(s.input.file_path()).unwrap(), owned);
    assert_eq!(fs::read(s.input.main_path()).unwrap(), main);
    assert_eq!(s.world.0.lock().unwrap().reloads, 0);
}

#[test]
fn managed_refresh_retains_the_snapshot_when_persistence_fails() {
    use std::os::unix::fs::PermissionsExt;

    let mut s = setup();
    s.input.manage().unwrap();
    let path = s.input.saved_path.clone();
    let saved = fs::read(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
    s.world
        .0
        .lock()
        .unwrap()
        .options
        .insert("input:sensitivity", json!(-0.4));

    assert!(s.input.refresh().unwrap_err().contains("read-only"));
    let state = s.input.state();
    assert_eq!(state["saved"]["mouse.pointer-speed"], json!(0.1));
    assert_eq!(state["system"]["mouse.pointer-speed"], json!(-0.4));
    assert_eq!(fs::read(&path).unwrap(), saved);
    assert!(!s.input.file_path().exists());

    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    s.input.refresh().unwrap();
    assert_eq!(s.input.state()["saved"]["mouse.pointer-speed"], json!(-0.4));
    assert_eq!(s.input.state()["error"], Value::Null);
}

#[test]
fn explicit_resolve_settings_can_restore_a_difference_before_adoption() {
    let mut s = setup();
    s.input.manage().unwrap();
    s.world
        .0
        .lock()
        .unwrap()
        .options
        .insert("input:sensitivity", json!(-0.4));
    let state = s.input.resolve("settings").unwrap();
    assert_eq!(state["system"]["mouse.pointer-speed"], json!(0.1));
    assert_eq!(state["conflict"], false);
}
