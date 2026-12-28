use super::*;

#[test]
fn shortcuts_are_added_replaced_turned_off_and_removed_with_readback() {
    let mut s = setup();
    let add = |keys: &str, replace: bool| {
        json!({"keys": keys, "action": "command", "command": "foot", "description": "Terminal", "replace": replace}).to_string()
    };
    let error = s
        .input
        .set(ADD, &add("SUPER + code:24", false))
        .unwrap_err();
    assert!(error.starts_with("Conflict:"), "{error}");
    let state = s.input.set(ADD, &add("SUPER + code:24", true)).unwrap();
    assert_eq!(state["custom"][0]["keys"], "SUPER + q");
    assert_eq!(state["disabled"][0]["keys"], "SUPER + Q");
    assert!(
        state["shortcuts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["custom"] == true)
    );
    assert!(
        s.input
            .set(ADD, &add("q", false))
            .unwrap_err()
            .starts_with("InvalidArgument:")
    );

    let state = s
        .input
        .set(
            DISABLE,
            &json!({"keys": "SUPER + J", "disabled": true}).to_string(),
        )
        .unwrap();
    assert!(
        !state["shortcuts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["keys"] == "SUPER + J")
    );
    let state = s
        .input
        .set(
            DISABLE,
            &json!({"keys": "SUPER + J", "disabled": false}).to_string(),
        )
        .unwrap();
    assert!(
        state["shortcuts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["keys"] == "SUPER + J")
    );

    let state = s
        .input
        .set(REMOVE, &json!({"keys": "SUPER + q"}).to_string())
        .unwrap();
    assert_eq!(state["custom"], json!([]));
    assert!(s.world.0.lock().unwrap().reloads >= 4);
}

#[test]
fn release_super_shortcut_round_trips_and_replaces_existing_bind() {
    let mut s = setup();
    {
        let mut w = s.world.0.lock().unwrap();
        w.base_binds.push((64, "SUPER_L".into(), true));
        w.binds = w.base_binds.clone();
    }
    // Non-release modifier-only bind is still rejected.
    let err = s
        .input
        .set(
            ADD,
            &json!({"keys": "Super_L", "action": "command", "command": "remya_launcher --toggle"})
                .to_string(),
        )
        .unwrap_err();
    assert!(err.starts_with("InvalidArgument:"), "{err}");

    // Lookup with release detects the existing Hyprland SUPER_L release bind.
    let lookup = s
        .input
        .lookup(&json!({"keys": "Super_L", "release": true}).to_string())
        .unwrap();
    assert_eq!(lookup["keys"], "Super_L");
    assert_eq!(lookup["release"], true);
    assert_eq!(lookup["conflicts"].as_array().unwrap().len(), 1);

    // Replacing writes unbind + release bind and verifies live readback.
    let state = s
        .input
        .set(
            ADD,
            &json!({
                "keys": "SUPER + Super_L",
                "release": true,
                "action": "command",
                "command": "remya_launcher --toggle",
                "description": "Remya: Toggle launcher",
                "replace": true
            })
            .to_string(),
        )
        .unwrap();
    assert_eq!(state["custom"][0]["keys"], "Super_L");
    assert_eq!(state["custom"][0]["release"], true);
    assert_eq!(state["disabled"][0]["keys"], "SUPER + SUPER_L");
    assert!(
        state["shortcuts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["release"] == true && item["custom"] == true)
    );
    let lua = fs::read_to_string(s.hypr.join("remya-settings/input.lua")).unwrap();
    assert!(lua.contains("hl.unbind(\"SUPER + SUPER_L\")"));
    assert!(lua.contains("release = true, description = \"Remya: Toggle launcher\""));

    let state = s
        .input
        .set(
            REMOVE,
            &json!({"keys": "Super_L", "release": true}).to_string(),
        )
        .unwrap();
    assert_eq!(state["custom"], json!([]));
}
