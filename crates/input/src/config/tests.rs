use super::*;

fn sample() -> File {
    File {
        options: BTreeMap::from([
            ("mouse.pointer-speed".into(), json!(0.25)),
            ("touchpad.tap-to-click".into(), json!(false)),
            ("mouse.acceleration".into(), json!("flat")),
        ]),
        disabled: vec!["SUPER + J".into()],
        shortcuts: vec![
            Shortcut {
                keys: "SUPER + Return".into(),
                action: "command".into(),
                command: "foot -e \"htop\"".into(),
                description: "Open \\ monitor".into(),
                release: false,
            },
            Shortcut {
                keys: "Super_L".into(),
                action: "command".into(),
                command: "remya_launcher --toggle".into(),
                description: "Remya: Toggle launcher".into(),
                release: true,
            },
            Shortcut {
                keys: "Super_R".into(),
                action: "command".into(),
                command: "remya_launcher --toggle".into(),
                release: true,
                ..Shortcut::default()
            },
            Shortcut {
                keys: "SUPER + q".into(),
                action: "close".into(),
                ..Shortcut::default()
            },
        ],
        ..File::default()
    }
}

#[test]
fn workspace_rules_read_back_and_stay_in_the_desktop_file() {
    let file = File {
        options: BTreeMap::from([("workspaces.center-on".into(), json!(0))]),
        rules: vec![
            WorkspaceRule {
                workspace: "1".into(),
                monitor: "DP-1".into(),
                default: true,
                persistent: true,
                default_name: "Web \"main\"".into(),
            },
            WorkspaceRule {
                workspace: "special:notes".into(),
                ..WorkspaceRule::default()
            },
        ],
        ..File::default()
    };
    let text = render(&DESKTOP, &file);
    assert!(text.contains(
        "hl.workspace_rule({ workspace = \"1\", monitor = \"DP-1\", default = true, persistent = true, default_name = \"Web \\\"main\\\"\" })"
    ));
    assert!(text.contains("hl.workspace_rule({ workspace = \"special:notes\" })"));
    assert_eq!(parse(&DESKTOP, &text).unwrap(), file);
    assert!(parse(&INPUT, &text).is_err());
    for foreign in [
        "hl.workspace_rule({ workspace = \"1\", gaps_in = 5 })\n",
        "hl.workspace_rule({ persistent = true, workspace = \"1\" })\n",
        "hl.workspace_rule({ workspace = \"1\", persistent = false })\n",
        "hl.workspace_rule({ workspace = \"1\" }) os.exit()\n",
        "hl.workspace_rule({ workspace = \"1\" .. x })\n",
    ] {
        assert!(parse(&DESKTOP, foreign).is_err(), "{foreign}");
    }
}

#[test]
fn rendered_files_read_back_exactly() {
    let text = render(&INPUT, &sample());
    assert!(text.contains("hl.config({ input = { touchpad = { tap_to_click = false } } })"));
    assert!(text.contains(
        "hl.bind(\"Super_L\", hl.dsp.exec_cmd(\"remya_launcher --toggle\"), { release = true, description = \"Remya: Toggle launcher\" })"
    ));
    assert!(text.contains(
        "hl.bind(\"Super_R\", hl.dsp.exec_cmd(\"remya_launcher --toggle\"), { release = true })"
    ));
    assert!(text.find("hl.unbind").unwrap() < text.find("hl.bind").unwrap());
    assert_eq!(parse(&INPUT, &text).unwrap(), sample());
    assert_eq!(parse(&INPUT, "").unwrap(), File::default());
}

#[test]
fn foreign_lua_is_refused() {
    for text in [
        "os.execute(\"rm -rf ~\")\n",
        "hl.config({ input = { sensitivity = 0.2 } }) os.exit()\n",
        "hl.bind(\"SUPER + K\", function() end)\n",
        "hl.bind(\"SUPER + K\", hl.dsp.exec_cmd(\"a\" .. \"b\"))\n",
        // Layouts are written only together with their variants.
        "hl.config({ input = { kb_layout = \"de\" } })\n",
        "hl.config({ input = { kb_file = \"/tmp/x\" } })\n",
    ] {
        assert!(parse(&INPUT, text).is_err(), "{text}");
    }
}

#[test]
fn values_are_validated_by_kind() {
    let speed = option("mouse.pointer-speed").unwrap();
    assert_eq!(speed.validate(&json!(0.12345)).unwrap(), json!(0.123));
    assert!(speed.validate(&json!(2)).is_err());
    let accel = option("mouse.acceleration").unwrap();
    assert!(accel.validate(&json!("custom 1 2")).is_err());
    assert_eq!(accel.observed(&json!("[[EMPTY]]")), json!(""));
    assert_eq!(
        option("touchpad.swipe-distance").unwrap().name,
        "gestures:workspace_swipe_distance"
    );
}

#[test]
fn keyboard_accessibility_and_magnifier_options_round_trip_in_their_groups() {
    for (group, values) in [
        (
            &INPUT,
            [
                (
                    "accessibility-keyboard.compositor-numlock-by-default",
                    json!(true),
                ),
                (
                    "accessibility-keyboard.compositor-repeat-delay",
                    json!(2000),
                ),
                ("accessibility-keyboard.compositor-repeat-rate", json!(0)),
                (
                    "accessibility-keyboard.compositor-resolve-binds-by-sym",
                    json!(true),
                ),
            ],
        ),
        (
            &DESKTOP,
            [
                ("magnifier.zoom-factor", json!(2.25)),
                ("magnifier.zoom-detached-camera", json!(false)),
                ("magnifier.zoom-rigid", json!(true)),
                ("magnifier.zoom-disable-aa", json!(false)),
            ],
        ),
    ] {
        let file = File {
            options: values.into_iter().map(|(id, v)| (id.into(), v)).collect(),
            ..File::default()
        };
        assert_eq!(parse(group, &render(group, &file)).unwrap(), file);
    }
    assert!(
        INPUT
            .option("accessibility-keyboard.compositor-repeat-rate")
            .unwrap()
            .validate(&json!(201))
            .is_err()
    );
    assert!(
        DESKTOP
            .option("magnifier.zoom-factor")
            .unwrap()
            .validate(&json!(0.99))
            .is_err()
    );
}

#[test]
fn require_block_is_added_once_and_guarded() {
    let main = "hl.config({})";
    let added = with_block(&INPUT, main).unwrap().unwrap();
    assert!(added.ends_with(&INPUT.block()) && added.starts_with("hl.config({})\n"));
    assert_eq!(with_block(&INPUT, &added).unwrap(), None);
    assert!(with_block(&INPUT, &added.replace("require", "-- require")).is_err());
    // Each group keeps its own block beside the others.
    let both = with_block(&DESKTOP, &added).unwrap().unwrap();
    assert!(both.contains("require(\"remya-settings.desktop\")"));
    assert_eq!(with_block(&INPUT, &both).unwrap(), None);
}

#[test]
fn desktop_colors_and_shortcut_refusal() {
    let color = DESKTOP.option("background.fallback-color").unwrap();
    assert_eq!(color.validate(&json!("#1E1E2E")).unwrap(), json!("#1e1e2e"));
    assert!(color.validate(&json!("red")).is_err());
    assert_eq!(color.observed(&json!("ff141318")), json!("#141318"));
    let file = File {
        options: BTreeMap::from([
            ("background.fallback-color".into(), json!("#141318")),
            ("background.blur-passes".into(), json!(3)),
        ]),
        ..File::default()
    };
    let text = render(&DESKTOP, &file);
    assert!(text.contains("hl.config({ misc = { background_color = \"rgba(141318ff)\" } })"));
    assert_eq!(parse(&DESKTOP, &text).unwrap(), file);
    assert!(parse(&DESKTOP, "hl.bind(\"SUPER + Q\", hl.dsp.window.close())\n").is_err());
    assert!(parse(&INPUT, &text).is_err());
}

#[test]
fn compositor_font_and_bell_validate_and_read_back() {
    let font = DESKTOP.option("fonts.compositor-family").unwrap();
    assert_eq!(
        font.validate(&json!(" Noto Sans ")).unwrap(),
        json!("Noto Sans")
    );
    assert!(font.validate(&json!("   ")).is_err());
    assert!(font.validate(&json!("Noto\nSans")).is_err());
    let bell = DESKTOP.option("sound.compositor-bell").unwrap();
    assert_eq!(bell.validate(&json!("default")).unwrap(), json!("default"));
    assert_eq!(bell.validate(&json!("")).unwrap(), json!("none"));
    assert_eq!(
        bell.validate(&json!(
            "/usr/share/sounds/ocean/stereo/bell-window-system.oga"
        ))
        .unwrap(),
        json!("/usr/share/sounds/ocean/stereo/bell-window-system.oga")
    );
    for bad in ["beep", "relative.wav", "/tmp/bell.mp3"] {
        assert!(bell.validate(&json!(bad)).is_err(), "{bad}");
    }
    let file = File {
        options: BTreeMap::from([
            ("fonts.compositor-family".into(), json!("Noto Sans")),
            ("sound.compositor-bell".into(), json!("/tmp/bell.ogg")),
        ]),
        ..File::default()
    };
    let text = render(&DESKTOP, &file);
    assert!(text.contains("hl.config({ misc = { font_family = \"Noto Sans\" } })"));
    assert!(text.contains("hl.config({ misc = { bell_sound = \"/tmp/bell.ogg\" } })"));
    assert_eq!(parse(&DESKTOP, &text).unwrap(), file);
    assert!(parse(&DESKTOP, "hl.config({ misc = { font_family = \"\" } })\n").is_err());
    assert!(
        parse(
            &DESKTOP,
            "hl.config({ misc = { bell_sound = \"relative.wav\" } })\n"
        )
        .is_err()
    );
}

#[test]
fn translucent_colors_and_offsets_read_back() {
    let border = DESKTOP.option("window-appearance.active-border").unwrap();
    assert_eq!(border.path(), ["general", "col", "active_border"]);
    assert_eq!(
        border.validate(&json!("#0DB7D4")).unwrap(),
        json!("#0db7d4ff")
    );
    assert!(border.validate(&json!("#0db7d4f")).is_err());
    // Hyprland reports AARRGGBB gradients; the first color is used.
    assert_eq!(border.observed(&json!("77938e9d 0deg")), json!("#938e9d77"));
    assert_eq!(
        border.observed(&json!("ff00ff00 ff0000ff 45deg")),
        json!("#00ff00ff")
    );
    let offset = DESKTOP.option("window-appearance.shadow-offset").unwrap();
    assert_eq!(offset.observed(&json!([0.0, 4.0])), json!([0, 4]));
    assert!(offset.validate(&json!([0, 400])).is_err());
    let file = File {
        options: BTreeMap::from([
            ("window-appearance.active-border".into(), json!("#938e9d77")),
            ("window-appearance.shadow-offset".into(), json!([-2, 4])),
        ]),
        ..File::default()
    };
    let text = render(&DESKTOP, &file);
    assert!(
        text.contains("hl.config({ general = { col = { active_border = \"rgba(938e9d77)\" } } })")
    );
    assert!(text.contains("hl.config({ decoration = { shadow = { offset = { -2, 4 } } } })"));
    assert_eq!(parse(&DESKTOP, &text).unwrap(), file);
}

#[test]
fn gaps_accept_one_or_four_sides_and_read_back() {
    let gaps = DESKTOP.option("multitasking.gaps-out").unwrap();
    assert_eq!(gaps.validate(&json!([6, 6, 6, 6])).unwrap(), json!(6));
    assert_eq!(
        gaps.validate(&json!([4, 8, 4, 8])).unwrap(),
        json!([4, 8, 4, 8])
    );
    assert!(gaps.validate(&json!([1, 2, 3])).is_err());
    assert!(gaps.validate(&json!(-1)).is_err());
    assert_eq!(gaps.observed(&json!("4 4 4 4")), json!(4));
    assert_eq!(gaps.observed(&json!("4 8 4 8")), json!([4, 8, 4, 8]));
    let file = File {
        options: BTreeMap::from([
            ("multitasking.gaps-in".into(), json!(5)),
            ("multitasking.gaps-out".into(), json!([10, 20, 30, 40])),
            ("multitasking.layout".into(), json!("master")),
        ]),
        ..File::default()
    };
    let text = render(&DESKTOP, &file);
    assert!(text.contains("hl.config({ general = { gaps_in = 5 } })"));
    assert!(text.contains(
        "hl.config({ general = { gaps_out = { top = 10, right = 20, bottom = 30, left = 40 } } })"
    ));
    assert_eq!(parse(&DESKTOP, &text).unwrap(), file);
    assert!(
        parse(
            &DESKTOP,
            "hl.config({ general = { gaps_out = { top = 1, left = 2 } } })\n"
        )
        .is_err()
    );
}
