mod ai;
mod auto_brightness;
mod events;
mod passkey_request;
mod paths;
mod privileged;
mod requests;
mod shared_tables;
mod state;
use auto_brightness::Event;
use gio::glib::{self, variant::ToVariant};
use std::sync::{Arc, Mutex};
const NAME: &str = "top.remya.Core1";
const PATH: &str = "/top/remya/Core1";
const INTERFACE: &str = "top.remya.Core1";
fn signal(bus: &gio::DBusConnection, topic: &str, value: &serde_json::Value) {
    let _ = bus.emit_signal(
        None,
        PATH,
        INTERFACE,
        "Changed",
        Some(&(topic, value.to_string()).to_variant()),
    );
}
fn return_error(invocation: gio::DBusMethodInvocation, error: &str) {
    let (kind, message) = error
        .split_once(':')
        .filter(|(k, _)| {
            [
                "InvalidArgument",
                "Unavailable",
                "OperationFailed",
                "CalendarAuth",
                "CalendarOffline",
                "CalendarRetry",
                "TasksAuth",
                "TasksOffline",
                "TasksRetry",
                "TasksMissing",
                "TasksDenied",
                "TasksAmbiguous",
            ]
            .contains(k)
        })
        .unwrap_or(("OperationFailed", error));
    invocation.return_dbus_error(&format!("{INTERFACE}.{kind}"), message);
}
fn configure_allocator() {
    #[cfg(target_env = "gnu")]
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
        libc::mallopt(libc::M_MMAP_THRESHOLD, 128 * 1024);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 128 * 1024);
    }
}

fn trim_allocator() {
    #[cfg(target_env = "gnu")]
    unsafe {
        libc::malloc_trim(0);
    }
}

/// Publish a changed snapshot after periodic reconciliation even when
/// no client initiated a Set or Resolve.
fn refresh_topics(s: &state::State) -> [(&'static str, serde_json::Value); 15] {
    [
        ("startup", s.startup.state()),
        ("cameras", s.cameras.state()),
        ("sound", s.sound.state()),
        ("night-light", s.night_light.state()),
        ("network", s.network.state()),
        ("accent", s.accent_state()),
        ("appearance", s.appearance.state()),
        ("theme", s.theme_state()),
        ("default-apps", s.default_apps.state()),
        ("input", s.input.state()),
        ("desktop", s.desktop.state()),
        ("language", s.language.state()),
        ("themes", s.themes.state()),
        ("text-size", s.text_size.state()),
        ("power", s.power.state()),
    ]
}

/// Capture change payloads with the operation's state on the worker, so
/// broadcasting them on the main loop never needs the system-feature lock.
fn changed_payloads(
    state: &state::State,
    method: &str,
    args: &[String],
    before: (serde_json::Value, serde_json::Value),
    reloaded_config: Option<&serde_json::Value>,
) -> Vec<(&'static str, serde_json::Value)> {
    let mut signals = Vec::new();
    let from_config = |topic: &str, fallback: &dyn Fn() -> serde_json::Value| {
        reloaded_config
            .and_then(|config| config.get(topic))
            .cloned()
            .unwrap_or_else(fallback)
    };
    let theme = state.theme_state();
    if theme != before.0 {
        signals.push(("theme", theme));
    }
    if method == "Reload"
        || args
            .first()
            .is_some_and(|id| id == "appearance" || id == remya_appearance::APPLY_TO_SYSTEM)
    {
        signals.push((
            "appearance",
            from_config("appearance", &|| state.appearance.state()),
        ));
    }
    signals.push((
        "date-time",
        from_config("date-time", &|| state.date_state()),
    ));
    signals.push(("display", from_config("display", &|| state.display.state())));
    signals.push((
        "hostname",
        from_config("hostname", &|| state.hostname_state()),
    ));
    if method == "Reload"
        || args
            .first()
            .is_some_and(|id| id == "night-light" || remya_display::is_night_light_setting(id))
    {
        signals.push((
            "night-light",
            from_config("night-light", &|| state.night_light.state()),
        ));
    }
    if method == "Reload"
        || args
            .first()
            .is_some_and(|id| id == "network" || remya_network::is_network_setting(id))
    {
        signals.push(("network", from_config("network", &|| state.network.state())));
    }
    if method == "Reload"
        || args
            .first()
            .is_some_and(|id| id.starts_with("defaults.") || id == "default-apps")
    {
        signals.push((
            "default-apps",
            from_config("default-apps", &|| state.default_apps.state()),
        ));
    }
    if method == "Reload"
        || args
            .first()
            .is_some_and(|id| id == "startup" || remya_startup::IDS.contains(&id.as_str()))
    {
        signals.push(("startup", from_config("startup", &|| state.startup.state())));
    }
    signals.push((
        "background",
        from_config("background", &|| state.background_state()),
    ));
    let accent = state.accent_state();
    if accent != before.1 {
        signals.push(("accent", accent));
    }
    if args.first().is_some_and(|id| id.starts_with("installed.")) {
        signals.push(("installed-apps", serde_json::json!({})));
    }
    if args
        .first()
        .is_some_and(|id| remya_system_information::account::IDS.contains(&id.as_str()))
        && let Ok(account) = state.account_information()
    {
        signals.push(("account-information", account));
    }
    if method == "Reload"
        || args
            .first()
            .is_some_and(|id| id == "input" || remya_input::is_setting(id))
    {
        signals.push(("input", from_config("input", &|| state.input.state())));
    }
    if method == "Reload"
        || args.first().is_some_and(|id| {
            id == remya_date_time::language::FEATURE || remya_date_time::language::is_setting(id)
        })
    {
        signals.push((
            "language",
            from_config("language", &|| state.language.state()),
        ));
    }
    if method == "Reload"
        || args
            .first()
            .is_some_and(|id| id == "desktop" || remya_input::is_desktop_setting(id))
    {
        signals.push(("desktop", from_config("desktop", &|| state.desktop.state())));
    }
    if method == "Reload"
        || args
            .first()
            .is_some_and(|id| id == "themes" || remya_appearance::packs::is_setting(id))
    {
        signals.push(("themes", from_config("themes", &|| state.themes.state())));
    }
    if method == "Reload"
        || args
            .first()
            .is_some_and(|id| id == "text-size" || remya_appearance::text_size::is_setting(id))
    {
        signals.push((
            "text-size",
            from_config("text-size", &|| state.text_size.state()),
        ));
    }
    if method == "Reload"
        || args.first().is_some_and(|id| {
            id == "power"
                || id == "battery-saver"
                || (id != remya_power::KEEP_AWAKE && remya_power::is_setting(id))
        })
    {
        signals.push(("power", from_config("power", &|| state.power.state())));
    }
    if method == "Reload"
        || args
            .first()
            .is_some_and(|id| id == "sound" || remya_sound::is_setting(id))
    {
        signals.push(("sound", from_config("sound", &|| state.sound.state())));
    }
    if method == "Reload"
        || args.first().is_some_and(|id| {
            id == "cameras" || id.starts_with("cameras:") || remya_camera::is_setting(id)
        })
    {
        signals.push(("cameras", from_config("cameras", &|| state.cameras.state())));
    }
    if args.first().is_some_and(|id| remya_updates::is_setting(id)) {
        signals.push(("updates", state.updates.state()));
    }
    if args
        .first()
        .is_some_and(|id| remya_fonts::IDS.contains(&id.as_str()))
    {
        signals.push(("fonts", serde_json::json!({})));
    }
    signals
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
fn run() -> Result<(), String> {
    configure_allocator();
    if std::env::args().nth(1).as_deref() == Some("--privileged") {
        return privileged::serve();
    }
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .map_err(|e| e.to_string())?;
    let debug = std::env::args()
        .skip_while(|a| a != "--debug-root")
        .nth(1)
        .map(Into::into);
    let initial = state::State::new(paths::Roots::detect(debug)?);
    let (ai_changed, ai_changes) = std::sync::mpsc::channel();
    initial.requests.ai.set_notifier(ai_changed);
    initial.requests.ai.set_secret_bus(bus.clone());
    let ai = initial.requests.ai.clone();
    let ai_bus = bus.clone();
    std::thread::spawn(move || {
        for () in ai_changes {
            if let Ok(value) = ai.get(ai::PROVIDERS) {
                signal(&ai_bus, ai::PROVIDERS, &value);
            }
        }
    });
    let (google_changed, google_changes) = std::sync::mpsc::channel();
    let (avatar_changed, avatar_changes) = std::sync::mpsc::sync_channel(1);
    let requests = initial.requests.clone();
    let shared = requests.shared.clone();
    let appimages = initial.appimages.clone();
    let storage = initial.storage.clone();
    let bluetooth = initial.bluetooth.clone();
    let state = Arc::new(Mutex::new(initial));
    requests.google_account.set_notifier(google_changed);
    let google_state = state.clone();
    let google_bus = bus.clone();
    std::thread::spawn(move || {
        for () in google_changes {
            let _ = avatar_changed.try_send(());
            if let Ok(value) = google_state.lock().unwrap().account_information() {
                signal(&google_bus, "account-information", &value);
            }
            signal(
                &google_bus,
                requests::GOOGLE_ACCOUNT,
                &serde_json::json!({}),
            );
        }
    });
    let avatar_account = requests.google_account.clone();
    let avatar_state = state.clone();
    let avatar_bus = bus.clone();
    std::thread::spawn(move || {
        use std::{sync::mpsc::RecvTimeoutError, time::Duration};

        loop {
            if avatar_account.refresh_avatar(
                remya_system_information::account::normalize_avatar,
                remya_display::atomic_write,
            ) && let Ok(value) = avatar_state.lock().unwrap().account_information()
            {
                signal(&avatar_bus, "account-information", &value);
            }
            if avatar_changes.recv_timeout(Duration::from_secs(900))
                == Err(RecvTimeoutError::Disconnected)
            {
                break;
            }
        }
    });
    let xml = include_str!("../../../packages/remya_client/api/core1.xml");
    let info = gio::DBusNodeInfo::for_xml(xml)
        .map_err(|e| e.to_string())?
        .lookup_interface(INTERFACE)
        .unwrap();
    let handler = state.clone();
    let software_dimming = requests.software_dimming.clone();
    let auto_brightness = requests.auto_brightness.clone();
    let main_loop = glib::MainLoop::new(None, false);
    for signal in [libc::SIGTERM, libc::SIGINT] {
        let termination = main_loop.clone();
        glib::unix_signal_add_local(signal, move || {
            termination.quit();
            glib::ControlFlow::Break
        });
    }
    let quit = main_loop.clone();
    let _registration = bus
        .register_object(PATH, &info)
        .method_call(move |bus, _, _, _, method, args, invocation| {
            if method == passkey_request::METHOD {
                passkey_request::dispatch(&args, invocation);
                return;
            }
            let args = (0..args.n_children())
                .map(|i| args.child_value(i).get::<String>().unwrap())
                .collect::<Vec<_>>();
            let state = handler.clone();
            let requests = requests.clone();
            let quit = quit.clone();
            let method = method.to_owned();
            glib::MainContext::default().spawn_local(async move {
                if method != "Reload" {
                    let worker = state.clone();
                    let work_method = method.clone();
                    let work_args = args.clone();
                    if let Some(result) = gio::spawn_blocking(move || {
                        requests.execute(&worker, &work_method, &work_args)
                    })
                    .await
                    .expect("independent request worker panicked")
                    {
                        match result {
                            Ok(value) => {
                                invocation.return_value(Some(&(value.to_string(),).to_variant()));
                                if ["Set", "Replace"].contains(&method.as_str()) {
                                    if args[0] != remya_applications::UNINSTALL
                                        && !requests::is_google_account_write(&args[0])
                                        && !requests::is_auto_brightness(&args[0])
                                    {
                                        let topic = if args[0].starts_with(
                                            remya_display::software_dimming::OUTPUT_PREFIX,
                                        ) {
                                            remya_display::software_dimming::TOPIC
                                        } else {
                                            shared_tables::topic(&args[0]).unwrap_or(&args[0])
                                        };
                                        signal(&bus, topic, &value);
                                    }
                                    if ai::SET_IDS.contains(&args[0].as_str())
                                        && args[0] != ai::PROVIDERS
                                    {
                                        signal(&bus, ai::PROVIDERS, &value);
                                    }
                                    if args[0] == remya_applications::UNINSTALL {
                                        signal(&bus, "installed-apps", &serde_json::json!({}));
                                    }
                                }
                            }
                            Err(error) => return_error(invocation, &error),
                        }
                        return;
                    }
                }
                let worker = state.clone();
                let work_method = method.clone();
                let work_args = args.clone();
                let (result, signals) = gio::spawn_blocking(move || {
                    let mut state = worker.lock().unwrap();
                    let restoring_theme =
                        work_method == "Set" && work_args[0] == shared_tables::BACKUP_RESTORE;
                    let notify = !restoring_theme
                        && ["Set", "Resolve", "Manage", "Reload"].contains(&work_method.as_str());
                    let before = notify.then(|| (state.theme_state(), state.accent_state()));
                    let result = state.execute(&work_method, &work_args).and_then(|value| {
                        if work_method == "Quit" {
                            state.requests.stop_kiosk()?;
                        }
                        if work_method == "Set" {
                            state
                                .requests
                                .brightness_changed(&work_args[0], &work_args[1], &value);
                        }
                        if work_method == "Reload"
                            || (work_method == "Set"
                                && work_args[0] != remya_display::manager::BRIGHTNESS
                                && remya_display::manager::is_display_setting(&work_args[0]))
                            || (work_method == "Resolve" && work_args[0] == "display")
                        {
                            state.requests.auto_brightness.send(Event::Outputs);
                        }
                        Ok(value)
                    });
                    if let Err(error) = &result
                        && work_method == "Set"
                        && work_args[0].starts_with("date-time.")
                    {
                        state.date_error = Some(error.clone());
                    }
                    let reloaded_config = (work_method == "Reload")
                        .then(|| result.as_ref().ok().and_then(|v| v.get("configuration")))
                        .flatten();
                    let mut signals = before
                        .map(|before| {
                            changed_payloads(
                                &state,
                                &work_method,
                                &work_args,
                                before,
                                reloaded_config,
                            )
                        })
                        .unwrap_or_default();
                    if restoring_theme && let Ok(theme) = &result {
                        signals.push(("theme", theme.clone()));
                    }
                    if let Err(error) = &result
                        && work_method == "Set"
                        && shared_tables::THEME.field(&work_args[0]).is_some()
                    {
                        signals.push(("error", serde_json::json!({"message":error})));
                    }
                    (result, signals)
                })
                .await
                .expect("service worker panicked");
                if method == "Reload" {
                    trim_allocator();
                }
                // A rejected page must not open anything or request authorization.
                let opened_page = match (result.is_ok(), method.as_str()) {
                    (true, "Open") if args[0] != "repository" => Some(args[0].as_str()),
                    (true, "Set") => state::linked_page(&args[0]),
                    _ => None,
                };
                let succeeded = result.is_ok();
                match result {
                    Ok(value) => {
                        invocation.return_value(Some(&(value.to_string(),).to_variant()));
                        if method == "Set"
                            && ([remya_power::KEEP_AWAKE, remya_display::night_light::GAMMA]
                                .contains(&args[0].as_str())
                                || remya_network::proxy::IDS.contains(&args[0].as_str())
                                || [
                                    remya_network::airplane::ENABLED,
                                    remya_network::airplane::WIFI,
                                ]
                                .contains(&args[0].as_str()))
                        {
                            signal(&bus, &args[0], &value);
                        }
                        if method == "Set"
                            && (args[0] == remya_display::manager::BRIGHTNESS
                                || args[0].starts_with("display-brightness:"))
                        {
                            signal(&bus, "display-brightness", &value);
                        }
                        if method == "Set" && remya_printers::IDS.contains(&args[0].as_str()) {
                            signal(&bus, "printers", &value);
                        }
                        if method == "Set"
                            && remya_storage::search_index::IDS.contains(&args[0].as_str())
                        {
                            signal(&bus, remya_storage::search_index::ID, &value);
                        }
                    }
                    Err(error) => return_error(invocation, &error),
                }
                for (topic, value) in signals {
                    signal(&bus, topic, &value);
                }
                if let Some(page) = opened_page {
                    signal(&bus, "navigation", &serde_json::json!({"page":page}));
                    let needed = state.lock().unwrap().begin_authorization();
                    if needed {
                        signal(&bus, "date-time", &serde_json::json!({"authorizing":true}));
                        let result = gio::spawn_blocking(privileged::Session::start)
                            .await
                            .expect("authorization worker");
                        state.lock().unwrap().finish_authorization(result);
                    }
                    signal(&bus, "date-time", &state.lock().unwrap().date_state());
                }
                if opened_page.is_some() {
                    signal(&bus, "hostname", &state.lock().unwrap().hostname_state());
                }
                if method == "Quit" && succeeded {
                    let _ = bus.flush_future().await;
                    quit.quit();
                }
            });
        })
        .build()
        .map_err(|e| e.to_string())?;
    let result = bus
        .call_sync(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "RequestName",
            Some(&(NAME, 4u32).to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            5000,
            gio::Cancellable::NONE,
        )
        .map_err(|e| e.to_string())?;
    if result.get::<(u32,)>() != Some((1,)) {
        return Ok(());
    }
    {
        let mut state = state.lock().unwrap();
        state.ensure_idle();
        state.refresh();
    }
    let polling = state.clone();
    let poll_bus = bus.clone();
    let mut ticks = 0u32;
    let context = glib::MainContext::default();
    let _owner = context.acquire().map_err(|e| e.to_string())?;
    let _lid = events::watch_lid(auto_brightness.clone());
    auto_brightness.start(state.clone(), bus.clone(), software_dimming.clone());
    events::watch(state.clone(), bus.clone(), auto_brightness.clone());
    events::watch_sound(state.clone(), bus.clone());
    if let Err(error) = events::watch_backlight(state.clone(), bus.clone(), auto_brightness.clone())
    {
        eprintln!("Backlight events unavailable: {error}");
    }
    let _network_subscriptions = events::watch_network(state.clone(), bus.clone());
    let _power_sleep = events::watch_power_sleep(state.clone(), auto_brightness.clone());
    let power_state = state.clone();
    let power_bus = bus.clone();
    let power_auto = auto_brightness.clone();
    std::thread::spawn(move || {
        let mut previous = None;
        let mut screen_on = None;
        loop {
            {
                let mut s = power_state.lock().unwrap();
                let before = s.power.state();
                s.power.tick();
                let after = s.power.state();
                if after != before {
                    signal(&power_bus, "power", &after);
                }
                let current = (after, s.power.dimming());
                if previous.as_ref() != Some(&current) {
                    power_auto.send(Event::Power);
                    previous = Some(current);
                }
                if screen_on != s.power.screen_on {
                    screen_on = s.power.screen_on;
                    if let Some(on) = screen_on {
                        power_auto.send(Event::Screen(on));
                    } else {
                        power_auto.send(Event::Outputs);
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
    let (refresh_tx, refresh_rx) = std::sync::mpsc::sync_channel::<()>(1);
    let refresh_state = state.clone();
    let refresh_bus = bus.clone();
    let refresh_shared = shared.clone();
    std::thread::spawn(move || {
        while refresh_rx.recv().is_ok() {
            for file in refresh_shared.iter() {
                let mut file = file.lock().unwrap();
                let error = file.error.clone();
                match file.refresh() {
                    Ok(true) => signal(
                        &refresh_bus,
                        file.name(),
                        &file.published(file.value.clone()),
                    ),
                    Err(message) if Some(&message) != error.as_ref() => {
                        signal(
                            &refresh_bus,
                            "error",
                            &serde_json::json!({"message": message}),
                        );
                    }
                    _ => {}
                }
            }
            {
                let mut s = refresh_state.lock().unwrap();
                let errors = s.theme_error.clone();
                let before = refresh_topics(&s);
                s.refresh();
                for ((topic, previous), (_, current)) in before.into_iter().zip(refresh_topics(&s))
                {
                    if previous != current {
                        signal(&refresh_bus, topic, &current);
                    }
                }
                if s.theme_error != errors {
                    signal(
                        &refresh_bus,
                        "error",
                        &serde_json::json!({"message":s.theme_error}),
                    );
                }
                signal(&refresh_bus, "date-time", &s.date_state());
                signal(&refresh_bus, "hostname", &s.hostname_state());
                signal(&refresh_bus, "display", &s.display.state());
                signal(&refresh_bus, "background", &s.background_state());
            }
            trim_allocator();
        }
    });
    glib::timeout_add_seconds_local(1, move || {
        ticks += 1;
        if let Ok(mut dimming) = software_dimming.try_lock() {
            for value in dimming.changes() {
                signal(&poll_bus, remya_display::software_dimming::TOPIC, &value);
            }
        }
        if bluetooth.take_dirty() {
            signal(&poll_bus, "bluetooth", &bluetooth.state());
        }
        if let Ok(state) = polling.try_lock() {
            if !state.uninstalling {
                state.updates.tick();
            }
            if state.updates.take_dirty() {
                signal(&poll_bus, "updates", &state.updates.state());
            }
        }
        if storage.take_dirty() {
            signal(&poll_bus, "storage", &storage.state("storage"));
            signal(&poll_bus, "cleanup", &storage.state("cleanup"));
        }
        if appimages.take_dirty() {
            signal(&poll_bus, "appimages", &appimages.state());
        }
        if ticks.is_multiple_of(60) {
            appimages.auto_tick();
            storage.auto_tick();
        }
        let mut expired = false;
        if let Ok(mut state) = polling.try_lock() {
            state.reap_gui();
            if state.reap_authorization() {
                signal(&poll_bus, "date-time", &state.date_state());
                signal(&poll_bus, "hostname", &state.hostname_state());
            }
            expired = state.display.pending_expired();
        }
        if expired {
            let state = polling.clone();
            let bus = poll_bus.clone();
            std::thread::spawn(move || {
                let mut s = state.lock().unwrap();
                // Another caller may have kept or reverted it first; this is then a no-op.
                if s.display.pending_expired() {
                    let result = s.display.revert_pending();
                    if let Err(message) = result {
                        signal(&bus, "error", &serde_json::json!({"message": message}));
                    }
                    signal(&bus, "display", &s.display.state());
                }
            });
        }
        if ticks.is_multiple_of(30) {
            let _ = refresh_tx.try_send(());
        }
        glib::ControlFlow::Continue
    });
    main_loop.run();
    auto_brightness.shutdown();
    state.lock().unwrap().shutdown();
    bus.unregister_object(_registration)
        .map_err(|e| e.to_string())?;
    drop(state);
    Ok(())
}
