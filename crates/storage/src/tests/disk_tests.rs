use super::*;

#[test]
fn udisks_fixture_resolves_luks_and_protects_system_volumes() {
    let fake = FakeDisks {
        objects: Mutex::new(objects()),
        ..Default::default()
    };
    let drives = disks::parse(&fake.objects().unwrap(), Path::new("/home"));
    assert_eq!(drives.len(), 1);
    assert_eq!(drives[0].volumes.len(), 2);
    let clear = drives[0].volumes.iter().find(|v| v.id == "/clear").unwrap();
    assert_eq!(clear.offset, 100);
    assert_eq!(clear.number, 1);
    assert_eq!(json!(clear)["encryption"], "unlocked");
    assert!(clear.system);
    assert!(!clear.can_unmount);
    assert!(
        disks::operate(
            &fake,
            Path::new("/home"),
            "storage.mount",
            r#"{"volume":"/clear","action":"unmount"}"#
        )
        .is_err()
    );
    assert!(
        disks::operate(
            &fake,
            Path::new("/home"),
            "storage.eject",
            r#"{"drive":"/drive","action":"eject"}"#
        )
        .is_err()
    );
    assert!(fake.calls.lock().unwrap().is_empty());
    assert!(
        disks::operate(
            &fake,
            Path::new("/home"),
            "storage.label",
            r#"{"volume":"/clear","label":"New"}"#
        )
        .is_ok()
    );
    assert!(!disks::valid_label(&"a".repeat(256)));
    assert!(!disks::valid_label("bad\n"));
}
#[test]
fn udisks_reports_locked_container_without_claiming_other_volumes_are_unencrypted() {
    let mut objects = objects();
    objects.remove("/clear");
    let drives = disks::parse(&objects, Path::new("/home"));
    let volumes = &drives[0].volumes;
    let part = volumes.iter().find(|v| v.id == "/part").unwrap();
    let swap = volumes.iter().find(|v| v.id == "/swap").unwrap();
    assert_eq!(json!(part)["encryption"], "locked");
    assert_eq!(json!(swap)["encryption"], Value::Null);
}

#[test]
fn loop_devices_need_backing_files_and_are_not_ejectable() {
    let fixture:disks::Objects=serde_json::from_value(json!({
        "/loop": {"org.freedesktop.UDisks2.Block":{"Drive":"/","IdType":"ext4","Size":100},"org.freedesktop.UDisks2.Loop":{"BackingFile":[47,116,101,115,116,0]},"org.freedesktop.UDisks2.Filesystem":{}},
        "/empty": {"org.freedesktop.UDisks2.Block":{"Drive":"/","IdType":"ext4","Size":100},"org.freedesktop.UDisks2.Loop":{"BackingFile":[0]},"org.freedesktop.UDisks2.Filesystem":{}}
    })).unwrap();
    let drives = disks::parse(&fixture, Path::new("/home"));
    assert_eq!(drives.len(), 1);
    assert_eq!(drives[0].volumes.len(), 1);
    assert!(!drives[0].can_power_off);
    assert!(!drives[0].ejectable);
}

#[test]
fn mount_readback_and_eject_unmount_order_use_reported_objects_only() {
    let mut objects = objects();
    objects.remove("/swap");
    objects
        .get_mut("/clear")
        .unwrap()
        .get_mut("org.freedesktop.UDisks2.Filesystem")
        .unwrap()
        .insert("MountPoints".into(), json!([]));
    let fake = FakeDisks {
        objects: Mutex::new(objects),
        ..Default::default()
    };
    let drives = disks::operate(
        &fake,
        Path::new("/home"),
        "storage.mount",
        r#"{"volume":"/clear","action":"mount"}"#,
    )
    .unwrap();
    assert!(!drives[0].volumes[0].mount_points.is_empty());
    disks::operate(
        &fake,
        Path::new("/home"),
        "storage.eject",
        r#"{"drive":"/drive","action":"eject"}"#,
    )
    .unwrap();
    assert_eq!(
        *fake.calls.lock().unwrap(),
        vec!["Filesystem.Mount", "Filesystem.Unmount", "Drive.Eject"]
    );
}

#[test]
fn ignored_system_blocks_still_protect_the_physical_drive() {
    let mut objects = objects();
    objects.remove("/swap");
    objects
        .get_mut("/clear")
        .unwrap()
        .get_mut("org.freedesktop.UDisks2.Filesystem")
        .unwrap()
        .insert("MountPoints".into(), json!([]));
    objects
        .get_mut("/ignored")
        .unwrap()
        .get_mut("org.freedesktop.UDisks2.Filesystem")
        .unwrap()
        .insert("MountPoints".into(), json!(["/"]));
    let fake = FakeDisks {
        objects: Mutex::new(objects),
        ..Default::default()
    };
    assert!(
        disks::operate(
            &fake,
            Path::new("/home"),
            "storage.eject",
            r#"{"drive":"/drive","action":"power-off"}"#
        )
        .is_err()
    );
    assert!(fake.calls.lock().unwrap().is_empty());
}
