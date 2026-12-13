//! Ethernet, IP, connectivity check, hotspot and VPN tests.
use super::*;

fn ethernet(fake: &Fake) {
    let mut world = fake.0.lock().unwrap();
    let mut wired = profile("wired", "Wired connection 1", Security::Open);
    wired.kind = "ethernet".into();
    wired.raw.clear();
    wired.ssid.clear();
    world.snapshot.profiles.push(wired);
    let mut device = adapter("eno1", vec![]);
    device.kind = "ethernet".into();
    device.state = "connected".into();
    device.uuid = Some("wired".into());
    world.snapshot.devices.push(device);
    world.snapshot.active.push(Active {
        path: "/a/wired".into(),
        uuid: "wired".into(),
        name: "Wired connection 1".into(),
        kind: "802-3-ethernet".into(),
        state: 2,
    });
}

fn manual_ip() -> String {
    json!({"uuid":"wired","value":{"ipv4":"manual","addresses":["192.168.1.20/24"],
        "gateway":"192.168.1.1","auto_dns":false,"dns":["1.1.1.1","2606:4700:4700::1111"],
        "ipv6":"disabled","dns_over_tls":"default"}})
    .to_string()
}

#[test]
fn ip_settings_validate_save_and_reapply_to_the_connected_device() {
    let (fake, mut manager, root) = setup();
    ethernet(&fake);
    manager.refresh().unwrap();
    for bad in [
        json!({"ipv4":"manual","addresses":[],"gateway":"","auto_dns":true,"dns":[],"ipv6":"auto","dns_over_tls":"default"}),
        json!({"ipv4":"auto","addresses":["10.0.0.1/33"],"gateway":"","auto_dns":true,"dns":[],"ipv6":"auto","dns_over_tls":"default"}),
        json!({"ipv4":"auto","addresses":[],"gateway":"x","auto_dns":true,"dns":[],"ipv6":"auto","dns_over_tls":"default"}),
        json!({"ipv4":"auto","addresses":[],"gateway":"","auto_dns":false,"dns":[],"ipv6":"auto","dns_over_tls":"default"}),
        json!({"ipv4":"shared","addresses":[],"gateway":"","auto_dns":true,"dns":[],"ipv6":"auto","dns_over_tls":"default"}),
        json!({"ipv4":"auto","addresses":[],"gateway":"","auto_dns":true,"dns":[],"ipv6":"manual","dns_over_tls":"default"}),
    ] {
        let request = json!({"uuid":"wired","value":bad}).to_string();
        assert!(
            manager
                .set(ETHERNET_IP, &request)
                .unwrap_err()
                .starts_with("InvalidArgument:")
        );
    }
    assert!(
        manager.set(KNOWN_IP, &manual_ip()).is_err(),
        "Wi-Fi page edits Wi-Fi only"
    );
    let state = manager.set(ETHERNET_DNS, &manual_ip()).unwrap();
    let wired = state["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["uuid"] == "wired")
        .unwrap()
        .clone();
    assert_eq!(wired["ip"]["addresses"][0], "192.168.1.20/24");
    assert!(calls(&fake).contains(&"reapply /d/eno1".to_owned()));
    let text = fs::read_to_string(root.path().join("network.toml")).unwrap();
    assert!(text.contains("192.168.1.20/24"));
    assert_eq!(manager.state()["conflict"], false);
}

#[test]
fn priority_and_mac_are_wifi_preferences_skipped_by_iwd() {
    let (fake, mut manager, _root) = setup();
    manager.refresh().unwrap();
    manager
        .set(PRIORITY, r#"{"uuid":"home","value":10}"#)
        .unwrap();
    manager
        .set(MAC, r#"{"uuid":"home","value":"stable"}"#)
        .unwrap();
    let world = fake.0.lock().unwrap().snapshot.profiles[0].clone();
    assert_eq!((world.priority, world.mac.as_str()), (10, "stable"));
    assert!(
        manager
            .set(PRIORITY, r#"{"uuid":"home","value":1000}"#)
            .is_err()
    );
    assert!(
        manager
            .set(MAC, r#"{"uuid":"home","value":"00:11"}"#)
            .is_err()
    );
    fake.0.lock().unwrap().snapshot.wifi_backend = "iwd".into();
    assert!(
        manager
            .set(PRIORITY, r#"{"uuid":"home","value":5}"#)
            .unwrap_err()
            .starts_with("Unavailable:")
    );
}

#[test]
fn connectivity_check_adopts_concrete_values_and_retains_unknown_values() {
    let (fake, mut manager, root) = setup();
    {
        let mut world = fake.0.lock().unwrap();
        world.snapshot.connectivity_check_available = true;
        world.snapshot.connectivity_check_enabled = Some(true);
    }
    manager.refresh().unwrap();
    manager.set(CONNECTIVITY_CHECK, "false").unwrap();
    let path = root.path().join("network.toml");
    let before = calls(&fake);
    fake.0.lock().unwrap().snapshot.connectivity_check_enabled = Some(true);
    manager.refresh().unwrap();
    assert_eq!(manager.state()["conflict"], false);
    assert_eq!(calls(&fake), before);
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("connectivity_check = true"));
    {
        let mut world = fake.0.lock().unwrap();
        world.snapshot.connectivity_check_available = false;
        world.snapshot.connectivity_check_enabled = None;
    }
    manager.refresh().unwrap();
    assert_eq!(manager.state()["connectivity_check_enabled"], Value::Null);
    assert_eq!(fs::read_to_string(&path).unwrap(), saved);
    assert!(
        manager
            .set(CONNECTIVITY_CHECK, "true")
            .unwrap_err()
            .starts_with("Unavailable:")
    );
}

#[test]
fn invalid_configuration_is_replaced_only_by_choosing_the_system() {
    let (_fake, mut manager, root) = setup();
    fs::write(root.path().join("network.toml"), "version = 1").unwrap();
    manager.refresh().unwrap();
    assert_eq!(manager.state()["config_invalid"], true);
    assert!(
        manager.state()["error"]
            .as_str()
            .unwrap()
            .contains("another Settings version")
    );
    assert!(manager.resolve("settings").is_err());
    manager.resolve("system").unwrap();
    assert_eq!(manager.state()["writable"], true);
    assert!(
        fs::read_to_string(root.path().join("network.toml"))
            .unwrap()
            .contains("version = 2")
    );
}

#[test]
fn hotspot_is_set_up_once_then_toggled_without_persisting_its_state() {
    let (fake, mut manager, _root) = setup();
    manager.refresh().unwrap();
    assert!(
        manager
            .set(HOTSPOT_ENABLED, "true")
            .unwrap_err()
            .contains("Set up")
    );
    let request = r#"{"ssid":"Remy","band":"5"}"#;
    assert!(
        manager
            .set(HOTSPOT_CONFIGURE, request)
            .unwrap_err()
            .contains("password")
    );
    let request = r#"{"ssid":"Remy","band":"5","password":"hotspot-secret"}"#;
    let state = manager.set(HOTSPOT_CONFIGURE, request).unwrap();
    assert!(!state.to_string().contains("hotspot-secret"));
    let hotspot = manager.hotspot_profile().unwrap();
    assert!(!hotspot.autoconnect);
    assert!(
        manager.state()["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["kind"] == "hotspot")
    );
    manager.set(HOTSPOT_ENABLED, "true").unwrap();
    assert!(calls(&fake).contains(&"activate /c/added /d/wlan0".to_owned()));
    manager
        .set(HOTSPOT_CONFIGURE, r#"{"ssid":"Remy 2","band":"auto"}"#)
        .unwrap();
    assert_eq!(
        manager.hotspot_profile().unwrap().hotspot.unwrap().ssid,
        "Remy 2"
    );
    fake.0.lock().unwrap().snapshot.devices[0].ap = false;
    assert!(
        manager
            .set(HOTSPOT_ENABLED, "true")
            .unwrap_err()
            .contains("cannot share")
    );
}

#[test]
fn imported_vpn_starts_disconnected_and_can_be_removed() {
    let (fake, mut manager, root) = setup();
    manager.refresh().unwrap();
    assert!(
        manager
            .set(VPN_IMPORT, "/etc/passwd")
            .unwrap_err()
            .starts_with("InvalidArgument:")
    );
    let file = root.path().join("wg0.conf");
    fs::write(&file, "[Interface]\n").unwrap();
    manager.set(VPN_IMPORT, file.to_str().unwrap()).unwrap();
    assert!(calls(&fake).contains(&"deactivate /a/wg".to_owned()));
    let vpn = manager.profile("wg").unwrap();
    assert!(!vpn.autoconnect && !vpn.active);
    assert_eq!(manager.state()["conflict"], false);
    manager
        .set(VPN_CONNECT, r#"{"uuid":"wg","value":true}"#)
        .unwrap();
    assert!(calls(&fake).contains(&"activate /c/wg /".to_owned()));
    assert!(manager.set(FORGET, "wg").is_err());
    manager.set(VPN_REMOVE, "wg").unwrap();
    assert!(manager.profile("wg").is_err());
}

#[test]
fn ethernet_connects_through_networkmanager_choice_and_needs_a_cable() {
    let (fake, mut manager, _root) = setup();
    ethernet(&fake);
    manager.refresh().unwrap();
    manager
        .set(ETHERNET_CONNECT, r#"{"interface":"eno1","value":false}"#)
        .unwrap();
    assert!(calls(&fake).contains(&"disconnect /d/eno1".to_owned()));
    fake.0.lock().unwrap().snapshot.devices[1].state = "unavailable".into();
    assert!(
        manager
            .set(ETHERNET_CONNECT, r#"{"interface":"eno1","value":true}"#)
            .unwrap_err()
            .contains("cable")
    );
    assert!(
        manager
            .set(ETHERNET_CONNECT, r#"{"interface":"wlan0","value":true}"#)
            .is_err()
    );
}
