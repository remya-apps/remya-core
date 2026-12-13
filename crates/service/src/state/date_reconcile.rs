use super::*;

#[derive(serde::Deserialize)]
struct DatePreferences {
    timezone: String,
    ntp: bool,
    time_servers: Vec<String>,
}

const PREFERENCES: &[&str] = &["timezone", "ntp", "time_servers"];

impl State {
    pub(super) fn refresh_date(&mut self) -> Result<clock::DateTimeState, String> {
        self.refresh_date_with(true, clock::read_date_time, clock::is_valid_timezone)
    }

    pub(super) fn observe_date(&mut self) -> Result<clock::DateTimeState, String> {
        self.refresh_date_with(false, clock::read_date_time, clock::is_valid_timezone)
    }

    fn refresh_date_with(
        &mut self,
        adopt: bool,
        read: impl FnOnce() -> Result<clock::DateTimeState, String>,
        valid_zone: impl Fn(&str) -> Result<bool, String>,
    ) -> Result<clock::DateTimeState, String> {
        let result = (|| {
            let observed = read()?;
            let actual = prefs(&observed);
            let path = self.date_file();
            let loaded = load(&path)?;
            let mut saved = actual.clone();
            if let Some(value) = &loaded {
                let table = value.as_object().ok_or("Invalid date/time configuration")?;
                if value["version"] != 1
                    || table
                        .keys()
                        .any(|k| k != "version" && !PREFERENCES.contains(&k.as_str()))
                {
                    return Err("Invalid date/time configuration".into());
                }
                for (key, value) in table {
                    if key != "version" {
                        saved[key] = value.clone();
                    }
                }
            }
            validate_date(&saved, &valid_zone)?;
            self.saved = saved;
            self.set_date(&observed)?;
            if adopt
                && loaded.is_some()
                && self.date_reconcile_error.is_none()
                && actual != self.saved
            {
                validate_date(&actual, &valid_zone)?;
                if load(&path)? != loaded {
                    return Err("The saved date/time preferences changed during readback".into());
                }
                self.save_date(observed.clone(), PREFERENCES)?;
            }
            Ok(observed)
        })();
        self.date_error = result.as_ref().err().cloned();
        result
    }

    fn set_date(&mut self, state: &clock::DateTimeState) -> Result<(), String> {
        let mut map = serde_json::to_value(state).map_err(|e| e.to_string())?;
        map["unix_micros"] = json!(state.unix_micros.to_string());
        map["saved_timezone"] = self.saved["timezone"].clone();
        map["saved"] = self.saved.clone();
        map["conflict"] = json!(prefs(state) != self.saved);
        map["restart_suggested"] = json!(self.restart_suggested);
        self.date = map;
        Ok(())
    }

    pub(super) fn save_date(
        &mut self,
        state: clock::DateTimeState,
        keys: &[&str],
    ) -> Result<Value, String> {
        let values = prefs(&state);
        let mut next = self.saved.clone();
        for key in keys {
            next[*key] = values[*key].clone();
        }
        let mut file = next.clone();
        file["version"] = json!(1);
        write(&self.date_file(), &file)?;
        self.saved = next;
        self.date_error = None;
        self.date_reconcile_error = None;
        self.set_date(&state)?;
        Ok(self.date_state())
    }

    pub(super) fn apply_date_request(
        &mut self,
        request: Request,
        keys: &[&str],
    ) -> Result<Value, String> {
        let result = self
            .privileged(request)
            .and_then(|observed| self.save_date(observed, keys));
        if let Err(error) = &result {
            self.date_reconcile_error = Some(error.clone());
            if let Ok(observed) = clock::read_date_time() {
                self.set_date(&observed)?;
            }
        }
        result
    }

    pub(super) fn resolve_saved_date(
        &mut self,
        before: clock::DateTimeState,
    ) -> Result<(), String> {
        self.resolve_saved_date_with(clock::read_date_time, |state, desired| {
            state.with_privileged(|session| {
                reapply(&before, desired, clock::read_date_time, |request| {
                    session.call(&request)
                })
            })
        })
    }

    fn resolve_saved_date_with(
        &mut self,
        read_after_failure: impl FnOnce() -> Result<clock::DateTimeState, String>,
        apply: impl FnOnce(&mut Self, DatePreferences) -> Result<clock::DateTimeState, String>,
    ) -> Result<(), String> {
        self.date_error = None;
        let result: Result<(), String> = (|| {
            let desired: DatePreferences =
                serde_json::from_value(self.saved.clone()).map_err(|error| {
                    invalid(&format!("Invalid saved date/time preferences: {error}"))
                })?;
            clock::validate_time_servers(&desired.time_servers).map_err(|error| invalid(&error))?;
            let path = self.date_file();
            let managed = path.try_exists().map_err(|error| error.to_string())?;
            let observed = apply(self, desired)?;
            if managed || path.try_exists().map_err(|error| error.to_string())? {
                self.set_date(&observed)?;
            } else {
                self.save_date(observed, PREFERENCES)?;
            }
            Ok(())
        })();
        self.date_reconcile_error = result.as_ref().err().cloned();
        if result.is_err()
            && let Ok(observed) = read_after_failure()
        {
            self.set_date(&observed)?;
        }
        result
    }
}

fn validate_date(
    value: &Value,
    valid_zone: impl Fn(&str) -> Result<bool, String>,
) -> Result<(), String> {
    let preferences: DatePreferences = serde_json::from_value(value.clone())
        .map_err(|error| format!("Invalid date/time preferences: {error}"))?;
    if !valid_zone(&preferences.timezone)? {
        return Err("Invalid date/time timezone".into());
    }
    clock::validate_time_servers(&preferences.time_servers)
}

fn reapply(
    before: &clock::DateTimeState,
    desired: DatePreferences,
    mut read: impl FnMut() -> Result<clock::DateTimeState, String>,
    mut write: impl FnMut(Request) -> Result<clock::DateTimeState, String>,
) -> Result<clock::DateTimeState, String> {
    let mut undo = Vec::new();
    let mut change = |request, restore, label| {
        // A failed reply can follow a successful host write.
        undo.push((restore, label));
        write(request).map(|_| ())
    };
    let applied = (|| {
        if desired.timezone != before.timezone {
            change(
                Request::Timezone {
                    timezone: desired.timezone.clone(),
                },
                Request::Timezone {
                    timezone: before.timezone.clone(),
                },
                "time zone",
            )?;
        }
        let change_servers = desired.time_servers != before.time_servers;
        let ntp_for_servers = before.ntp || change_servers;
        if ntp_for_servers != before.ntp {
            change(
                Request::Automatic { enabled: true },
                Request::Automatic { enabled: false },
                "automatic time",
            )?;
        }
        if change_servers {
            change(
                Request::Servers {
                    servers: desired.time_servers.clone(),
                },
                Request::Servers {
                    servers: before.time_servers.clone(),
                },
                "time servers",
            )?;
        }
        if desired.ntp != ntp_for_servers {
            change(
                Request::Automatic {
                    enabled: desired.ntp,
                },
                Request::Automatic {
                    enabled: ntp_for_servers,
                },
                "automatic time",
            )?;
        }
        let observed = read()?;
        if observed.timezone != desired.timezone
            || observed.ntp != desired.ntp
            || observed.time_servers != desired.time_servers
        {
            return Err("Date/time readback does not match the saved preferences".into());
        }
        Ok(observed)
    })();
    let Err(mut error) = applied else {
        return applied;
    };
    if undo.is_empty() {
        return Err(error);
    }
    let mut observed = read().ok();
    for (restore, label) in undo.into_iter().rev() {
        if observed
            .as_ref()
            .is_some_and(|state| matches_request(state, &restore))
        {
            continue;
        }
        observed = match write(restore) {
            Ok(state) => Some(state),
            Err(restore_error) => {
                error.push_str(&format!(". Restoring {label} failed ({restore_error})"));
                read().ok()
            }
        };
    }
    Err(error)
}

fn matches_request(state: &clock::DateTimeState, request: &Request) -> bool {
    match request {
        Request::Timezone { timezone } => state.timezone == *timezone,
        Request::Automatic { enabled } => state.ntp == *enabled,
        Request::Servers { servers } => state.time_servers == *servers,
        _ => unreachable!("date/time reconciles only persistent preferences"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct FakeClock {
        state: clock::DateTimeState,
        calls: Vec<String>,
        fail_servers: bool,
        fail_disable: bool,
        ignore_timezone: bool,
    }

    impl FakeClock {
        fn backend() -> RefCell<Self> {
            RefCell::new(Self {
                state: clock::DateTimeState {
                    unix_micros: 0,
                    local_time: String::new(),
                    timezone: "UTC".into(),
                    ntp: false,
                    ntp_synchronized: false,
                    time_servers: vec!["old.example".into()],
                    active_time_server: String::new(),
                    sync_error: None,
                },
                calls: Vec::new(),
                fail_servers: false,
                fail_disable: false,
                ignore_timezone: false,
            })
        }

        fn write(&mut self, request: Request) -> Result<clock::DateTimeState, String> {
            match request {
                Request::Timezone { timezone } => {
                    self.calls.push(format!("zone {timezone}"));
                    if !self.ignore_timezone {
                        self.state.timezone = timezone;
                    }
                }
                Request::Automatic { enabled } => {
                    self.calls.push(format!("ntp {enabled}"));
                    if !enabled && self.fail_disable {
                        return Err("NTP disable denied".into());
                    }
                    self.state.ntp = enabled;
                }
                Request::Servers { servers } => {
                    self.calls.push(format!("servers {}", servers.join(" ")));
                    assert!(self.state.ntp);
                    if self.fail_servers {
                        return Err("NTP server write failed".into());
                    }
                    self.state.time_servers = servers;
                }
                _ => unreachable!(),
            }
            Ok(self.state.clone())
        }
    }

    fn managed(root: &tempfile::TempDir, ntp: bool, servers: &str) -> (State, String) {
        let mut state = State::new(Roots::detect(Some(root.path().into())).unwrap());
        let original = format!(
            "# saved target\nversion = 1\ntimezone = 'Asia/Taipei'\nntp = {ntp}\ntime_servers = ['{servers}']\n"
        );
        let path = state.date_file();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &original).unwrap();
        state.saved = load(&path).unwrap().unwrap();
        state.saved.as_object_mut().unwrap().remove("version");
        (state, original)
    }

    fn resolve(state: &mut State, fake: &RefCell<FakeClock>) -> Result<(), String> {
        let read = || Ok(fake.borrow().state.clone());
        let before = read()?;
        state.set_date(&before)?;
        state.resolve_saved_date_with(read, |_, desired| {
            reapply(&before, desired, read, |request| {
                fake.borrow_mut().write(request)
            })
        })
    }

    fn refresh(state: &mut State, clock: &FakeClock) -> Result<clock::DateTimeState, String> {
        state.refresh_date_with(
            true,
            || Ok(clock.state.clone()),
            |zone| Ok(["UTC", "Asia/Taipei"].contains(&zone)),
        )
    }

    #[test]
    fn managed_refresh_adopts_only_persistent_readback() {
        let root = tempfile::tempdir().unwrap();
        let mut state = State::new(Roots::detect(Some(root.path().into())).unwrap());
        let fake = FakeClock::backend();
        refresh(&mut state, &fake.borrow()).unwrap();
        assert!(!state.date_file().exists());

        let (mut state, original) = managed(&root, true, "new.example");
        fake.borrow_mut().state.sync_error = Some("No active NTP server".into());
        refresh(&mut state, &fake.borrow()).unwrap();
        assert_eq!(state.date_state()["saved_timezone"], "UTC");
        assert_eq!(state.date_state()["saved"]["ntp"], false);
        assert_eq!(
            state.date_state()["saved"]["time_servers"],
            json!(["old.example"])
        );
        assert_eq!(state.date_state()["sync_error"], "No active NTP server");
        assert_eq!(state.date_state()["conflict"], false);
        assert!(fake.borrow().calls.is_empty());
        let updated = fs::read_to_string(state.date_file()).unwrap();
        assert_ne!(updated, original);

        fake.borrow_mut().state.unix_micros = 42;
        fake.borrow_mut().state.active_time_server = "active.example".into();
        refresh(&mut state, &fake.borrow()).unwrap();
        assert_eq!(state.date_state()["unix_micros"], "42");
        assert_eq!(fs::read_to_string(state.date_file()).unwrap(), updated);

        fake.borrow_mut().state.time_servers = vec!["invalid:port".into()];
        assert!(refresh(&mut state, &fake.borrow()).is_err());
        assert!(state.date_state()["error"].is_string());
        assert_eq!(fs::read_to_string(state.date_file()).unwrap(), updated);
    }

    #[test]
    fn verifies_saved_preferences_with_either_final_ntp_mode() {
        for enabled in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let (mut state, original) = managed(&root, enabled, "new.example");
            let fake = FakeClock::backend();
            resolve(&mut state, &fake).unwrap();

            let mut calls = vec!["zone Asia/Taipei", "ntp true", "servers new.example"];
            if !enabled {
                calls.push("ntp false");
            }
            assert_eq!(fake.borrow().calls, calls);
            assert_eq!(state.date_state()["ntp"], enabled);
            assert_eq!(state.date_state()["conflict"], false);
            assert_eq!(fs::read_to_string(state.date_file()).unwrap(), original);
        }
    }

    #[test]
    fn server_failure_restores_host_and_leaves_saved_target_for_retry() {
        let root = tempfile::tempdir().unwrap();
        let (mut state, original) = managed(&root, false, "new.example");
        let fake = FakeClock::backend();
        fake.borrow_mut().fail_servers = true;
        let error = resolve(&mut state, &fake).unwrap_err();
        assert_eq!(error, "NTP server write failed");
        assert_eq!(state.date_state()["error"], error);
        assert_eq!(state.date_state()["timezone"], "UTC");
        assert_eq!(state.date_state()["ntp"], false);
        assert_eq!(state.date_state()["time_servers"], json!(["old.example"]));
        assert_eq!(state.date_state()["conflict"], true);
        assert_eq!(fs::read_to_string(state.date_file()).unwrap(), original);

        refresh(&mut state, &fake.borrow()).unwrap();
        assert_eq!(state.date_state()["error"], error);
        assert_eq!(state.date_state()["conflict"], true);
        assert_eq!(fs::read_to_string(state.date_file()).unwrap(), original);

        fake.borrow_mut().fail_servers = false;
        resolve(&mut state, &fake).unwrap();
        assert_eq!(state.date_state()["conflict"], false);
        assert!(state.date_state()["error"].is_null());
        assert_eq!(fs::read_to_string(state.date_file()).unwrap(), original);
    }

    #[test]
    fn rollback_failure_reports_both_errors_and_attempts_remaining_changes() {
        let root = tempfile::tempdir().unwrap();
        let (mut state, original) = managed(&root, false, "new.example");
        state.date_error = Some("Previous Set error".into());
        let fake = FakeClock::backend();
        fake.borrow_mut().fail_servers = true;
        fake.borrow_mut().fail_disable = true;

        let error = resolve(&mut state, &fake).unwrap_err();
        assert!(error.contains("NTP server write failed"));
        assert!(error.contains("Restoring automatic time failed (NTP disable denied)"));
        assert_eq!(state.date_state()["error"], error);
        assert_eq!(state.date_state()["timezone"], "UTC");
        assert_eq!(state.date_state()["ntp"], true);
        assert_eq!(state.date_state()["conflict"], true);
        assert_eq!(fs::read_to_string(state.date_file()).unwrap(), original);
    }

    #[test]
    fn validates_every_preference_before_writing_and_checks_final_readback() {
        let root = tempfile::tempdir().unwrap();
        let (mut state, invalid_target) = managed(&root, false, "bad:port");
        let fake = FakeClock::backend();
        let error = resolve(&mut state, &fake).unwrap_err();
        assert!(error.starts_with("InvalidArgument:"));
        assert!(fake.borrow().calls.is_empty());
        assert_eq!(
            fs::read_to_string(state.date_file()).unwrap(),
            invalid_target
        );

        let (mut state, original) = managed(&root, false, "new.example");
        fake.borrow_mut().ignore_timezone = true;
        let error = resolve(&mut state, &fake).unwrap_err();
        assert!(error.contains("readback does not match"));
        assert_eq!(fake.borrow().state.time_servers, ["old.example"]);
        assert!(!fake.borrow().state.ntp);
        assert_eq!(fs::read_to_string(state.date_file()).unwrap(), original);
    }
}
