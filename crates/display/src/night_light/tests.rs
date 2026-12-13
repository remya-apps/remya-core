use super::*;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct World {
    identity: bool,
    kelvin: u32,
    gamma: String,
    restarts: u32,
    down: bool,
    fail_restart: bool,
    config: PathBuf,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<World>>);

impl Sunset for Fake {
    fn request(&self, args: &[&str]) -> Result<String, String> {
        let mut world = self.0.lock().unwrap();
        if world.down {
            return Err("hyprsunset is not running".into());
        }
        Ok(match args {
            ["identity", "get"] => world.identity.to_string(),
            ["temperature"] => world.kelvin.to_string(),
            ["gamma"] => world.gamma.clone(),
            ["identity", value] => {
                world.identity = *value == "true";
                "ok".into()
            }
            ["gamma", value] => {
                world.gamma = (*value).to_owned();
                "ok".into()
            }
            _ => "unexpected".into(),
        })
    }

    fn restart(&self) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        if world.fail_restart {
            return Err("restart failed".into());
        }
        let config = parse(&fs::read_to_string(&world.config).unwrap()).unwrap();
        world.restarts += 1;
        world.down = false;
        world.kelvin = config.prefs.temperature;
        world.gamma = "100".into();
        // Daytime in this fake: a schedule starts in its plain profile.
        world.identity = config.prefs.start.is_some() || !config.prefs.enabled;
        Ok(())
    }
}

const WARM: &str =
    "# keep warm\nprofile {\n    time = 00:00\n    temperature = 2600\n    identity = false\n}\n";

fn manager(text: Option<&str>) -> (tempfile::TempDir, Fake, NightLight<Fake>) {
    let root = tempfile::tempdir().unwrap();
    let config = root.path().join("hyprsunset.conf");
    if let Some(text) = text {
        fs::write(&config, text).unwrap();
    }
    let fake = Fake::default();
    {
        let mut world = fake.0.lock().unwrap();
        world.config = config.clone();
        world.kelvin = 2600;
        world.gamma = "100".into();
    }
    let manager = NightLight::new(fake.clone(), config, root.path().join("saved.toml"));
    (root, fake, manager)
}

#[test]
fn parser_round_trips_every_written_shape() {
    for (temperature, enabled, start, end) in [
        (2600, true, None, None),
        (6000, false, None, None),
        (3000, false, Some("19:00"), Some("06:30")),
    ] {
        let config = Config {
            prefs: Prefs {
                temperature,
                enabled,
                start: start.map(str::to_owned),
                end: end.map(str::to_owned),
            },
            max_gamma: Some(150),
        };
        assert_eq!(parse(&render(&config)).unwrap(), config);
    }
}

#[test]
fn parser_refuses_what_it_cannot_express() {
    for text in [
        "exec = rm -rf /\n",
        "profile {\n time = 00:00\n",
        "profile {\n time = 25:00\n}\n",
        "profile {\n gamma = 0.8\n}\n",
        "profile {\n temperature = 9000\n}\n",
        "profile {\n time = 01:00\n}\nprofile {\n time = 02:00\n}\n",
        "profile {\n time = 01:00\n}\nprofile {\n time = 02:00\n}\nprofile {\n time = 03:00\n identity = true\n}\n",
    ] {
        assert!(parse(text).is_err(), "{text}");
    }
    assert!(!parse("").unwrap().prefs.enabled);
}

#[test]
fn first_use_adopts_the_system_without_writing_to_it() {
    let (root, fake, mut night) = manager(Some(WARM));
    night.refresh().unwrap();
    let state = night.state();
    assert_eq!(state["saved"]["temperature"], 2600);
    assert_eq!(state["enabled"], true);
    assert_eq!(state["conflict"], false);
    assert_eq!(fake.0.lock().unwrap().restarts, 0);
    assert_eq!(
        fs::read_to_string(root.path().join("hyprsunset.conf")).unwrap(),
        WARM
    );
    assert!(!root.path().join("saved.toml").exists());
    night.manage().unwrap();
    assert!(root.path().join("saved.toml").exists());
}

#[test]
fn unreadable_configuration_stays_uninitialized_and_blocks_writes() {
    let (root, _, mut night) = manager(Some("exec = x\n"));
    assert!(night.refresh().is_err());
    assert!(!root.path().join("saved.toml").exists());
    assert!(night.state()["write_blocked"].is_string());
    assert!(night.set(TEMPERATURE, "3000").is_err());
    assert_eq!(
        fs::read_to_string(root.path().join("hyprsunset.conf")).unwrap(),
        "exec = x\n"
    );
}

#[test]
fn toggle_without_schedule_persists_and_restarts() {
    let (root, fake, mut night) = manager(Some(WARM));
    night.refresh().unwrap();
    fake.0.lock().unwrap().gamma = "70".into();
    let state = night.set(ENABLED, "false").unwrap();
    assert_eq!(state["enabled"], false);
    assert_eq!(state["saved"]["enabled"], false);
    assert_eq!(fake.0.lock().unwrap().gamma, "70");
    let text = fs::read_to_string(root.path().join("hyprsunset.conf")).unwrap();
    assert!(text.contains("identity = true"));
}

#[test]
fn toggle_with_schedule_only_overrides_the_process() {
    let (root, fake, mut night) = manager(Some(WARM));
    night.refresh().unwrap();
    night.set(SCHEDULE, "true").unwrap();
    let path = root.path().join("hyprsunset.conf");
    let before = fs::read_to_string(&path).unwrap();
    let restarts = fake.0.lock().unwrap().restarts;
    let state = night.set(ENABLED, "true").unwrap();
    assert_eq!(state["enabled"], true);
    assert_eq!(state["conflict"], false);
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    assert_eq!(fake.0.lock().unwrap().restarts, restarts);
}

#[test]
fn temperature_change_keeps_a_manual_override() {
    let (_root, fake, mut night) = manager(Some(WARM));
    night.refresh().unwrap();
    night.set(SCHEDULE, "true").unwrap();
    night.set(ENABLED, "true").unwrap();
    let state = night.set(TEMPERATURE, "3200").unwrap();
    assert_eq!(state["temperature"], 3200);
    assert_eq!(state["enabled"], true);
    assert!(!fake.0.lock().unwrap().identity);
}

#[test]
fn schedule_rejects_bad_times_and_writes_two_profiles() {
    let (root, _, mut night) = manager(Some(WARM));
    night.refresh().unwrap();
    assert!(night.set(START, "20:00").is_err());
    night.set(SCHEDULE, "true").unwrap();
    for (key, value) in [(START, "24:00"), (START, "x"), (START, "06:30")] {
        assert!(
            night
                .set(key, value)
                .unwrap_err()
                .starts_with("InvalidArgument:")
        );
    }
    let state = night.set(START, "20:15").unwrap();
    assert_eq!(state["start"], "20:15");
    assert_eq!(state["end"], "06:30");
    let text = fs::read_to_string(root.path().join("hyprsunset.conf")).unwrap();
    assert_eq!(text.matches("profile {").count(), 2);
    let state = night.set(SCHEDULE, "false").unwrap();
    assert_eq!(state["schedule"], false);
    assert_eq!(state["enabled"], true);
    assert_eq!(state["saved"]["enabled"], true);
}

#[test]
fn external_profile_updates_the_saved_temperature_without_restarting() {
    let (root, fake, mut night) = manager(Some(WARM));
    night.manage().unwrap();
    let path = root.path().join("hyprsunset.conf");
    let edited = WARM.replace("2600", "4000");
    fs::write(&path, &edited).unwrap();
    night.refresh().unwrap();
    assert_eq!(night.state()["conflict"], false);
    assert_eq!(night.state()["saved"]["temperature"], 4000);
    let saved = fs::read_to_string(root.path().join("saved.toml")).unwrap();
    assert!(saved.contains("temperature = 4000"));
    assert_eq!(fake.0.lock().unwrap().restarts, 0);
    assert_eq!(fs::read_to_string(&path).unwrap(), edited);
}

#[test]
fn failed_application_keeps_the_previous_saved_profile() {
    let (root, fake, mut night) = manager(Some(WARM));
    night.manage().unwrap();
    let path = root.path().join("hyprsunset.conf");
    fake.0.lock().unwrap().fail_restart = true;
    assert!(night.set(TEMPERATURE, "3000").is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), WARM);
    assert!(night.state()["error"].is_string());
    night.refresh().unwrap();
    assert_eq!(night.state()["saved"]["temperature"], 2600);
}

#[test]
fn live_changes_are_not_a_conflict() {
    let (_root, fake, mut night) = manager(Some(WARM));
    night.manage().unwrap();
    fake.0.lock().unwrap().identity = true;
    night.refresh().unwrap();
    let state = night.state();
    assert_eq!(state["enabled"], false);
    assert_eq!(state["saved"]["enabled"], true);
    assert_eq!(state["conflict"], false);
}

#[test]
fn stopped_hyprsunset_is_reported_and_started_by_a_write() {
    let (_root, fake, mut night) = manager(Some(WARM));
    fake.0.lock().unwrap().down = true;
    night.refresh().unwrap();
    assert_eq!(night.state()["running"], false);
    assert_eq!(night.state()["enabled"], false);
    let state = night.set(TEMPERATURE, "3000").unwrap();
    assert_eq!(state["running"], true);
}

#[test]
fn gamma_reads_live_state_validates_range_and_starts_hyprsunset_when_dimming() {
    let (_root, fake, mut night) = manager(Some(WARM));
    night.refresh().unwrap();
    assert_eq!(night.gamma_state(), json!({"gamma": 100, "running": true}));
    assert_eq!(
        night.set_gamma("75").unwrap(),
        json!({"gamma": 75, "running": true})
    );
    assert_eq!(night.state()["gamma"], 75);
    for bad in ["9", "101", "dim"] {
        assert!(
            night
                .set_gamma(bad)
                .unwrap_err()
                .starts_with("InvalidArgument:")
        );
    }
    fake.0.lock().unwrap().down = true;
    assert_eq!(night.gamma_state(), json!({"gamma": 100, "running": false}));
    assert_eq!(
        night.set_gamma("100").unwrap(),
        json!({"gamma": 100, "running": false})
    );
    assert_eq!(
        night.set_gamma("60").unwrap(),
        json!({"gamma": 60, "running": true})
    );
}
