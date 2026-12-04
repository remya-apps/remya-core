use super::*;

#[test]
fn constructor_is_lazy_and_worker_completes_without_holding_state() {
    let t = Temp::new();
    file(&t.0.join("Documents/test"), b"data");
    let s = Storage::new(
        t.roots(),
        t.0.join("cleanup.toml"),
        Arc::new(FakeDisks::default()),
        Arc::new(FakeTrash::default()),
        Arc::new(FakeProcess::default()),
    );
    assert!(!s.inner.lock().unwrap().started);
    assert!(s.state("storage")["usage"]["scanned_at"].is_null());
    s.read("storage");
    for _ in 0..100 {
        if !s.busy() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!s.busy());
    assert!(s.state("storage")["usage"]["scanned_at"].is_number());
    assert!(s.take_dirty());
    assert!(!s.take_dirty());
}

#[test]
fn run_now_works_when_disabled_and_external_invalid_policy_is_retained() {
    let t = Temp::new();
    let config = t.0.join("cleanup.toml");
    let trash = Arc::new(FakeTrash::default());
    trash.items.lock().unwrap().push(trash_entry("old", 1, 30));
    let s = Storage::new(
        t.roots(),
        config.clone(),
        Arc::new(FakeDisks::default()),
        trash.clone(),
        Arc::new(FakeProcess::default()),
    );
    assert!(s.set("cleanup.run-now", "{}").is_ok());
    for _ in 0..100 {
        if !s.busy() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!s.busy());
    assert!(trash.list().unwrap().items.is_empty());
    let prefs = Prefs::load(&config).unwrap();
    assert!(!prefs.automatic.enabled);
    assert_eq!(prefs.last_run.unwrap().freed_bytes, 30);
    fs::write(&config, "broken [").unwrap();
    assert!(s.set("cleanup.auto", "true").is_err());
    assert_eq!(fs::read_to_string(&config).unwrap(), "broken [");
    assert_eq!(s.state("cleanup")["writable"], false);
}

#[test]
fn empty_trash_purges_the_listed_batch_without_relisting_it() {
    let t = Temp::new();
    let trash = Arc::new(FakeTrash::default());
    trash
        .items
        .lock()
        .unwrap()
        .extend([trash_entry("a", 1, 20), trash_entry("b", 2, 30)]);
    let storage = Storage::new(
        t.roots(),
        t.0.join("cleanup.toml"),
        Arc::new(FakeDisks::default()),
        trash.clone(),
        Arc::new(FakeProcess::default()),
    );
    assert!(
        storage
            .set("cleanup.trash", r#"{"action":"empty"}"#)
            .is_ok()
    );
    for _ in 0..100 {
        if !storage.busy() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!storage.busy());
    assert_eq!(*trash.purges.lock().unwrap(), vec![vec!["a", "b"]]);
    // One initial list and one readback after the action.
    assert_eq!(trash.lists.load(Ordering::Relaxed), 2);
    assert_eq!(storage.state("cleanup")["trash"]["items"], 0);
}
#[test]
fn background_refresh_is_coalesced_and_does_not_block_user_sets() {
    use std::sync::mpsc;
    struct PausedDisks {
        entered: mpsc::SyncSender<()>,
        resume: Mutex<mpsc::Receiver<()>>,
    }
    impl Disks for PausedDisks {
        fn objects(&self) -> Result<disks::Objects, String> {
            self.entered.send(()).map_err(|e| e.to_string())?;
            self.resume
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5))
                .map_err(|e| e.to_string())?;
            Ok(disks::Objects::new())
        }
        fn call(&self, _: &str, _: &str, _: &str, _: Option<&str>) -> Result<(), String> {
            Ok(())
        }
        fn open(&self, _: &Path) -> Result<(), String> {
            Ok(())
        }
    }
    let t = Temp::new();
    let (entered_tx, entered_rx) = mpsc::sync_channel(1);
    let (resume_tx, resume_rx) = mpsc::channel();
    let storage = Storage::new(
        t.roots(),
        t.0.join("cleanup.toml"),
        Arc::new(PausedDisks {
            entered: entered_tx,
            resume: Mutex::new(resume_rx),
        }),
        Arc::new(FakeTrash::default()),
        Arc::new(FakeProcess::default()),
    );
    storage.inner.lock().unwrap().started = true;
    assert_eq!(storage.read("storage")["busy"], false);
    entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    for _ in 0..20 {
        assert_eq!(storage.read("cleanup")["writable"], true);
    }
    assert!(entered_rx.try_recv().is_err());
    assert!(storage.inner.lock().unwrap().refreshing);
    let state = storage.set("cleanup.auto", "true").unwrap();
    assert_eq!(state["busy"], false);
    assert_eq!(state["automatic"]["enabled"], true);
    resume_tx.send(()).unwrap();
    for _ in 0..100 {
        if !storage.inner.lock().unwrap().refreshing {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!storage.inner.lock().unwrap().refreshing);
    assert!(!storage.busy());
    assert_eq!(storage.state("cleanup")["automatic"]["enabled"], true);
}

#[test]
fn trash_state_reports_broken_count_and_only_list_failure_is_an_error() {
    let t = Temp::new();
    for fail_list in [false, true] {
        let trash = Arc::new(FakeTrash {
            broken: 2,
            fail_list,
            ..Default::default()
        });
        trash
            .items
            .lock()
            .unwrap()
            .push(trash_entry("readable", 1, 40));
        let storage = Storage::new(
            t.roots(),
            t.0.join("cleanup.toml"),
            Arc::new(FakeDisks::default()),
            trash,
            Arc::new(FakeProcess::default()),
        );
        storage.refresh();
        let state = storage.state("cleanup");
        if fail_list {
            assert_eq!(state["trash"], json!({"error":"Cannot list trash"}));
        } else {
            assert_eq!(state["trash"], json!({"items":1,"bytes":40,"broken":2}));
        }
    }
}
