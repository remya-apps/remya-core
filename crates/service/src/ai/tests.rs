use super::*;

fn provider(id: &str, api_key: bool, cookie: bool) -> Value {
    json!({"provider":id,"displayName":id.to_uppercase(),"enabled":false,"defaultEnabled":false,
        "authentication":{"supportsConfigAPIKey":api_key,"supportsConfigCookieHeader":cookie,
            "environmentVariables":["KEY"],"sourceModes":["api","auto"]}})
}

fn fixture() -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let providers = vec![
        provider("claude", false, true),
        provider("openrouter", true, false),
        provider("cursor", false, true),
        provider("macos", false, false),
        provider("zai", true, false),
    ];
    let dump = vec![
        json!({"id":"claude","enabled":true}),
        json!({"id":"openrouter","enabled":true,"apiKey":"[REDACTED]"}),
        json!({"id":"cursor","enabled":true,"cookieHeader":"[REDACTED]","cookieSource":"manual"}),
    ];
    let mut usage = vec![
        json!({"provider":"claude","source":"oauth","rateWindowLabels":{"secondary":"Weekly"},
            "usage":{"identity":{"loginMethod":"Claude Pro","accountEmail":"a@example.com"},
            "accountEmail":"a@example.com",
            "primary":{"usedPercent":22,"windowMinutes":300,"resetsAt":"2026-11-11T09:20:00Z"},
            "secondary":{"usedPercent":29.5,"windowMinutes":10080,"resetsAt":null},
            "tertiary":null}}),
        json!({"provider":"openrouter","source":"auto","error":{"kind":"provider","code":1,"message":"Bad key"}}),
        json!({"provider":"macos","source":"auto","error":{"kind":"runtime","code":1,"message":"macOS only"}}),
        json!({"provider":"zai","source":"auto","error":{"kind":"provider","code":1,"message":"No strategy"}}),
    ];
    usage.iter_mut().for_each(strip_email);
    (providers, dump, usage)
}

#[test]
fn strips_emails_recursively() {
    let mut row = json!({"usage":{"identity":{"accountEmail":"x","loginMethod":"Pro"},
        "accounts":[{"email":"y","id":1}],"accountEmail":"x"}});
    strip_email(&mut row);
    assert!(!row.to_string().contains("mail"), "{row}");
    assert_eq!(row["usage"]["identity"]["loginMethod"], "Pro");
}

#[test]
fn classifies_visible_catalog_and_hidden_providers() {
    let (providers, dump, usage) = fixture();
    let custom = [(
        Custom {
            id: "custom-local".into(),
            name: "Local".into(),
            base_url: "http://localhost:11434/v1".into(),
            models_dev: None,
        },
        false,
    )];
    let models = json!({"anthropic":{"api":null},"groq":{"name":"Groq","api":"https://api.groq.com/openai/v1"},
        "openrouter":{"name":"OpenRouter","api":"https://openrouter.ai/api/v1"},"nokey":{"name":"No API"}});
    let (visible, catalog) = build(&Inputs {
        providers: &providers,
        dump: &dump,
        usage: &usage,
        custom: &custom,
        models_dev: Some(&models),
    });
    let status = |id: &str| {
        visible
            .iter()
            .find(|row| row["id"] == id)
            .map(|row| row["status"].as_str().unwrap().to_owned())
    };
    assert_eq!(status("claude").as_deref(), Some("ready"));
    assert_eq!(status("openrouter").as_deref(), Some("error"));
    assert_eq!(status("cursor").as_deref(), Some("needs-setup"));
    assert_eq!(status("custom-local").as_deref(), Some("custom"));
    assert_eq!(status("zai"), None);
    let claude = visible.iter().find(|row| row["id"] == "claude").unwrap();
    assert_eq!(claude["plan"], "Claude Pro");
    assert_eq!(claude["source"], "oauth");
    assert_eq!(claude["modelsDev"], "anthropic");
    assert_eq!(
        claude["credential"],
        json!({"apiKey":false,"cookie":true,"configured":false})
    );
    assert_eq!(
        claude["windows"],
        json!([{"slot":"primary","label":"5h","windowMinutes":300,"usedPercent":22.0,"resetsAt":"2026-11-11T09:20:00Z"},
               {"slot":"secondary","label":"Weekly","windowMinutes":10080,"usedPercent":29.5,"resetsAt":null}])
    );
    let openrouter = visible
        .iter()
        .find(|row| row["id"] == "openrouter")
        .unwrap();
    assert_eq!(openrouter["error"], "Bad key");
    assert_eq!(openrouter["credential"]["configured"], true);
    assert_eq!(openrouter["windows"], json!([]));
    let ids: Vec<_> = catalog
        .iter()
        .map(|row| row["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        ["zai", "models.dev:groq"],
        "macOS-only runtime failures stay hidden"
    );
    assert!(
        !serde_json::to_string(&visible)
            .unwrap()
            .contains("example.com")
    );
}

#[test]
fn tracking_uses_codexbar_enabled_flags() {
    let (mut providers, _, usage) = fixture();
    providers[0]["enabled"] = json!(true);
    let (visible, _) = build(&Inputs {
        providers: &providers,
        dump: &[],
        usage: &usage,
        custom: &[],
        models_dev: None,
    });
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0]["enabled"], true);
    assert_eq!(visible[0]["modelsDev"], "anthropic");
}

#[test]
fn shared_preferences_complete_while_ai_probes_and_system_work_are_blocked() {
    use crate::{paths::Roots, state::State};
    use std::{fs, sync::mpsc, thread};

    let root = tempfile::tempdir().unwrap();
    let roots = Roots::detect(Some(root.path().into())).unwrap();
    // A fresh on-disk models.dev cache keeps this test entirely offline.
    fs::create_dir_all(&roots.cache).unwrap();
    fs::write(roots.cache.join("models-dev.json"), "{}").unwrap();
    let data = root.path().join("data");
    fs::create_dir_all(data.join("remya/apps")).unwrap();
    fs::write(
        data.join("remya/apps/remya-bar.json"),
        json!({
            "version":1,"id":"remya-bar","app":"top.remya.bar","title":"Bar",
            "icon":"top.remya.bar","config":"bar",
            "pages":[{"id":"clock","title":"Clock","keywords":[]}],
            "settings":{"clock-seconds":{"title":"Seconds","page":"clock","keywords":[],
                "default":false,"schema":{"type":"boolean"}}}
        })
        .to_string(),
    )
    .unwrap();
    let mut state = State::new(roots);
    state.requests.apps = Arc::new(Mutex::new(remya_app_preferences::Store::new(
        root.path().join("config"),
        vec![data],
        Default::default(),
        remya_display::atomic_write,
    )));
    let (entered, started) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Mutex::new(wait);
    let ai = Arc::get_mut(&mut state.requests.ai).unwrap();
    ai.probe.get_mut().unwrap().value = Some(Probe {
        updated_at: "previous".into(),
        usage: vec![json!({"provider":"codex","usage":{}})],
    });
    ai.probe.get_mut().unwrap().full_attempted = Some(Instant::now());
    ai.run_probe = Box::new(move |_, id| {
        if id != "codex" {
            return Err("not configured".into());
        }
        entered.send(()).unwrap();
        wait.lock().unwrap().recv().unwrap();
        Ok(vec![json!({"provider":id,"usage":{}})])
    });
    let requests = state.requests.clone();
    let state = Arc::new(Mutex::new(state));
    let (replied, replies) = mpsc::channel();
    let (changed, changes) = mpsc::channel();
    requests.ai.set_notifier(changed);
    // Concurrent Gets return while exactly one usage probe is blocked.
    for _ in 0..2 {
        let requests = requests.clone();
        let state = state.clone();
        let replied = replied.clone();
        thread::spawn(move || {
            replied
                .send(requests.execute(&state, "Get", &[PROVIDERS.into()]))
                .unwrap();
        });
    }
    started.recv_timeout(Duration::from_secs(2)).unwrap();
    for _ in 0..2 {
        assert_eq!(
            replies
                .recv_timeout(Duration::from_secs(2))
                .expect("Get waited for usage")
                .unwrap()
                .unwrap()["value"]["usage"]["status"],
            "refreshing"
        );
    }
    assert!(started.try_recv().is_err());
    let system_work = state.lock().unwrap();
    let (finished, result) = mpsc::channel();
    let app_state = state.clone();
    let app_requests = requests.clone();
    let app = thread::spawn(move || {
        let theme = app_requests
            .execute(&app_state, "Get", &["theme".into()])
            .unwrap()
            .unwrap();
        let accent = app_requests
            .execute(&app_state, "Get", &["accent".into()])
            .unwrap()
            .unwrap();
        assert_eq!(theme["version"], 1);
        assert!(accent["color"].as_str().is_some());
        let key = "remya-bar.clock-seconds".to_string();
        let get = app_requests
            .execute(&app_state, "Get", std::slice::from_ref(&key))
            .unwrap()
            .unwrap();
        let set = app_requests
            .execute(&app_state, "Set", &[key.clone(), "true".into()])
            .unwrap()
            .unwrap();
        let replace = app_requests
            .execute(
                &app_state,
                "Replace",
                &[
                    key,
                    "false".into(),
                    set["revision"].as_str().unwrap().into(),
                ],
            )
            .unwrap()
            .unwrap();
        finished.send((get, set, replace)).unwrap();
    });
    let reply = result.recv_timeout(Duration::from_secs(2));
    drop(system_work);
    release.send(()).unwrap();
    changes.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(changes.try_recv().is_err());
    app.join().unwrap();
    let (get, set, replace) = reply.expect("shared preferences waited for AI or State");
    assert_eq!(get["value"], false);
    assert_eq!(set["value"], true);
    assert_eq!(replace["value"], false);
    // The completed probe is reused for five minutes rather than running again.
    requests
        .execute(&state, "Get", &[PROVIDERS.into()])
        .unwrap()
        .unwrap();
    assert!(started.try_recv().is_err());
}

fn tracked_providers(ids: &[&str]) -> (Vec<Value>, Vec<Value>) {
    (
        ids.iter()
            .map(|id| {
                let mut row = provider(id, true, false);
                row["enabled"] = json!(true);
                row
            })
            .collect(),
        ids.iter()
            .map(|id| json!({"id":id,"enabled":true}))
            .collect(),
    )
}

#[test]
fn a_probe_started_before_invalidation_cannot_repopulate_the_cache() {
    let root = tempfile::tempdir().unwrap();
    let mut ai = Ai::new(root.path().join("ai.toml"), root.path().join("models.json"));
    let (providers, dump) = tracked_providers(&["codex"]);
    let (entered, started) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Mutex::new(wait);
    ai.run_probe = Box::new(move |_, id| {
        entered.send(()).unwrap();
        let value = wait.lock().unwrap().recv().unwrap();
        Ok(vec![json!({"provider":id,"usage":{"value":value}})])
    });
    let (changed, changes) = mpsc::channel();
    ai.set_notifier(changed);
    let ai = Arc::new(ai);
    let probe = || ai.probe(Path::new("unused"), &providers, &dump, false);
    probe();
    started.recv_timeout(Duration::from_secs(2)).unwrap();
    ai.probe.lock().unwrap().invalidate();
    release.send("old").unwrap();
    changes.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(ai.probe.lock().unwrap().value.is_none());
    probe();
    started.recv_timeout(Duration::from_secs(2)).unwrap();
    release.send("new").unwrap();
    changes.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(probe().1[0]["usage"]["value"], "new");
    assert!(changes.try_recv().is_err());
}

#[test]
fn failed_refresh_keeps_usage_and_backs_off() {
    let root = tempfile::tempdir().unwrap();
    let mut ai = Ai::new(root.path().join("ai.toml"), root.path().join("models.json"));
    let (providers, dump) = tracked_providers(&["codex"]);
    let quota = json!({"primary":{"usedPercent":22}});
    ai.probe.get_mut().unwrap().value = Some(Probe {
        updated_at: "previous".into(),
        usage: vec![json!({"provider":"codex","usage":quota})],
    });
    let (changed, changes) = mpsc::channel();
    ai.set_notifier(changed);
    let (entered, started) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Mutex::new(wait);
    ai.run_probe = Box::new(move |_, _| {
        entered.send(()).unwrap();
        wait.lock().unwrap().recv().unwrap()
    });
    let ai = Arc::new(ai);
    for result in [
        Err("offline".into()),
        Ok(vec![
            json!({"provider":"codex","error":{"message":"offline"}}),
        ]),
    ] {
        ai.probe.lock().unwrap().attempted = None;
        assert_eq!(
            ai.probe(Path::new("unused"), &providers, &dump, false).2["status"],
            "refreshing"
        );
        started.recv_timeout(Duration::from_secs(2)).unwrap();
        release.send(result).unwrap();
        changes.recv_timeout(Duration::from_secs(2)).unwrap();
        let (updated, usage, state) = ai.probe(Path::new("unused"), &providers, &dump, false);
        assert_eq!(updated.as_deref(), Some("previous"));
        assert_eq!(usage[0]["usage"], quota);
        assert_eq!(usage[0]["error"]["message"], "offline");
        assert_eq!(
            state,
            json!({"status":"failed","error":"AI usage could not be read."})
        );
        assert!(
            started.try_recv().is_err(),
            "failed probes must back off for the TTL"
        );
        assert!(changes.try_recv().is_err());
    }
}

#[test]
fn partial_failure_is_ready_and_errors_are_bounded_on_tracked_rows() {
    for (all_failed, claude_failed) in [(false, true), (true, true), (false, false)] {
        let root = tempfile::tempdir().unwrap();
        let mut ai = Ai::new(root.path().join("ai.toml"), root.path().join("models.json"));
        let (providers, dump) = tracked_providers(&["codex", "claude", "irrelevant"]);
        let mut dump = dump[..2].to_vec();
        for entry in &mut dump {
            entry["apiKey"] = json!("[REDACTED]");
        }
        let dump = &dump;
        ai.run_probe = Box::new(move |_, id| {
            if (id == "codex" && !all_failed) || (id == "claude" && !claude_failed) {
                Ok(vec![json!({"provider":id,"usage":{}})])
            } else {
                Err("offline\n".repeat(100))
            }
        });
        let (changed, changes) = mpsc::channel();
        ai.set_notifier(changed);
        let ai = Arc::new(ai);
        ai.probe(Path::new("unused"), &providers, dump, true);
        // Relevant rows publish before discovery completes, then the full result.
        changes.recv_timeout(Duration::from_secs(2)).unwrap();
        changes.recv_timeout(Duration::from_secs(2)).unwrap();
        let (_, usage, state) = ai.probe(Path::new("unused"), &providers, dump, true);
        assert_eq!(state["status"], if all_failed { "failed" } else { "ready" });
        let (visible, catalog) = build(&Inputs {
            providers: &providers,
            dump,
            usage: &usage,
            custom: &[],
            models_dev: None,
        });
        assert_eq!(visible.len(), 2);
        let claude = visible.iter().find(|row| row["id"] == "claude").unwrap();
        if claude_failed {
            let error = claude["usageError"].as_str().unwrap();
            assert_eq!(error.chars().count(), 200);
            assert!(!error.contains('\n'));
        } else {
            assert!(claude["usageError"].is_null());
        }
        let summary = summarize_usage(state, &visible);
        assert_eq!(
            summary["error"],
            if all_failed {
                json!("Usage could not be read for 2 tracked providers.")
            } else if claude_failed {
                json!("Usage could not be read for 1 tracked provider.")
            } else {
                Value::Null
            }
        );
        assert!(catalog.iter().all(|row| row["usageError"].is_null()));
        assert_eq!(
            visible.iter().find(|row| row["id"] == "codex").unwrap()["usageError"].is_null(),
            !all_failed
        );
    }
}

#[test]
fn probe_concurrency_is_bounded_and_relevant_rows_publish_before_discovery() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let root = tempfile::tempdir().unwrap();
    let mut ai = Ai::new(root.path().join("ai.toml"), root.path().join("models.json"));
    let ids: Vec<_> = (0..24).map(|i| format!("provider{i}")).collect();
    let (providers, dump) = tracked_providers(&ids.iter().map(String::as_str).collect::<Vec<_>>());
    let dump = &dump[..1];
    let active = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let calls = Arc::new(Mutex::new(Vec::new()));
    let (entered, started) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Arc::new(Mutex::new(wait));
    let counter = active.clone();
    let maximum = peak.clone();
    let recorded = calls.clone();
    ai.run_probe = Box::new(move |_, id| {
        recorded.lock().unwrap().push(id.to_owned());
        let count = counter.fetch_add(1, Ordering::SeqCst) + 1;
        maximum.fetch_max(count, Ordering::SeqCst);
        if id != "provider0" {
            entered.send(()).unwrap();
            wait.lock().unwrap().recv().unwrap();
        }
        counter.fetch_sub(1, Ordering::SeqCst);
        Ok(vec![json!({"provider":id,"usage":{}})])
    });
    let (changed, changes) = mpsc::channel();
    ai.set_notifier(changed);
    let ai = Arc::new(ai);
    ai.probe(Path::new("unused"), &providers, dump, true);
    changes.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(
        ai.probe.lock().unwrap().value.as_ref().unwrap().usage.len(),
        1
    );
    for _ in 0..5 {
        started.recv_timeout(Duration::from_secs(2)).unwrap();
    }
    assert_eq!(active.load(Ordering::SeqCst), 5);
    assert!(started.try_recv().is_err());
    for _ in 1..ids.len() {
        release.send(()).unwrap();
    }
    changes.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(active.load(Ordering::SeqCst), 0);
    assert!(peak.load(Ordering::SeqCst) <= 6);
    assert_eq!(calls.lock().unwrap().len(), ids.len());
    // Invalidation refreshes known usage but cannot repeat full discovery within TTL.
    ai.probe.lock().unwrap().invalidate();
    ai.probe
        .lock()
        .unwrap()
        .value
        .as_mut()
        .unwrap()
        .usage
        .truncate(1);
    calls.lock().unwrap().clear();
    ai.probe(Path::new("unused"), &providers, dump, true);
    changes.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(*calls.lock().unwrap(), vec!["provider0"]);
    // Once the full-probe TTL expires, discovery runs after the subset again.
    ai.probe.lock().unwrap().full_attempted = Some(Instant::now() - TTL);
    ai.probe.lock().unwrap().attempted = None;
    ai.probe(Path::new("unused"), &providers, dump, true);
    changes.recv_timeout(Duration::from_secs(2)).unwrap();
    for _ in 0..5 {
        started.recv_timeout(Duration::from_secs(2)).unwrap();
    }
    for _ in 1..ids.len() {
        release.send(()).unwrap();
    }
    changes.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(calls.lock().unwrap().len(), ids.len() + 1);
    assert!(peak.load(Ordering::SeqCst) <= 6);
}

#[test]
fn custom_add_validates_url_and_unique_id() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ai.toml");
    let ai = Ai::new(path.clone(), directory.path().join("models-dev.json"));
    let add = |name: &str, url: &str| json!({"add":{"name":name,"baseUrl":url}}).to_string();
    ai.set_custom(&add("My Endpoint", "https://api.example.com/v1"))
        .unwrap();
    assert!(
        ai.set_custom(&add("my endpoint!", "https://other.example.com"))
            .is_err()
    );
    assert!(
        ai.set_custom(&add("Plain", "http://api.example.com"))
            .is_err()
    );
    let error = ai
        .set_custom(&add("Query", "https://api.example.com/v1?key=example-key"))
        .unwrap_err();
    assert!(error.contains("query string or fragment"));
    assert!(!error.contains("example-key"));
    ai.set_custom(&add("Local", "http://127.0.0.1:8080/v1"))
        .unwrap();
    assert!(
        ai.set_custom(r#"{"add":{"name":"X","baseUrl":"https://x.dev"},"remove":"custom-x"}"#)
            .is_err()
    );
    let prefs = Prefs::load(&path).unwrap();
    let ids: Vec<_> = prefs.custom.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["custom-my-endpoint", "custom-local"]);
}

#[test]
fn unsafe_saved_url_is_hidden_while_other_custom_providers_stay_editable() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ai.toml");
    std::fs::write(
        &path,
        r#"[[custom]]
id = "custom-legacy"
name = "Legacy"
base_url = "https://api.example.com/v1?key=old-example-key"
"#,
    )
    .unwrap();
    let ai = Ai::new(path.clone(), directory.path().join("models-dev.json"));
    ai.set_custom(r#"{"add":{"name":"Local","baseUrl":"http://127.0.0.1:8080/v1"}}"#)
        .unwrap();

    let prefs = Prefs::load(&path).unwrap();
    let custom: Vec<_> = prefs
        .custom
        .into_iter()
        .map(|entry| (entry, false))
        .collect();
    let (visible, _) = build(&Inputs {
        providers: &[],
        dump: &[],
        usage: &[],
        custom: &custom,
        models_dev: None,
    });
    assert_eq!(visible[0]["id"], "custom-legacy");
    assert_eq!(visible[0]["status"], "error");
    assert_eq!(visible[0]["baseUrl"], Value::Null);
    assert!(!visible[0].to_string().contains("old-example-key"));
    assert_eq!(visible[1]["status"], "custom");
    assert_eq!(visible[1]["baseUrl"], "http://127.0.0.1:8080/v1");

    std::fs::write(
        &path,
        "[[custom]]\nbase_url = \"https://example.test/?key=old-example-key\n",
    )
    .unwrap();
    let error = Prefs::load(&path).unwrap_err();
    assert!(error.contains("Invalid AI provider preferences"));
    assert!(!error.contains("old-example-key"));
}

#[test]
fn secrets_are_validated() {
    assert!(check_secret("sk-test").is_ok());
    assert!(check_secret("").is_err());
    assert!(check_secret("a\nb").is_err());
    assert!(check_secret(&"a".repeat(MAX_SECRET + 1)).is_err());
}
