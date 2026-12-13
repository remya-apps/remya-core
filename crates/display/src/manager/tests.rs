use super::*;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct World {
    monitors: Vec<Monitor>,
    evals: Vec<String>,
    fail_eval: bool,
    ignore_eval: bool,
    lua: bool,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<World>>);

impl Compositor for Fake {
    fn monitors(&self) -> Result<Vec<Monitor>, String> {
        Ok(self.0.lock().unwrap().monitors.clone())
    }
    fn eval(&self, code: &str) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        if world.fail_eval {
            return Err("rejected".into());
        }
        world.evals.push(code.to_owned());
        if world.ignore_eval {
            return Ok(());
        }
        // Apply the statement the way Hyprland does: only named fields change.
        let body = code
            .strip_prefix("hl.monitor({")
            .and_then(|c| c.strip_suffix("})"))
            .unwrap();
        let mut fields = BTreeMap::new();
        for part in body.split(',') {
            let (key, value) = part.split_once('=').unwrap();
            fields.insert(key.to_owned(), value.trim_matches('"').to_owned());
        }
        let name = fields["output"].clone();
        let ids = world
            .monitors
            .iter()
            .map(|m| (m.name.clone(), m.id))
            .collect::<BTreeMap<_, _>>();
        let monitor = world.monitors.iter_mut().find(|m| m.name == name).unwrap();
        for (key, value) in fields {
            match key.as_str() {
                "scale" => monitor.scale = value.parse().unwrap_or(1.6),
                "transform" => monitor.transform = value.parse().unwrap(),
                "disabled" => monitor.disabled = value == "true",
                "cm" => monitor.color_management_preset = value,
                "bitdepth" => {
                    monitor.current_format = if value == "10" {
                        "XRGB2101010"
                    } else {
                        "XRGB8888"
                    }
                    .into()
                }
                "sdrbrightness" => monitor.sdr_brightness = value.parse().unwrap(),
                "mirror" => {
                    monitor.mirror_of = ids.get(&value).map_or("none".into(), |id| id.to_string())
                }
                "position" => {
                    let (x, y) = value.split_once('x').unwrap();
                    monitor.x = x.parse().unwrap();
                    monitor.y = y.parse().unwrap();
                }
                "mode" => {
                    let mode = crate::model::parse_mode(&value).unwrap();
                    monitor.width = mode.width;
                    monitor.height = mode.height;
                    monitor.refresh_rate = mode.refresh;
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn uses_lua_config(&self) -> Result<bool, String> {
        Ok(self.0.lock().unwrap().lua)
    }
    fn global_vrr(&self) -> Result<i64, String> {
        Ok(1)
    }
}

fn output(id: i64, name: &str, x: i64) -> Monitor {
    Monitor {
        id,
        name: name.into(),
        description: format!("{name} panel"),
        width: 1920,
        height: 1080,
        refresh_rate: 60.0,
        x,
        scale: 1.0,
        dpms_status: true,
        mirror_of: "none".into(),
        current_format: "XRGB8888".into(),
        color_management_preset: "srgb".into(),
        sdr_brightness: 1.0,
        sdr_saturation: 1.0,
        sdr_min_luminance: 0.2,
        sdr_max_luminance: 80.0,
        available_modes: vec![
            "1920x1080@60.00Hz".into(),
            "1920x1080@144.00Hz".into(),
            "1280x720@60.00Hz".into(),
        ],
        ..Default::default()
    }
}

struct Setup {
    world: Fake,
    manager: DisplayManager<Fake>,
    root: tempfile::TempDir,
}

fn setup() -> Setup {
    let root = tempfile::tempdir().unwrap();
    let hypr = root.path().join("hypr");
    fs::create_dir_all(&hypr).unwrap();
    fs::write(hypr.join("hyprland.lua"), "require(\"monitors\")\n").unwrap();
    let world = Fake::default();
    {
        let mut w = world.0.lock().unwrap();
        w.lua = true;
        w.monitors = vec![output(0, "A", 0), output(1, "B", 1920)];
    }
    let mut manager = DisplayManager::new(world.clone(), hypr, root.path().join("display.toml"));
    manager.readback_timeout = Duration::ZERO;
    Setup {
        world,
        manager,
        root,
    }
}

fn request(output: &str, value: &str) -> String {
    json!({"output": output, "value": value}).to_string()
}

fn rules(setup: &Setup) -> String {
    fs::read_to_string(setup.root.path().join("hypr/monitors.lua")).unwrap_or_default()
}

#[test]
fn first_use_adopts_the_system_without_writing_to_it() {
    let mut s = setup();
    s.manager.refresh().unwrap();
    assert!(s.world.0.lock().unwrap().evals.is_empty());
    assert_eq!(rules(&s), "");
    let path = s.root.path().join("display.toml");
    assert!(!path.exists());
    s.world.0.lock().unwrap().monitors[0].transform = 1;
    s.manager.refresh().unwrap();
    assert_eq!(s.manager.state()["conflict"], false);
    assert_eq!(s.manager.saved["A"]["transform"], "1");
    s.manager.manage().unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("[outputs.A]"));
    s.world.0.lock().unwrap().monitors[0].transform = 2;
    s.manager.refresh().unwrap();
    assert_eq!(s.manager.state()["conflict"], false);
    assert_eq!(
        s.manager.read_saved().unwrap().unwrap()["A"]["transform"],
        "2"
    );
    fs::remove_file(path).unwrap();
    s.manager.refresh().unwrap();
    assert_eq!(s.manager.state()["conflict"], false);
}

#[test]
fn first_set_saves_a_complete_snapshot() {
    let mut s = setup();
    s.manager.set(TRANSFORM, &request("A", "1")).unwrap();
    let saved = s.manager.read_saved().unwrap().unwrap();
    assert_eq!(saved["A"]["transform"], "1");
    for monitor in &s.manager.outputs {
        assert_eq!(saved[&monitor.name], s.manager.observed(monitor));
    }
    assert_eq!(saved.len(), 2);
}

#[test]
fn first_pending_set_keeps_the_previous_snapshot_until_confirmation() {
    let mut s = setup();
    s.manager
        .set(
            TRANSFORM,
            &json!({"output":"A","value":"1","confirm_seconds":10}).to_string(),
        )
        .unwrap();
    s.manager.refresh().unwrap();
    assert_eq!(
        s.manager.read_saved().unwrap().unwrap()["A"]["transform"],
        "0"
    );
    s.manager.revert_pending().unwrap();
    s.manager.refresh().unwrap();
    assert_eq!(
        s.manager.read_saved().unwrap().unwrap()["A"]["transform"],
        "0"
    );
    assert_eq!(s.manager.state()["conflict"], false);
}

#[test]
fn detection_failure_leaves_configuration_uninitialized() {
    let mut s = setup();
    s.world.0.lock().unwrap().monitors.clear();
    assert!(s.manager.refresh().is_err());
    assert!(!s.root.path().join("display.toml").exists());
    assert!(s.manager.state()["error"].is_string());
}

#[test]
fn invalid_geometry_during_wake_is_not_a_conflict() {
    let mut s = setup();
    s.manager.refresh().unwrap();
    s.world.0.lock().unwrap().monitors[0].width = 0;
    assert!(s.manager.refresh().unwrap_err().contains("temporarily"));
    assert_eq!(s.manager.state()["conflict"], false);
}

#[test]
fn plain_set_applies_persists_and_keeps_other_rules() {
    let mut s = setup();
    let path = s.root.path().join("hypr/monitors.lua");
    fs::write(
        &path,
        "-- keep me\nhl.monitor({ output = \"HDMI-A-1\", scale = 2 })\n",
    )
    .unwrap();
    s.manager.set(TRANSFORM, &request("A", "1")).unwrap();
    let text = rules(&s);
    assert!(text.contains("-- keep me"));
    assert!(text.contains("output = \"HDMI-A-1\""));
    assert!(text.contains("transform = 1"));
    assert!(text.contains("mode = \"1920x1080@60.00\""));
    // Only the first write takes a backup of the user's original file.
    let backup = s.root.path().join("hypr/monitors.lua.remya-backup");
    assert!(
        fs::read_to_string(&backup)
            .unwrap()
            .starts_with("-- keep me")
    );
    s.manager.set(TRANSFORM, &request("A", "2")).unwrap();
    assert!(!fs::read_to_string(&backup).unwrap().contains("transform"));
    assert_eq!(s.manager.state()["conflict"], false);
}

#[test]
fn external_change_updates_only_saved_preferences() {
    let mut s = setup();
    s.manager.refresh().unwrap();
    s.manager.manage().unwrap();
    s.world.0.lock().unwrap().monitors[0].transform = 3;
    s.manager.refresh().unwrap();
    let state = s.manager.state();
    assert_eq!(state["conflict"], false);
    assert_eq!(state["outputs"][0]["saved"]["transform"], "3");
    assert_eq!(state["outputs"][0]["values"]["transform"], "3");
    assert_eq!(
        s.manager.read_saved().unwrap().unwrap()["A"]["transform"],
        "3"
    );
    assert!(s.world.0.lock().unwrap().evals.is_empty());
    assert_eq!(rules(&s), "");
}

#[test]
fn disconnected_outputs_keep_their_values_and_raise_no_conflict() {
    let mut s = setup();
    s.manager.refresh().unwrap();
    s.manager.manage().unwrap();
    let saved = s.manager.read_saved().unwrap().unwrap();
    {
        let mut world = s.world.0.lock().unwrap();
        world.monitors.pop();
        world.monitors[0].transform = 2;
    }
    s.manager.refresh().unwrap();
    assert_eq!(s.manager.state()["conflict"], false);
    assert_eq!(s.manager.read_saved().unwrap().unwrap()["B"], saved["B"]);
}

#[test]
fn transient_or_unrecognized_readback_keeps_saved_values() {
    let mut s = setup();
    s.manager.manage().unwrap();
    let saved = s.manager.read_saved().unwrap().unwrap();
    {
        let mut world = s.world.0.lock().unwrap();
        world.monitors[0].dpms_status = false;
        world.monitors[0].transform = 2;
        world.monitors[1].transform = 9;
    }
    s.manager.refresh().unwrap();
    assert_eq!(s.manager.read_saved().unwrap().unwrap(), saved);
}

#[test]
fn read_only_snapshot_preserves_the_last_saved_value_and_reports_failure() {
    use std::os::unix::fs::PermissionsExt;

    let mut s = setup();
    s.manager.manage().unwrap();
    let path = s.root.path().join("display.toml");
    let saved = fs::read(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
    s.world.0.lock().unwrap().monitors[0].transform = 2;
    assert!(s.manager.refresh().unwrap_err().contains("read-only"));
    assert_eq!(fs::read(&path).unwrap(), saved);
    let state = s.manager.state();
    assert_eq!(state["outputs"][0]["saved"]["transform"], "0");
    assert_eq!(state["outputs"][0]["values"]["transform"], "2");
    assert!(state["error"].is_string());
    assert!(s.world.0.lock().unwrap().evals.is_empty());
}

#[test]
fn failed_settings_resolution_retains_the_conflict() {
    let mut s = setup();
    s.manager.refresh().unwrap();
    s.manager.manage().unwrap();
    {
        let mut w = s.world.0.lock().unwrap();
        w.monitors[0].transform = 3;
        w.fail_eval = true;
    }
    assert!(s.manager.resolve("settings").is_err());
    s.manager.refresh().unwrap();
    assert_eq!(s.manager.state()["conflict"], true);
}

#[test]
fn confirmation_defers_persistence_and_revert_restores() {
    let mut s = setup();
    s.manager.manage().unwrap();
    let before = s.manager.read_saved().unwrap().unwrap();
    let value = json!({"output":"A","value":"1","confirm_seconds":15}).to_string();
    let state = s.manager.set(TRANSFORM, &value).unwrap();
    assert_eq!(state["pending"]["output"], "A");
    assert_eq!(state["outputs"][0]["values"]["transform"], "1");
    assert_eq!(state["conflict"], false);
    assert_eq!(rules(&s), "");
    s.manager.refresh().unwrap();
    assert_eq!(s.manager.read_saved().unwrap().unwrap(), before);
    assert!(
        s.manager
            .set(TRANSFORM, &request("B", "1"))
            .unwrap_err()
            .contains("previous display change")
    );
    s.manager.resolve("revert").unwrap();
    assert_eq!(s.world.0.lock().unwrap().monitors[0].transform, 0);
    assert_eq!(rules(&s), "");

    s.manager.set(TRANSFORM, &value).unwrap();
    s.manager.resolve("keep").unwrap();
    assert!(rules(&s).contains("transform = 1"));
    assert_eq!(s.manager.state()["pending"], Value::Null);
}

#[test]
fn expired_confirmation_reverts_without_writing() {
    let mut s = setup();
    s.manager.refresh().unwrap();
    let value = json!({"output":"A","value":"1","confirm_seconds":15}).to_string();
    s.manager.set(TRANSFORM, &value).unwrap();
    assert!(!s.manager.pending_expired());
    s.manager.pending.as_mut().unwrap().deadline = Instant::now();
    assert!(s.manager.pending_expired());
    s.manager.revert_pending().unwrap();
    assert_eq!(s.world.0.lock().unwrap().monitors[0].transform, 0);
    assert_eq!(rules(&s), "");
}

#[test]
fn safe_settings_ignore_the_confirmation_request() {
    let mut s = setup();
    let value = json!({"output":"B","value":"1920x0","confirm_seconds":15}).to_string();
    let state = s.manager.set(POSITION, &value).unwrap();
    assert_eq!(state["pending"], Value::Null);
    assert!(rules(&s).contains("position = \"1920x0\""));
}

#[test]
fn mismatched_readback_is_reverted_and_not_persisted() {
    let mut s = setup();
    s.manager.refresh().unwrap();
    s.world.0.lock().unwrap().ignore_eval = true;
    assert!(
        s.manager
            .set(TRANSFORM, &request("A", "1"))
            .unwrap_err()
            .contains("readback")
    );
    assert_eq!(rules(&s), "");
    // The change and then its revert were both sent.
    assert_eq!(s.world.0.lock().unwrap().evals.len(), 2);
}

#[test]
fn rejected_changes_leave_the_system_and_saved_values_alone() {
    let mut s = setup();
    s.manager.refresh().unwrap();
    s.manager.manage().unwrap();
    let before = fs::read_to_string(s.root.path().join("display.toml")).unwrap();
    s.world.0.lock().unwrap().fail_eval = true;
    assert!(s.manager.set(TRANSFORM, &request("A", "1")).is_err());
    assert_eq!(rules(&s), "");
    assert_eq!(
        fs::read_to_string(s.root.path().join("display.toml")).unwrap(),
        before
    );
}

#[test]
fn the_last_display_cannot_be_disabled_or_mirrored_away() {
    let mut s = setup();
    s.manager.set(LAYOUT, &request("B", "disable")).unwrap();
    assert!(s.world.0.lock().unwrap().monitors[1].disabled);
    for value in ["disable", "mirror:B"] {
        assert!(
            s.manager
                .set(LAYOUT, &request("A", value))
                .unwrap_err()
                .starts_with("InvalidArgument:")
        );
    }
    s.manager.set(LAYOUT, &request("B", "extend")).unwrap();
    assert!(!s.world.0.lock().unwrap().monitors[1].disabled);
    s.manager.set(LAYOUT, &request("B", "mirror:A")).unwrap();
    assert_eq!(s.world.0.lock().unwrap().monitors[1].mirror_of, "0");
    // A display that others mirror cannot leave the layout.
    assert!(s.manager.set(LAYOUT, &request("A", "disable")).is_err());
    s.manager.set(LAYOUT, &request("B", "extend")).unwrap();
    assert!(!rules(&s).contains("mirror"));
}

#[test]
fn resolution_keeps_the_rate_when_possible_and_refresh_keeps_the_size() {
    let mut s = setup();
    s.manager.set(REFRESH, &request("A", "144.00")).unwrap();
    assert_eq!(s.world.0.lock().unwrap().monitors[0].refresh_rate, 144.0);
    s.manager
        .set(RESOLUTION, &request("A", "1280x720"))
        .unwrap();
    {
        let w = s.world.0.lock().unwrap();
        assert_eq!(w.monitors[0].width, 1280);
        assert_eq!(w.monitors[0].refresh_rate, 60.0);
    }
    s.manager
        .set(RESOLUTION, &request("A", "1300x730"))
        .unwrap();
    assert_eq!(s.world.0.lock().unwrap().monitors[0].width, 1280);
    for value in [
        "0x720",
        "-1x720",
        "32769x720",
        "broken",
        "9223372036854775807x1",
    ] {
        assert!(s.manager.set(RESOLUTION, &request("A", value)).is_err());
    }
    assert!(s.manager.set(REFRESH, &request("A", "999")).is_err());
}

#[test]
fn writes_are_refused_without_a_loaded_lua_rule_file() {
    let mut s = setup();
    s.world.0.lock().unwrap().lua = false;
    s.manager.refresh().unwrap();
    assert!(
        s.manager.state()["write_blocked"]
            .as_str()
            .unwrap()
            .contains("Lua")
    );
    assert!(s.manager.set(TRANSFORM, &request("A", "1")).is_err());

    s.world.0.lock().unwrap().lua = true;
    fs::write(
        s.root.path().join("hypr/hyprland.lua"),
        "-- require(\"monitors\")\n",
    )
    .unwrap();
    s.manager.refresh().unwrap();
    assert!(
        s.manager.state()["write_blocked"]
            .as_str()
            .unwrap()
            .contains("does not load")
    );

    fs::write(
        s.root.path().join("hypr/hyprland.lua"),
        "require(\"monitors\")\n",
    )
    .unwrap();
    let path = s.root.path().join("hypr/monitors.lua");
    fs::write(&path, "if true then end\n").unwrap();
    s.manager.refresh().unwrap();
    assert!(
        s.manager
            .set(TRANSFORM, &request("A", "1"))
            .unwrap_err()
            .contains("line 1")
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "if true then end\n");
    assert!(s.world.0.lock().unwrap().evals.is_empty());
}

#[test]
fn invalid_saved_configuration_is_reported_and_kept() {
    let mut s = setup();
    let path = s.root.path().join("display.toml");
    for bad in [
        "bad [",
        "version = 2\n",
        "version = 1\n[outputs.A]\nunknown = \"1\"\n",
    ] {
        fs::write(&path, bad).unwrap();
        assert!(s.manager.refresh().is_err(), "{bad}");
        assert_eq!(fs::read_to_string(&path).unwrap(), bad);
    }
}

#[test]
fn write_only_fields_round_trip_through_the_rule_file() {
    let mut s = setup();
    s.manager
        .set("display.reserved-area", &request("A", "1 2 3 4"))
        .unwrap();
    s.manager
        .set("display.sdr-eotf", &request("A", "gamma22"))
        .unwrap();
    let state = s.manager.state();
    assert_eq!(state["outputs"][0]["values"]["reserved_area"], "1 2 3 4");
    assert_eq!(state["outputs"][0]["values"]["sdr_eotf"], "gamma22");
    assert_eq!(state["conflict"], false);
    s.manager
        .set("display.reserved-area", &request("A", "0 0 0 0"))
        .unwrap();
    assert!(!rules(&s).contains("reserved_area"));
}

#[test]
fn hdr_toggle_requires_hardware_support() {
    let mut s = setup();
    assert!(
        s.manager
            .set(HDR, &request("A", "true"))
            .unwrap_err()
            .contains("HDR")
    );
    s.world.0.lock().unwrap().monitors[0].hardware_details.hdr = true;
    s.manager.set(HDR, &request("A", "true")).unwrap();
    assert_eq!(s.manager.setting_value(HDR)["A"], true);
    s.manager.set(HDR, &request("A", "false")).unwrap();
    assert_eq!(s.manager.setting_value(HDR)["A"], false);
}

#[test]
fn read_only_and_malformed_requests_fail_as_invalid() {
    let mut s = setup();
    for (id, value) in [
        (DESKTOP_MODE, "x"),
        (OUTPUT, "x"),
        (TRANSFORM, "not json"),
        (TRANSFORM, "{\"output\":\"A\"}"),
        (TRANSFORM, "{\"output\":\"NOPE\",\"value\":\"1\"}"),
        (DETECT, "x"),
        (BRIGHTNESS, "{\"output\":\"A\",\"value\":\"101\"}"),
    ] {
        assert!(
            s.manager
                .set(id, value)
                .unwrap_err()
                .starts_with("InvalidArgument:"),
            "{id} {value}"
        );
    }
    assert!(is_display_setting(SCALE));
    assert!(!is_display_setting("date-time.format"));
}
