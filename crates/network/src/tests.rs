use super::*;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct World {
    snapshot: Snapshot,
    read_error: Option<String>,
    calls: Vec<String>,
    reject: bool,
    ignore_updates: bool,
    override_metered: Option<String>,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<World>>);

fn ip() -> Ip {
    Ip {
        ipv4: "auto".into(),
        auto_dns: true,
        ipv6: "auto".into(),
        dns_over_tls: "default".into(),
        ..Default::default()
    }
}

fn profile(uuid: &str, ssid: &str, security: Security) -> Profile {
    Profile {
        path: format!("/c/{uuid}"),
        uuid: uuid.into(),
        name: ssid.into(),
        kind: "wifi".into(),
        ssid: ssid.into(),
        raw: ssid.into(),
        security,
        autoconnect: true,
        metered: "automatic".into(),
        ip: ip(),
        ..Default::default()
    }
}

fn network(ssid: &str, security: Security, signal: u8) -> Network {
    Network {
        ssid: ssid.into(),
        raw: ssid.into(),
        signal,
        frequency: 2412,
        security,
        in_use: false,
        known_uuid: None,
    }
}

fn adapter(interface: &str, networks: Vec<Network>) -> Device {
    Device {
        path: format!("/d/{interface}"),
        interface: interface.into(),
        kind: "wifi".into(),
        state: "disconnected".into(),
        physical: true,
        networks,
        ap: true,
        bands: vec!["2.4".into(), "5".into()],
        ..Default::default()
    }
}

impl Backend for Fake {
    fn read(&self) -> Result<Snapshot, String> {
        let world = self.0.lock().unwrap();
        match &world.read_error {
            Some(error) => Err(error.clone()),
            None => Ok(finish_snapshot(world.snapshot.clone())),
        }
    }
    fn set_wifi(&self, enabled: bool) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        world.calls.push(format!("wifi {enabled}"));
        if world.reject {
            return Err("rejected".into());
        }
        world.snapshot.wifi_enabled = enabled;
        Ok(())
    }
    fn set_connectivity_check(&self, enabled: bool) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        world.calls.push(format!("check {enabled}"));
        world.snapshot.connectivity_check_enabled = Some(enabled);
        Ok(())
    }
    fn deactivate(&self, active: &str) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        world.calls.push(format!("deactivate {active}"));
        world.snapshot.active.retain(|a| a.path != active);
        Ok(())
    }
    fn reapply(&self, device: &str) -> Result<(), String> {
        self.0
            .lock()
            .unwrap()
            .calls
            .push(format!("reapply {device}"));
        Ok(())
    }
    fn import(&self, kind: &str, _: &Path) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        world.calls.push(format!("import {kind}"));
        let mut vpn = profile("wg", "wg0", Security::Open);
        vpn.kind = "wireguard".into();
        world.snapshot.profiles.push(vpn);
        world.snapshot.active.push(Active {
            path: "/a/wg".into(),
            uuid: "wg".into(),
            name: "wg0".into(),
            kind: "wireguard".into(),
            state: 2,
        });
        Ok(())
    }
    fn scan(&self, device: &str) -> Result<(), String> {
        self.0.lock().unwrap().calls.push(format!("scan {device}"));
        Ok(())
    }
    fn disconnect(&self, device: &str) -> Result<(), String> {
        self.0
            .lock()
            .unwrap()
            .calls
            .push(format!("disconnect {device}"));
        Ok(())
    }
    fn activate(&self, profile: &str, device: &str) -> Result<String, String> {
        let mut world = self.0.lock().unwrap();
        world.calls.push(format!("activate {profile} {device}"));
        world.snapshot.active.push(Active {
            path: "/a/1".into(),
            uuid: profile.trim_start_matches("/c/").into(),
            name: "x".into(),
            kind: "wifi".into(),
            state: 1,
        });
        Ok("/a/1".into())
    }
    fn add_activate(&self, spec: &NewNetwork, _: &str) -> Result<(String, String), String> {
        let mut world = self.0.lock().unwrap();
        world.calls.push(format!(
            "add-activate {} {:?}",
            spec.ssid_name(),
            spec.password
        ));
        let mut new = profile("new", &spec.ssid_name(), spec.security);
        new.unsaved = true;
        new.hidden = spec.hidden;
        world.snapshot.profiles.push(new);
        world.snapshot.active.push(Active {
            path: "/a/1".into(),
            uuid: "new".into(),
            name: "x".into(),
            kind: "wifi".into(),
            state: 1,
        });
        Ok(("/c/new".into(), "/a/1".into()))
    }
    fn add(&self, spec: &NewNetwork) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        world.calls.push(format!("add {}", spec.ssid_name()));
        let mut added = profile("added", &spec.ssid_name(), spec.security);
        if let Some(band) = &spec.hotspot_band {
            added.kind = "hotspot".into();
            added.autoconnect = spec.autoconnect;
            added.hotspot = Some(Hotspot {
                ssid: spec.ssid_name(),
                band: band.clone(),
            });
        }
        world.snapshot.profiles.push(added);
        Ok(())
    }
    fn update(&self, path: &str, change: &Change) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        world.calls.push(format!("update {path} {change:?}"));
        if world.reject {
            return Err("rejected".into());
        }
        if world.ignore_updates {
            return Ok(());
        }
        let override_metered = world.override_metered.clone();
        let target = world
            .snapshot
            .profiles
            .iter_mut()
            .find(|p| p.path == path)
            .unwrap();
        if let Change::Prefs(prefs) = change {
            target.autoconnect = prefs.autoconnect;
            target.metered = override_metered.unwrap_or_else(|| prefs.metered.clone());
            target.priority = prefs.priority;
            target.mac = prefs.mac.clone();
            target.ip = prefs.ip.clone();
            target.hotspot = prefs.hotspot.clone();
        }
        Ok(())
    }
    fn forget(&self, path: &str) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        world.calls.push(format!("forget {path}"));
        world.snapshot.profiles.retain(|p| p.path != path);
        Ok(())
    }
    fn save(&self, path: &str) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        world.calls.push(format!("save {path}"));
        for p in world
            .snapshot
            .profiles
            .iter_mut()
            .filter(|p| p.path == path)
        {
            p.unsaved = false;
        }
        Ok(())
    }
    fn open(&self, uri: &str) -> Result<(), String> {
        self.0.lock().unwrap().calls.push(format!("open {uri}"));
        Ok(())
    }
}

fn setup() -> (Fake, Manager<Fake>, tempfile::TempDir) {
    let fake = Fake::default();
    {
        let mut world = fake.0.lock().unwrap();
        world.snapshot.wifi_enabled = true;
        world.snapshot.wifi_hardware_enabled = true;
        world.snapshot.connectivity = "full".into();
        world.snapshot.profiles = vec![profile("home", "Home", Security::Wpa2)];
        world.snapshot.devices = vec![adapter(
            "wlan0",
            vec![
                network("Home", Security::Wpa2, 50),
                network("Cafe", Security::Wpa2, 40),
                network("Open", Security::Open, 30),
                network("Corp", Security::Enterprise, 20),
                network("Old", Security::Wep, 10),
            ],
        )];
    }
    let root = tempfile::tempdir().unwrap();
    let manager = Manager::new(fake.clone(), root.path().join("network.toml"));
    (fake, manager, root)
}

fn calls(fake: &Fake) -> Vec<String> {
    fake.0.lock().unwrap().calls.clone()
}

#[test]
fn traffic_has_no_counters_without_a_primary_connection() {
    let (_fake, mut manager, _root) = setup();
    manager.refresh().unwrap();
    let traffic = manager.traffic();
    assert_eq!(traffic["interface"], Value::Null);
    assert_eq!(traffic["rx_bytes"], Value::Null);
}

#[test]
fn security_comes_from_access_point_flags() {
    assert_eq!(security_of(0, 0, 0), Security::Open);
    assert_eq!(security_of(1, 0, 0), Security::Wep);
    assert_eq!(security_of(1, 0x100, 0), Security::Wpa);
    assert_eq!(security_of(1, 0x100, 0x100), Security::Wpa2);
    assert_eq!(security_of(1, 0, 0x500), Security::Wpa3Transition);
    assert_eq!(security_of(1, 0, 0x400), Security::Wpa3);
    assert_eq!(security_of(1, 0, 0x200), Security::Enterprise);
    assert_eq!(security_of(0, 0, 0x800), Security::Owe);
}

#[test]
fn access_points_merge_and_link_saved_profiles() {
    let mut snapshot = Snapshot {
        profiles: vec![profile("home", "Home", Security::Wpa2)],
        devices: vec![adapter(
            "wlan0",
            vec![
                network("Home", Security::Wpa2, 40),
                network("Home", Security::Wpa2, 80),
                network("Cafe", Security::Open, 90),
            ],
        )],
        ..Default::default()
    };
    snapshot = finish_snapshot(snapshot);
    let networks = &snapshot.devices[0].networks;
    assert_eq!(networks.len(), 2);
    assert_eq!(networks[0].ssid, "Cafe");
    assert_eq!(networks[1].signal, 80);
    assert_eq!(networks[1].known_uuid.as_deref(), Some("home"));
}

#[test]
fn first_use_snapshots_system_without_writes_and_failure_stays_uninitialized() {
    let (fake, mut manager, root) = setup();
    fake.0.lock().unwrap().read_error = Some("no daemon".into());
    assert!(manager.refresh().is_err());
    let state = manager.state();
    assert_eq!(state["initialized"], false);
    assert_eq!(state["error"], "no daemon");
    assert_eq!(state["available"], false);
    assert!(!root.path().join("network.toml").exists());

    fake.0.lock().unwrap().read_error = None;
    manager.refresh().unwrap();
    assert_eq!(manager.state()["initialized"], true);
    assert!(!root.path().join("network.toml").exists());
    manager.manage().unwrap();
    assert!(root.path().join("network.toml").exists());
    assert!(calls(&fake).is_empty());
}

#[test]
fn managed_refresh_adopts_profile_preferences_without_networkmanager_writes() {
    let (fake, mut manager, root) = setup();
    manager.refresh().unwrap();
    manager.manage().unwrap();
    {
        let mut world = fake.0.lock().unwrap();
        world.snapshot.profiles[0].autoconnect = false;
        world.snapshot.profiles[0].metered = "yes".into();
    }
    manager.refresh().unwrap();
    let state = manager.state();
    assert_eq!(state["conflict"], false);
    assert_eq!(state["conflicts"], json!([]));
    assert!(calls(&fake).is_empty());
    let config: Config =
        toml::from_str(&fs::read_to_string(root.path().join("network.toml")).unwrap()).unwrap();
    assert!(!config.profiles["home"].autoconnect);
    assert_eq!(config.profiles["home"].metered, "yes");
    manager
        .set(METERED, r#"{"uuid":"home","value":"no"}"#)
        .unwrap();
}

#[test]
fn failed_restore_retains_the_saved_configuration_until_a_successful_restore() {
    let (fake, mut manager, root) = setup();
    manager.manage().unwrap();
    let path = root.path().join("network.toml");
    let saved = fs::read(&path).unwrap();
    fake.0.lock().unwrap().snapshot.profiles[0].autoconnect = false;
    fake.0.lock().unwrap().reject = true;
    assert!(manager.resolve("settings").is_err());
    assert_eq!(fs::read(&path).unwrap(), saved);
    fake.0.lock().unwrap().reject = false;
    fake.0.lock().unwrap().ignore_updates = true;
    assert!(manager.resolve("settings").is_err());
    assert_eq!(fs::read(&path).unwrap(), saved);
    fake.0.lock().unwrap().ignore_updates = false;
    manager.resolve("settings").unwrap();
    assert!(fake.0.lock().unwrap().snapshot.profiles[0].autoconnect);
}

#[test]
fn failed_adoption_preserves_saved_config_and_can_retry() {
    let (fake, mut manager, root) = setup();
    manager.manage().unwrap();
    let path = root.path().join("network.toml");
    let saved = fs::read(&path).unwrap();
    manager.writer = |_, _| Err("Injected write failure".into());
    fake.0.lock().unwrap().snapshot.profiles[0].autoconnect = false;
    manager.refresh().unwrap();
    let state = manager.state();
    assert_eq!(state["error"], "Injected write failure");
    assert_eq!(state["writable"], false);
    assert_eq!(state["conflict"], true);
    assert_eq!(state["conflicts"][0]["saved"]["autoconnect"], true);
    assert_eq!(state["conflicts"][0]["system"]["autoconnect"], false);
    assert!(manager.saved.as_ref().unwrap().profiles["home"].autoconnect);
    assert_eq!(fs::read(&path).unwrap(), saved);
    assert!(calls(&fake).is_empty());

    manager.writer = atomic_write;
    manager.refresh().unwrap();
    assert!(!manager.saved.as_ref().unwrap().profiles["home"].autoconnect);
    assert_ne!(fs::read(&path).unwrap(), saved);
    assert_eq!(manager.state()["error"], Value::Null);
    assert!(calls(&fake).is_empty());
}

#[test]
fn inventory_changes_are_adopted_not_conflicts() {
    let (fake, mut manager, root) = setup();
    manager.refresh().unwrap();
    manager.manage().unwrap();
    fake.0
        .lock()
        .unwrap()
        .snapshot
        .profiles
        .push(profile("cafe", "Cafe", Security::Wpa2));
    manager.refresh().unwrap();
    assert_eq!(manager.state()["conflict"], false);
    let text = fs::read_to_string(root.path().join("network.toml")).unwrap();
    assert!(text.contains("cafe"));
    fake.0.lock().unwrap().snapshot.profiles.clear();
    manager.refresh().unwrap();
    assert_eq!(manager.state()["conflict"], false);
    let text = fs::read_to_string(root.path().join("network.toml")).unwrap();
    assert!(!text.contains("home"));
}

#[test]
fn invalid_configuration_is_kept_and_blocks_writes() {
    let (fake, mut manager, root) = setup();
    fs::write(root.path().join("network.toml"), "not toml [").unwrap();
    manager.refresh().unwrap();
    assert_eq!(manager.state()["writable"], false);
    assert!(
        manager.state()["error"]
            .as_str()
            .unwrap()
            .contains("Invalid")
    );
    assert!(
        manager
            .set(AUTOCONNECT, r#"{"uuid":"home","value":false}"#)
            .is_err()
    );
    assert_eq!(
        fs::read_to_string(root.path().join("network.toml")).unwrap(),
        "not toml ["
    );
    assert!(calls(&fake).is_empty());
}

#[test]
fn preference_write_verifies_readback_and_persists() {
    let (fake, mut manager, root) = setup();
    manager.refresh().unwrap();
    manager
        .set(METERED, r#"{"uuid":"home","value":"no"}"#)
        .unwrap();
    let text = fs::read_to_string(root.path().join("network.toml")).unwrap();
    assert!(text.contains("metered = \"no\""));

    fake.0.lock().unwrap().ignore_updates = true;
    assert!(
        manager
            .set(AUTOCONNECT, r#"{"uuid":"home","value":false}"#)
            .unwrap_err()
            .contains("readback")
    );
    let text = fs::read_to_string(root.path().join("network.toml")).unwrap();
    assert!(text.contains("autoconnect = true"));
    assert!(
        manager
            .set(METERED, r#"{"uuid":"home","value":"maybe"}"#)
            .is_err()
    );
}

#[test]
fn mismatched_readback_does_not_adopt_the_result_of_a_failed_write() {
    let (fake, mut manager, root) = setup();
    manager.manage().unwrap();
    let path = root.path().join("network.toml");
    let saved = fs::read(&path).unwrap();
    fake.0.lock().unwrap().override_metered = Some("yes".into());

    let error = manager
        .set(METERED, r#"{"uuid":"home","value":"no"}"#)
        .unwrap_err();
    assert!(error.contains("readback"));
    assert_eq!(manager.profile("home").unwrap().metered, "yes");
    assert_eq!(
        manager.saved.as_ref().unwrap().profiles["home"].metered,
        "automatic"
    );
    assert_eq!(fs::read(&path).unwrap(), saved);
}

mod connections;
mod wifi;
