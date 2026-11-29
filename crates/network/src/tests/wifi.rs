//! Wi-Fi connection, known-network, radio and adapter tests.
use super::*;

#[test]
fn new_network_is_saved_only_after_it_connects() {
    let (fake, mut manager, _root) = setup();
    manager.refresh().unwrap();
    let request = r#"{"ssid":"Cafe","password":"correct-horse"}"#;
    let state = manager.set(WIFI_CONNECT, request).unwrap();
    assert_eq!(state["connecting"], "Cafe");
    assert!(
        !state["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["uuid"] == "new")
    );
    fake.0.lock().unwrap().snapshot.active[0].state = 2;
    manager.refresh().unwrap();
    assert!(calls(&fake).contains(&"save /c/new".to_owned()));
    assert_eq!(manager.state()["connecting"], Value::Null);
    assert!(
        !serde_json::to_string(&manager.state())
            .unwrap()
            .contains("correct-horse")
    );
}

#[test]
fn hidden_network_activates_without_scan_result_and_saves_only_after_connection() {
    let (fake, mut manager, _root) = setup();
    let state = manager
        .set(
            WIFI_CONNECT,
            r#"{"ssid":"Hidden Lab","hidden_security":"wpa2","password":"correct-horse"}"#,
        )
        .unwrap();
    assert_eq!(state["connecting"], "Hidden Lab");
    {
        let mut world = fake.0.lock().unwrap();
        let trial = world
            .snapshot
            .profiles
            .iter()
            .find(|profile| profile.uuid == "new")
            .unwrap();
        assert!(trial.hidden && trial.unsaved);
        world.snapshot.active[0].state = 2;
    }
    manager.refresh().unwrap();
    assert!(calls(&fake).contains(&"save /c/new".to_owned()));
    assert!(
        manager
            .set(WIFI_CONNECT, r#"{"uuid":"home","hidden_security":"open"}"#)
            .is_err()
    );
}

#[test]
fn wrong_password_removes_the_trial_profile_and_asks_again() {
    let (fake, mut manager, _root) = setup();
    manager.refresh().unwrap();
    manager
        .set(
            WIFI_CONNECT,
            r#"{"ssid":"Cafe","password":"wrong-password"}"#,
        )
        .unwrap();
    manager.device_failed("/d/wlan0", 7);
    fake.0.lock().unwrap().snapshot.active.clear();
    manager.refresh().unwrap();
    assert!(calls(&fake).contains(&"forget /c/new".to_owned()));
    let state = manager.state();
    assert_eq!(state["failure"]["needs_password"], true);
    assert_eq!(state["failure"]["ssid"], "Cafe");
    assert!(!state.to_string().contains("wrong-password"));
}

#[test]
fn known_network_activates_its_profile_and_password_updates_it() {
    let (fake, mut manager, _root) = setup();
    manager.refresh().unwrap();
    manager.set(WIFI_CONNECT, r#"{"ssid":"Home"}"#).unwrap();
    assert!(calls(&fake).contains(&"activate /c/home /d/wlan0".to_owned()));
    fake.0.lock().unwrap().snapshot.active.clear();
    manager.device_failed("/d/wlan0", 7);
    manager.refresh().unwrap();
    let failure = manager.state()["failure"].clone();
    assert_eq!(failure["uuid"], "home");
    assert_eq!(failure["needs_password"], true);
    assert!(!calls(&fake).contains(&"forget /c/home".to_owned()));
    manager
        .set(WIFI_CONNECT, r#"{"uuid":"home","password":"new-password"}"#)
        .unwrap();
    assert!(
        calls(&fake)
            .iter()
            .any(|c| c.starts_with("update /c/home Password"))
    );
    assert_eq!(manager.state()["failure"], Value::Null);
}

#[test]
fn enterprise_and_wep_cannot_be_created_and_passwords_are_validated() {
    let (fake, mut manager, _root) = setup();
    manager.refresh().unwrap();
    for ssid in ["Corp", "Old"] {
        let request = format!(r#"{{"ssid":"{ssid}","password":"long-enough"}}"#);
        assert!(
            manager
                .set(WIFI_CONNECT, &request)
                .unwrap_err()
                .starts_with("Unavailable:")
        );
    }
    for request in [
        r#"{"ssid":"Cafe"}"#,
        r#"{"ssid":"Cafe","password":"short"}"#,
        r#"{"ssid":"Open","password":"not-needed"}"#,
        r#"{"ssid":"Missing","password":"long-enough"}"#,
        r#"{"ssid":"Cafe","uuid":"home"}"#,
        r#"not json with secret-text"#,
    ] {
        let error = manager.set(WIFI_CONNECT, request).unwrap_err();
        assert!(error.starts_with("InvalidArgument:"), "{error}");
        assert!(!error.contains("secret-text"));
    }
    assert!(calls(&fake).is_empty());
}

#[test]
fn add_network_rejects_duplicates_and_saves_without_activating() {
    let (fake, mut manager, _root) = setup();
    manager.refresh().unwrap();
    assert!(
        manager
            .set(ADD, r#"{"ssid":"Home","security":"open"}"#)
            .is_err()
    );
    assert!(
        manager
            .set(ADD, r#"{"ssid":"Corp","security":"enterprise"}"#)
            .unwrap_err()
            .starts_with("Unavailable:")
    );
    manager
        .set(
            ADD,
            r#"{"ssid":"Lab","security":"wpa2","password":"long-enough","hidden":true}"#,
        )
        .unwrap();
    assert_eq!(calls(&fake), vec!["add Lab"]);
}

#[test]
fn radio_verifies_readback_and_respects_hardware_and_permissions() {
    let (fake, mut manager, _root) = setup();
    manager.refresh().unwrap();
    assert_eq!(
        manager.set(WIFI_ENABLED, "false").unwrap()["wifi_enabled"],
        false
    );
    assert!(manager.set(WIFI_ENABLED, "maybe").is_err());
    fake.0.lock().unwrap().reject = true;
    let state = manager.set(WIFI_ENABLED, "true").unwrap_err();
    assert_eq!(state, "rejected");
    fake.0.lock().unwrap().reject = false;
    fake.0.lock().unwrap().snapshot.wifi_hardware_enabled = false;
    assert!(
        manager
            .set(WIFI_ENABLED, "true")
            .unwrap_err()
            .contains("hardware")
    );
    {
        let mut world = fake.0.lock().unwrap();
        world.snapshot.wifi_hardware_enabled = true;
        world
            .snapshot
            .permissions
            .insert(format!("{PERMISSION}enable-disable-wifi"), "no".into());
    }
    assert!(
        manager
            .set(WIFI_ENABLED, "true")
            .unwrap_err()
            .contains("not allowed")
    );
}

#[test]
fn adapter_selection_scopes_operations_and_absence_is_reported() {
    let (fake, mut manager, _root) = setup();
    fake.0
        .lock()
        .unwrap()
        .snapshot
        .devices
        .push(adapter("wlan1", vec![]));
    manager.refresh().unwrap();
    assert_eq!(manager.state()["adapter"], "wlan0");
    assert!(manager.set(WIFI_ADAPTER, "eth9").is_err());
    manager.set(WIFI_ADAPTER, "wlan1").unwrap();
    manager.set(WIFI_REFRESH, "scan").unwrap();
    assert!(calls(&fake).contains(&"scan /d/wlan1".to_owned()));
    fake.0.lock().unwrap().snapshot.devices.clear();
    assert!(
        manager
            .set(WIFI_REFRESH, "scan")
            .unwrap_err()
            .contains("No Wi-Fi adapter")
    );
}

#[test]
fn sign_in_opens_only_a_portal_web_address() {
    let (fake, mut manager, _root) = setup();
    manager.refresh().unwrap();
    assert!(manager.set(SIGN_IN, "open").is_err());
    {
        let mut world = fake.0.lock().unwrap();
        world.snapshot.connectivity = "portal".into();
        world.snapshot.check_uri = Some("file:///etc/passwd".into());
    }
    assert!(manager.set(SIGN_IN, "open").is_err());
    fake.0.lock().unwrap().snapshot.check_uri = Some("http://check.example/".into());
    manager.set(SIGN_IN, "open").unwrap();
    assert_eq!(calls(&fake), vec!["open http://check.example/"]);
}

#[test]
fn forget_verifies_removal_and_read_only_profiles_refuse_changes() {
    let (fake, mut manager, _root) = setup();
    manager.refresh().unwrap();
    fake.0.lock().unwrap().snapshot.profiles[0].read_only = true;
    assert!(
        manager
            .set(FORGET, "home")
            .unwrap_err()
            .contains("read-only")
    );
    fake.0.lock().unwrap().snapshot.profiles[0].read_only = false;
    manager.set(FORGET, "home").unwrap();
    assert!(calls(&fake).contains(&"forget /c/home".to_owned()));
    assert!(manager.set(FORGET, "home").is_err());
}
