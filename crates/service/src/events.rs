//! Refreshes display state as soon as Hyprland reports an output change.
use crate::{
    auto_brightness::{AutoBrightness, Event},
    signal,
    state::State,
};
use gio::glib::{Variant, variant::ToVariant};
use remya_display::Hyprctl;
use std::{
    io::{BufRead, BufReader},
    os::fd::AsRawFd,
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::Duration,
};

fn watch_changes(
    bus: gio::DBusConnection,
    topic: &'static str,
    mut read: impl FnMut() -> serde_json::Value + Send + 'static,
) -> mpsc::SyncSender<()> {
    let (sender, receiver) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut last = None;
        while receiver.recv().is_ok() {
            thread::sleep(Duration::from_millis(40));
            let _ = receiver.try_recv();
            let value = read();
            if last.as_ref() != Some(&value) {
                signal(&bus, topic, &value);
                last = Some(value);
            }
        }
    });
    sender
}

pub fn watch_sound(state: Arc<Mutex<State>>, bus: gio::DBusConnection) {
    let sender = watch_changes(bus, "sound", move || {
        let mut state = state.lock().unwrap();
        let _ = state.sound.refresh();
        state.sound.state()
    });
    thread::spawn(move || {
        remya_sound::pulse::watch_devices(move || {
            let _ = sender.try_send(());
        });
    });
}

pub fn watch_backlight(
    state: Arc<Mutex<State>>,
    bus: gio::DBusConnection,
    automatic: AutoBrightness,
) -> std::io::Result<()> {
    use gio::glib::{self, ControlFlow, IOCondition};

    let monitor = udev::MonitorBuilder::new()?
        .match_subsystem("backlight")?
        .listen()?;
    let sender = watch_changes(bus, "display-brightness", move || {
        let value = state.lock().unwrap().display.backlight_state();
        automatic.send(Event::Backlight);
        value
    });
    glib::source::unix_fd_add_local(monitor.as_raw_fd(), IOCondition::IN, move |_, condition| {
        if condition.intersects(IOCondition::ERR | IOCondition::HUP | IOCondition::NVAL) {
            return ControlFlow::Break;
        }
        if monitor.iter().next().is_some() {
            let _ = sender.try_send(());
        }
        ControlFlow::Continue
    });
    Ok(())
}

fn is_output_event(line: &str) -> bool {
    ["monitoradded", "monitorremoved", "configreloaded"]
        .iter()
        .any(|event| line.starts_with(event))
}

fn socket() -> Option<PathBuf> {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    Some(
        runtime
            .join("hypr")
            .join(Hyprctl::instance().ok()?)
            .join(".socket2.sock"),
    )
}

pub fn watch(state: Arc<Mutex<State>>, bus: gio::DBusConnection, automatic: AutoBrightness) {
    thread::spawn(move || {
        loop {
            // Absent while Hyprland restarts; reconnect rather than ending the watch.
            let Some(stream) = socket().and_then(|path| UnixStream::connect(path).ok()) else {
                thread::sleep(Duration::from_secs(5));
                continue;
            };
            for line in BufReader::new(stream).lines() {
                let Ok(line) = line else { break };
                if [
                    "fullscreen>>",
                    "workspace>>",
                    "focusedmon>>",
                    "closewindow>>",
                ]
                .iter()
                .any(|event| line.starts_with(event))
                {
                    automatic.send(Event::Windows);
                }
                if !is_output_event(&line) {
                    continue;
                }
                // Let a burst of hot-plug events settle before reading the outputs.
                thread::sleep(Duration::from_millis(500));
                let mut state = state.lock().unwrap();
                let _ = state.display.refresh();
                signal(&bus, "display", &state.display.state());
                let mut background = state.requests.background.lock().unwrap();
                let _ = background.refresh();
                signal(&bus, "background", &background.state());
                automatic.send(Event::Outputs);
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
}

/// Follows NetworkManager; a burst of changes settles into one read and one signal.
pub fn watch_network(
    state: Arc<Mutex<State>>,
    bus: gio::DBusConnection,
) -> Option<[gio::SignalSubscription; 2]> {
    let (sender, receiver) = mpsc::channel::<Option<(String, u32)>>();
    let subscriptions =
        remya_network::nm::subscribe(move |change| drop(sender.send(change))).ok()?;
    thread::spawn(move || {
        while let Ok(first) = receiver.recv() {
            thread::sleep(Duration::from_millis(500));
            let changes = std::iter::once(first).chain(receiver.try_iter());
            let failures = changes.flatten().collect::<Vec<_>>();
            let mut state = state.lock().unwrap();
            let before = state.network.state();
            for (device, reason) in failures {
                state.network.device_failed(&device, reason);
            }
            // A failed read stays in the state and is reported like any other change.
            let _ = state.network.refresh();
            let after = state.network.state();
            if after != before {
                signal(&bus, "network", &after);
            }
        }
    });
    Some(subscriptions)
}

pub fn watch_power_sleep(
    state: Arc<Mutex<State>>,
    automatic: AutoBrightness,
) -> Option<(gio::DBusConnection, gio::SignalSubscription)> {
    let bus = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE).ok()?;
    let id = bus.subscribe_to_signal(
        Some("org.freedesktop.login1"),
        Some("org.freedesktop.login1.Manager"),
        Some("PrepareForSleep"),
        Some("/org/freedesktop/login1"),
        None,
        gio::DBusSignalFlags::NONE,
        move |signal| {
            if let Some((sleeping,)) = signal.parameters.get::<(bool,)>() {
                automatic.send(Event::Sleep(sleeping));
                state.lock().unwrap().power.sleep(sleeping);
            }
        },
    );
    Some((bus, id))
}

pub fn watch_lid(
    automatic: AutoBrightness,
) -> Option<(gio::DBusConnection, gio::SignalSubscription)> {
    const NAME: &str = "org.freedesktop.login1";
    const PATH: &str = "/org/freedesktop/login1";
    const MANAGER: &str = "org.freedesktop.login1.Manager";
    const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
    let bus = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE).ok()?;
    let handler = automatic.clone();
    let id = bus.subscribe_to_signal(
        Some(NAME),
        Some(PROPERTIES),
        Some("PropertiesChanged"),
        Some(PATH),
        Some(MANAGER),
        gio::DBusSignalFlags::NONE,
        move |signal| {
            if let Some((_, changed, _)) = signal.parameters.get::<(
                String,
                std::collections::HashMap<String, Variant>,
                Vec<String>,
            )>() && let Some(closed) = changed.get("LidClosed").and_then(Variant::get::<bool>)
            {
                handler.send(Event::Lid(closed));
            }
        },
    );
    if let Ok(value) = bus.call_sync(
        Some(NAME),
        PATH,
        PROPERTIES,
        "Get",
        Some(&(MANAGER, "LidClosed").to_variant()),
        None,
        gio::DBusCallFlags::NONE,
        3000,
        gio::Cancellable::NONE,
    ) && let Some(closed) = value
        .get::<(Variant,)>()
        .and_then(|(value,)| value.get::<bool>())
    {
        automatic.send(Event::Lid(closed));
    }
    Some((bus, id))
}
