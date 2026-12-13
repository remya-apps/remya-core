use super::*;
use std::sync::{Arc, Mutex};
#[derive(Default)]
struct Machine {
    values: Defaults,
    fail_read: bool,
    fail_type: String,
    wrong_readback: bool,
    writes: usize,
}
struct Fake(Arc<Mutex<Machine>>);
impl Desktop for Fake {
    fn applications(&self) -> Result<Vec<Application>, String> {
        if self.0.lock().unwrap().fail_read {
            return Err("offline".into());
        }
        Ok(["a.desktop", "b.desktop"]
            .into_iter()
            .map(|id| Application {
                id: id.into(),
                name: id.into(),
                icon: None,
                types: GROUPS
                    .iter()
                    .flat_map(|(_, _, ts)| ts.iter().map(|s| s.to_string()))
                    .collect(),
            })
            .collect())
    }
    fn types(&self) -> BTreeSet<String> {
        BTreeSet::new()
    }
    fn default(&self, t: &str) -> Result<String, String> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .values
            .get(t)
            .cloned()
            .unwrap_or_default())
    }
    fn set(&self, t: &str, a: &str) -> Result<(), String> {
        let mut m = self.0.lock().unwrap();
        m.writes += 1;
        if m.fail_type == t {
            return Err("denied".into());
        }
        if !m.wrong_readback {
            m.values.insert(t.into(), a.into());
        }
        Ok(())
    }
    fn reset_defaults(&self) -> Result<(), String> {
        self.0.lock().unwrap().values.clear();
        Ok(())
    }
}
fn payload(a: &str) -> String {
    json!({"application":a}).to_string()
}
fn denied(_: &Path, _: &[u8]) -> Result<(), String> {
    Err("read-only configuration".into())
}
#[test]
fn initializes_from_system_and_resolves_both_directions_without_losing_failures() {
    assert!(validate_type("audio/AMR").is_ok());
    let extensions = extension_map();
    assert!(
        extensions
            .get("image/jpeg")
            .is_some_and(|exts| exts.contains(".jpg") && exts.contains(".jpeg"))
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("apps.toml");
    let machine = Arc::new(Mutex::new(Machine::default()));
    let mut manager = DefaultApps::new(Fake(machine.clone()), file.clone());
    machine.lock().unwrap().fail_read = true;
    assert!(manager.refresh().is_err());
    assert!(!file.exists());
    machine.lock().unwrap().fail_read = false;
    machine
        .lock()
        .unwrap()
        .values
        .insert("text/plain".into(), "a.desktop".into());
    manager.refresh().unwrap();
    manager.manage().unwrap();
    assert_eq!(machine.lock().unwrap().writes, 0);
    assert_eq!(manager.state()["saved"]["text/plain"], "a.desktop");
    machine
        .lock()
        .unwrap()
        .values
        .insert("text/plain".into(), "b.desktop".into());
    manager.refresh().unwrap();
    assert!(!manager.conflict());
    assert_eq!(manager.state()["saved"]["text/plain"], "b.desktop");
    assert_eq!(machine.lock().unwrap().writes, 0);
    machine.lock().unwrap().values.remove("text/plain");
    manager.refresh().unwrap();
    assert!(manager.conflict());
    manager.resolve("settings").unwrap();
    assert!(!manager.conflict());
    assert_eq!(machine.lock().unwrap().values["text/plain"], "b.desktop");
    machine
        .lock()
        .unwrap()
        .values
        .insert("text/plain".into(), "b.desktop".into());
    manager.resolve("system").unwrap();
    assert_eq!(manager.state()["saved"]["text/plain"], "b.desktop");
    manager.writer = denied;
    assert!(manager.set(IDS[7], &payload("a.desktop")).is_err());
    assert!(manager.conflict());
    assert_eq!(manager.state()["saved"]["text/plain"], "b.desktop");
    assert!(
        manager.state()["error"]
            .as_str()
            .unwrap()
            .contains("read-only")
    );
    assert!(manager.resolve("system").is_err());
    assert!(manager.conflict());
    manager.writer = atomic_write;
    manager.resolve("system").unwrap();
    let valid = fs::read_to_string(&file).unwrap();
    fs::write(&file, "invalid [").unwrap();
    assert!(manager.refresh().is_err());
    assert!(!manager.state()["writable"].as_bool().unwrap());
    assert_eq!(manager.state()["saved"]["text/plain"], "a.desktop");
    fs::write(file, valid).unwrap();
    manager.refresh().unwrap();
    assert!(
        manager
            .set(
                TYPE_SEARCH,
                r#"{"application":"../../evil.desktop","types":["text/plain"]}"#
            )
            .is_err()
    );
    assert!(
        manager
            .set(
                TYPE_SEARCH,
                r#"{"application":"a.desktop","types":["invalid"]}"#
            )
            .is_err()
    );
    assert!(
        manager
            .set(
                TYPE_SEARCH,
                r#"{"application":"a.desktop","types":["application/unknown"]}"#
            )
            .is_err()
    );
    assert!(
        manager
            .set(
                IDS[2],
                r#"{"application":"a.desktop","types":["text/plain"]}"#
            )
            .is_err()
    );
}
#[test]
fn batch_failure_restores_known_defaults_and_reports_unset_and_wrong_readback() {
    let dir = tempfile::tempdir().unwrap();
    let machine = Arc::new(Mutex::new(Machine::default()));
    for t in ["x-scheme-handler/http", "x-scheme-handler/https"] {
        machine
            .lock()
            .unwrap()
            .values
            .insert(t.into(), "a.desktop".into());
    }
    let mut manager = DefaultApps::new(Fake(machine.clone()), dir.path().join("apps.toml"));
    manager.refresh().unwrap();
    machine.lock().unwrap().fail_type = "x-scheme-handler/https".into();
    assert!(
        manager
            .set(IDS[2], &payload("b.desktop"))
            .unwrap_err()
            .contains("denied")
    );
    assert_eq!(
        machine.lock().unwrap().values["x-scheme-handler/http"],
        "a.desktop"
    );
    assert!(!manager.conflict());
    machine
        .lock()
        .unwrap()
        .values
        .remove("x-scheme-handler/http");
    manager.resolve("system").unwrap();
    assert!(
        manager
            .set(IDS[2], &payload("b.desktop"))
            .unwrap_err()
            .contains("incomplete rollback")
    );
    assert!(manager.conflict());
    assert_eq!(manager.state()["saved"]["x-scheme-handler/http"], "");
    machine
        .lock()
        .unwrap()
        .values
        .insert("text/plain".into(), "b.desktop".into());
    manager.refresh().unwrap();
    assert_eq!(manager.state()["saved"]["text/plain"], "b.desktop");
    assert!(manager.resolve("settings").unwrap_err().contains("unset"));
    assert!(manager.conflict());
    manager.resolve("system").unwrap();
    machine.lock().unwrap().fail_type.clear();
    machine.lock().unwrap().values.remove("text/plain");
    manager.resolve("system").unwrap();
    machine.lock().unwrap().wrong_readback = true;
    assert!(
        manager
            .set(IDS[7], &payload("a.desktop"))
            .unwrap_err()
            .contains("readback")
    );
    assert_eq!(manager.state()["saved"]["text/plain"], "");
}

#[test]
fn refresh_only_adopts_identified_managed_handlers_after_a_successful_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("defaults.toml");
    let machine = Arc::new(Mutex::new(Machine::default()));
    let mut manager = DefaultApps::new(Fake(machine.clone()), path.clone());
    let original = Defaults::from([
        ("text/plain".into(), "old.desktop".into()),
        ("text/tcl".into(), "old.desktop".into()),
        ("text/x-tex".into(), "old.desktop".into()),
    ]);
    manager.persist(&original).unwrap();
    let bytes = fs::read(&path).unwrap();
    machine.lock().unwrap().values = Defaults::from([
        ("text/plain".into(), "a.desktop".into()),
        ("text/tcl".into(), "unknown.desktop".into()),
        ("application/pdf".into(), "b.desktop".into()),
    ]);
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();
    assert!(manager.refresh().is_err());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(manager.saved.as_ref(), Some(&original));
    assert_eq!(manager.state()["writable"], false);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    manager.refresh().unwrap();
    let mut expected = original;
    expected.insert("text/plain".into(), "a.desktop".into());
    let persisted: Config = toml::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(persisted.defaults, expected);
    assert!(manager.conflict());
    assert_eq!(machine.lock().unwrap().writes, 0);
    manager.writer = denied;
    manager.refresh().unwrap();
}
