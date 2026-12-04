use super::*;

#[derive(serde::Deserialize)]
struct DatePreferences {
    timezone: String,
    ntp: bool,
    time_servers: Vec<String>,
}

impl State {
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
                self.save_date(observed, &["timezone", "ntp", "time_servers"])?;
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
