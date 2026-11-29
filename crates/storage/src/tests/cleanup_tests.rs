use super::*;

#[test]
fn policy_uses_latest_access_or_modify_time_and_trashes_downloads() {
    let t = Temp::new();
    let roots = t.roots();
    let trash = FakeTrash::default();
    let at = 100 * 86400;
    for (path, access) in [
        (roots.cache.join("old"), 1),
        (roots.cache.join("recent"), at),
        (roots.home.join("Downloads/old"), 1),
    ] {
        file(&path, &vec![1; 4096]);
        let f = fs::File::options().write(true).open(&path).unwrap();
        f.set_times(
            fs::FileTimes::new()
                .set_modified(UNIX_EPOCH + Duration::from_secs(1))
                .set_accessed(UNIX_EPOCH + Duration::from_secs(access)),
        )
        .unwrap();
    }
    trash
        .items
        .lock()
        .unwrap()
        .extend([trash_entry("old", 1, 50), trash_entry("new", at as i64, 60)]);
    let mut prefs = Prefs::default();
    prefs.automatic.downloads_days = 30;
    let run = cleanup::policy(&roots, &prefs, &trash, at);
    assert!(run.error.is_none());
    assert!(run.freed_bytes >= 50);
    assert!(!roots.cache.join("old").exists());
    assert!(roots.cache.join("recent").exists());
    assert!(roots.home.join("Downloads/old.trashed").exists());
    assert_eq!(trash.list().unwrap().items.len(), 1);
    assert_eq!(trash.moved.lock().unwrap().len(), 1);
}
#[test]
fn schedule_and_strict_preferences_retain_invalid_files() {
    let t = Temp::new();
    let path = t.0.join("cleanup.toml");
    let mut p = Prefs::load(&path).unwrap();
    assert!(!p.automatic.enabled);
    assert_eq!(p.automatic.downloads_days, 0);
    p.automatic.enabled = true;
    p.last_run = Some(cleanup::LastRun {
        at: 100,
        ..Default::default()
    });
    for (frequency, days) in [
        ("daily", 1),
        ("weekly", 7),
        ("monthly", 30),
        ("low-space", 1),
    ] {
        p.automatic.frequency = frequency.into();
        assert!(!p.due(100 + days * 86400 - 1, 1, 100));
        assert!(p.due(100 + days * 86400, 1, 100));
    }
    assert!(!p.due(9999999, 20, 100));
    p.save(&path).unwrap();
    let valid = fs::read_to_string(&path).unwrap();
    assert!(Prefs::load(&path).is_ok());
    fs::write(&path, format!("{valid}\nunknown = 3\n")).unwrap();
    assert!(Prefs::load(&path).is_err());
    let before = fs::read_to_string(&path).unwrap();
    let storage = Storage::new(
        t.roots(),
        path.clone(),
        Arc::new(FakeDisks::default()),
        Arc::new(FakeTrash::default()),
        Arc::new(FakeProcess::default()),
    );
    assert!(storage.set("cleanup.auto", "true").is_err());
    assert_eq!(before, fs::read_to_string(path).unwrap());
    assert!(p.change("cleanup.auto-cache", "1").is_err());
    assert!(payload::<Empty>("{\"extra\":true}").is_err());
}
#[test]
fn cache_and_open_allowlists_reject_traversals_and_symlink_ancestors() {
    let t = Temp::new();
    let roots = t.roots();
    file(&roots.cache.join("app/a"), b"keep");
    symlink("/", roots.cache.join("link")).unwrap();
    for name in ["", ".", "..", "../app", "/etc"] {
        assert!(!cleanup::valid_folder(name));
    }
    assert!(cleanup::checked_path(&roots.cache, &roots.cache.join("link/etc/passwd")).is_err());
    let s = Storage::new(
        roots.clone(),
        t.0.join("cleanup.toml"),
        Arc::new(FakeDisks::default()),
        Arc::new(FakeTrash::default()),
        Arc::new(FakeProcess::default()),
    );
    assert!(s.set("storage.open", r#"{"path":"/etc"}"#).is_err());
    assert!(
        s.set("storage.mount", r#"{"volume":"/fake","action":"mount"}"#)
            .is_err()
    );
    assert!(
        s.set("storage.label", r#"{"volume":"/fake","label":"bad/name"}"#)
            .is_err()
    );
    {
        let mut i = s.inner.lock().unwrap();
        i.scan = scan::scan(&roots, |_| {});
    }
    assert!(allowed_open(&s.inner.lock().unwrap(), &roots.cache));
    let children = s.inner.lock().unwrap().scan.cache.clone();
    assert!(cleanup::remove_cache(&roots, &["../app".into()], &children).is_err());
    cleanup::remove_cache(&roots, &["app".into()], &children).unwrap();
    assert!(!roots.cache.join("app").exists());
}

#[test]
fn expired_trash_is_purged_once_and_only_success_counts_as_freed() {
    let t = Temp::new();
    let mut prefs = Prefs::default();
    prefs.automatic.cache_days = 0;
    for fail in [false, true] {
        let trash = FakeTrash {
            fail_purge: fail,
            ..Default::default()
        };
        trash.items.lock().unwrap().extend([
            trash_entry("old-a", 1, 50),
            trash_entry("old-b", 1, 70),
            trash_entry("recent", 100 * 86400, 90),
            trash_entry("undated", -1, 100),
        ]);
        let run = cleanup::policy(&t.roots(), &prefs, &trash, 100 * 86400);
        assert_eq!(trash.lists.load(Ordering::Relaxed), 1);
        assert_eq!(*trash.purges.lock().unwrap(), vec![vec!["old-a", "old-b"]]);
        assert_eq!(run.freed_bytes, if fail { 0 } else { 120 });
        assert_eq!(run.error.is_some(), fail);
    }
}

#[test]
fn trash_listing_skips_missing_metadata_and_purges_only_readable_items() {
    let t = Temp::new();
    let info = t.0.join("info");
    let good = info.join("good.trashinfo");
    let broken = info.join("broken.trashinfo");
    file(&good, b"[Trash Info]\nPath=/original/good\n");
    file(&broken, b"[Trash Info]\nPath=/original/broken\n");
    file(&t.0.join("files/good"), b"contents");
    let mut good_entry = trash_entry("good", 1, 0).item;
    good_entry.id = good.clone().into_os_string();
    let mut broken_entry = trash_entry("broken", 1, 0).item;
    broken_entry.id = broken.clone().into_os_string();
    let listing = cleanup::TrashListing::read(vec![broken_entry, good_entry]);
    assert_eq!(listing.broken, 1);
    assert_eq!(listing.items.len(), 1);
    assert_eq!(listing.items[0].bytes, 8);
    cleanup::RealTrash.purge(&listing.items).unwrap();
    assert!(!good.exists());
    assert!(!t.0.join("files/good").exists());
    assert!(broken.exists());
}
