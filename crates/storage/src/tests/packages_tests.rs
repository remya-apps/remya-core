use super::*;

#[test]
fn package_parsers_and_root_validation_refuse_changed_selections() {
    assert_eq!(
        packages::paccache_saved("==> finished dry run: 2 candidates (disk space saved: 1.5 MiB)")
            .unwrap(),
        1572864
    );
    assert_eq!(
        packages::paccache_saved("no candidate packages found for pruning").unwrap(),
        0
    );
    assert!(packages::paccache_saved("garbage").is_err());
    let process = FakeProcess::default();
    let current = packages::orphans(&process).unwrap();
    assert_eq!(current[0].bytes, 1572864);
    assert!(packages::validate_keep(0).is_err());
    assert!(packages::validate_keep(4).is_err());
    let request = current
        .iter()
        .map(|p| packages::Package {
            name: p.name.clone(),
            version: p.version.clone(),
        })
        .collect::<Vec<_>>();
    assert!(packages::validate_packages(&request, &current).is_ok());
    let mut wrong = request.clone();
    wrong[0].version = "2".into();
    assert!(
        packages::validate_packages(&wrong, &current)
            .unwrap_err()
            .starts_with("Conflict:")
    );
    wrong[0].name = "--root".into();
    assert!(packages::validate_packages(&wrong, &current).is_err());
    assert!(packages::validate_packages(&vec![request[0].clone(); 501], &current).is_err());
    let locked = FakeProcess {
        locked: true,
        ..Default::default()
    };
    assert!(packages::remove_packages(&locked, &request).is_err());
    assert!(locked.calls.lock().unwrap().is_empty());
    assert!(packages::clean_cache(&locked, 2, false).is_err());
}

#[test]
fn privileged_commands_are_fixed_and_read_back() {
    let t = Temp::new();
    file(&t.0.join("cached.pkg.tar.zst"), b"cache");
    let process = FakeProcess {
        cache_dir: Some(t.0.clone()),
        remaining_orphan_names: (0..4_000)
            .map(|i| format!("remaining-orphan-{i}\n"))
            .collect(),
        ..Default::default()
    };
    packages::clean_cache(&process, 2, true).unwrap();
    let calls = process.calls.lock().unwrap();
    assert!(calls.contains(&(
        "/usr/bin/paccache".into(),
        vec!["-r".into(), "-k".into(), "2".into()]
    )));
    assert!(calls.contains(&(
        "/usr/bin/paccache".into(),
        vec!["-r".into(), "-u".into(), "-k".into(), "0".into()]
    )));
    assert_eq!(calls.len(), 2);
    drop(calls);
    let state = packages::cache(&process).unwrap();
    assert_eq!(state["files"], 1);
    assert_eq!(state["bytes"], 5);
    let selected = [packages::Package {
        name: "orphan".into(),
        version: "1.0-1".into(),
    }];
    packages::remove_packages(&process, &selected).unwrap();
    let calls = process.calls.lock().unwrap();
    assert_eq!(calls.last().unwrap().1, ["-Qdtq"]);
    assert_eq!(calls.iter().filter(|(_, args)| args[0] == "-Qi").count(), 1);
    drop(calls);
    assert_eq!(packages::orphans(&process).unwrap().len(), 4_000);
    assert!(
        payload::<packages::RemovePackages>(
            r#"{"packages":[{"name":"orphan","version":"1","bytes":2}]}"#
        )
        .is_err()
    );
}

#[test]
fn orphan_details_are_parsed_as_records_and_queried_in_one_batch() {
    let records = "Name : first\nVersion : 1.0-1\nInstalled Size : 1.5 MiB\n\nName : second\nVersion : 2.0-2\nInstalled Size : 2 KiB\n\n";
    let parsed = packages::installed_packages(records).unwrap();
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].name, "first");
    assert_eq!(parsed[0].version, "1.0-1");
    assert_eq!(parsed[0].bytes, 1572864);
    assert_eq!(parsed[1].name, "second");
    assert_eq!(parsed[1].version, "2.0-2");
    assert_eq!(parsed[1].bytes, 2048);
    assert!(packages::installed_packages("Name : incomplete").is_err());
    let process = FakeProcess {
        orphan_names: Some("first\nsecond\n"),
        ..Default::default()
    };
    assert_eq!(packages::orphans(&process).unwrap().len(), 2);
    assert_eq!(
        *process.calls.lock().unwrap(),
        vec![
            ("/usr/bin/pacman".into(), vec!["-Qdtq".into()]),
            (
                "/usr/bin/pacman".into(),
                vec!["-Qi".into(), "--".into(), "first".into(), "second".into()]
            )
        ]
    );
    let empty = FakeProcess {
        orphan_names: Some(""),
        ..Default::default()
    };
    assert!(packages::orphans(&empty).unwrap().is_empty());
    assert_eq!(empty.calls.lock().unwrap().len(), 1);
    let invalid = FakeProcess {
        orphan_names: Some("first\n--root\n"),
        ..Default::default()
    };
    assert!(packages::orphans(&invalid).is_err());
    assert_eq!(invalid.calls.lock().unwrap().len(), 1);
}
