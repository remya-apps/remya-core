use super::*;

fn legacy_preferences() -> Saved {
    serde_json::from_value(json!({
        "profile": "balanced",
        "timeouts": {"screen": 600, "sleep": 1200},
        "threshold": 20
    }))
    .unwrap()
}

fn battery_at(percent: f64, on_battery: bool) -> Value {
    json!({"present": true, "percentage": percent, "on_battery": on_battery})
}

fn detected_profile(active: &str, held: bool) -> Profile {
    Profile {
        active: active.into(),
        supported: PROFILES.iter().map(|profile| (*profile).into()).collect(),
        degraded: String::new(),
        held,
    }
}

fn setup() -> (tempfile::TempDir, Power) {
    let root = tempfile::tempdir().unwrap();
    let power = Power::new(
        root.path().join("power.json"),
        root.path().join("hypridle.conf"),
        root.path().join("power.sqlite3"),
    );
    (root, power)
}

#[test]
fn detected_profile_and_timeouts_sync_only_the_managed_copy() {
    let (_root, mut power) = setup();
    let mut saved = legacy_preferences();
    saved.dim = true;
    saved.include_ac = true;
    saved.off_threshold = 80;
    power.persist(&saved).unwrap();
    std::fs::write(&power.idle, "host configuration").unwrap();

    let timeouts = idle::Timeouts {
        screen: 900,
        sleep: 0,
    };
    power
        .record_detected(
            detected_profile("performance", false),
            timeouts.clone(),
            true,
        )
        .unwrap();

    let stored = Saved::load(&power.file).unwrap().unwrap();
    assert_eq!(stored.profile, "performance");
    assert_eq!(stored.timeouts, timeouts);
    assert_eq!(stored.threshold, 20);
    assert_eq!(stored.off_threshold, 80);
    assert!(stored.dim && stored.include_ac);
    assert_eq!(
        std::fs::read_to_string(&power.idle).unwrap(),
        "host configuration"
    );
    assert!(power.manual);
}

#[test]
fn temporary_profiles_do_not_replace_the_saved_profile() {
    let (_root, mut power) = setup();
    power.persist(&legacy_preferences()).unwrap();
    let timeouts = idle::Timeouts {
        screen: 100,
        sleep: 200,
    };
    power
        .record_detected(
            detected_profile("performance", true),
            timeouts.clone(),
            true,
        )
        .unwrap();
    let stored = Saved::load(&power.file).unwrap().unwrap();
    assert_eq!(stored.profile, "balanced");
    assert_eq!(stored.timeouts, timeouts);

    power.restore = Some("balanced".into());
    power
        .record_detected(detected_profile("power-saver", false), timeouts, true)
        .unwrap();
    assert_eq!(power.saved.as_ref().unwrap().profile, "balanced");
    assert_eq!(power.restore.as_deref(), Some("balanced"));
}

#[test]
fn refresh_never_initializes_unmanaged_or_overwrites_unreadable_configuration() {
    let (_root, mut power) = setup();
    let timeouts = legacy_preferences().timeouts;
    power
        .record_detected(detected_profile("balanced", false), timeouts.clone(), true)
        .unwrap();
    assert!(!power.file.exists());

    power.persist(&legacy_preferences()).unwrap();
    let original = std::fs::read(&power.file).unwrap();
    let invalid = idle::Timeouts {
        screen: MAX_TIMEOUT + 1,
        sleep: 0,
    };
    assert!(
        power
            .record_detected(detected_profile("performance", false), invalid, true)
            .is_err()
    );
    assert_eq!(std::fs::read(&power.file).unwrap(), original);

    std::fs::write(&power.file, "broken").unwrap();
    assert!(
        power
            .record_detected(detected_profile("performance", false), timeouts, true)
            .is_err()
    );
    assert_eq!(std::fs::read_to_string(&power.file).unwrap(), "broken");
    assert_eq!(power.saved.as_ref().unwrap().profile, "balanced");
}

#[test]
fn failed_adoption_keeps_the_snapshot_and_can_be_retried() {
    use std::os::unix::fs::PermissionsExt;

    let (_root, mut power) = setup();
    let saved = legacy_preferences();
    power.persist(&saved).unwrap();
    let original = std::fs::read(&power.file).unwrap();
    std::fs::set_permissions(&power.file, std::fs::Permissions::from_mode(0o444)).unwrap();
    assert!(
        power
            .record_detected(
                detected_profile("performance", false),
                saved.timeouts.clone(),
                true,
            )
            .is_err()
    );
    assert_eq!(std::fs::read(&power.file).unwrap(), original);
    assert_eq!(power.saved.as_ref().unwrap().profile, "balanced");

    std::fs::set_permissions(&power.file, std::fs::Permissions::from_mode(0o600)).unwrap();
    power
        .record_detected(detected_profile("performance", false), saved.timeouts, true)
        .unwrap();
    assert_eq!(power.saved.as_ref().unwrap().profile, "performance");
}

#[test]
fn automatic_saver_uses_separate_entry_and_exit_thresholds() {
    let mut saved = legacy_preferences();
    assert_eq!(saved.off_threshold, FOLLOW_ON_THRESHOLD);
    assert!(!saved.automatic_condition(true, &battery_at(20.1, true)));
    saved.off_threshold = 80;
    assert!(saved.automatic_condition(false, &battery_at(20.0, true)));
    assert!(!saved.automatic_condition(false, &battery_at(79.9, true)));
    assert!(saved.automatic_condition(true, &battery_at(79.9, true)));
    assert!(!saved.automatic_condition(true, &battery_at(80.0, true)));
    saved.off_threshold = 0;
    assert!(saved.automatic_condition(true, &battery_at(100.0, true)));
    assert!(!saved.automatic_condition(true, &battery_at(100.0, false)));
    saved.include_ac = true;
    assert!(saved.automatic_condition(true, &battery_at(100.0, false)));
    saved.threshold = 0;
    assert!(!saved.automatic_condition(true, &battery_at(100.0, false)));
}

#[test]
fn switch_defaults_to_twenty_and_restores_the_saved_percentage() {
    let mut saved = legacy_preferences();
    saved.threshold = 0;
    saved.set_on_threshold(&json!(true)).unwrap();
    assert_eq!(saved.threshold, 20);
    saved.set_on_threshold(&json!(50)).unwrap();
    saved.set_on_threshold(&json!(true)).unwrap();
    assert_eq!(saved.threshold, 50);
    saved.set_on_threshold(&json!(false)).unwrap();
    assert_eq!(saved.threshold, 0);
    let mut reopened: Saved = serde_json::from_value(json!(saved)).unwrap();
    reopened.set_on_threshold(&json!(true)).unwrap();
    assert_eq!(reopened.threshold, 50);
    reopened.off_threshold = 50;
    assert!(!reopened.valid_thresholds());
    reopened.off_threshold = 70;
    assert!(reopened.valid_thresholds());
    assert!(reopened.set_on_threshold(&json!(101)).is_err());
}
