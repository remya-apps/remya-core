use super::*;

pub(super) fn stop_scan(state: &Shared, path: String) {
    let (bus, owner) = {
        let mut s = state.borrow_mut();
        s.scan_generation += 1;
        if s.scans.remove(&path).is_none() {
            return;
        }
        s.stopping.insert(path.clone());
        s.publish();
        (s.bus.clone(), s.owner.clone())
    };
    let Some(owner) = owner else { return };
    let state = state.clone();
    spawn(&glib::MainContext::ref_thread_default(), async move {
        let result = call(&bus, &owner, &path, ADAPTER, "StopDiscovery", None, 5000).await;
        let filter = HashMap::<String, Variant>::new();
        let cleared = call(
            &bus,
            &owner,
            &path,
            ADAPTER,
            "SetDiscoveryFilter",
            Some(&(filter,).to_variant()),
            5000,
        )
        .await;
        let mut s = state.borrow_mut();
        s.stopping.remove(&path);
        if s.owner.as_deref() == Some(&owner) {
            if let Err(error) = result {
                s.error = Some(format!("Cannot stop Bluetooth scan: {error}"));
                // Keep ownership on failure so cleanup can be retried.
                s.scans
                    .insert(path, Instant::now() + Duration::from_secs(5));
            } else if let Err(error) = cleared {
                s.error = Some(format!("Cannot clear Bluetooth scan filter: {error}"));
            }
        }
        s.refresh();
    });
}
pub(super) fn cancel(state: &Shared, reason: &str) {
    let (bus, owner, path) = {
        let mut s = state.borrow_mut();
        if !s.running() || s.operation["kind"] != "pair" {
            return;
        }
        let path = s.operation["device"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        s.reject_prompt("Canceled");
        s.operation["status"] = json!("cancelled");
        s.deadline = None;
        s.error = if reason.is_empty() {
            None
        } else {
            Some(reason.into())
        };
        s.publish();
        (s.bus.clone(), s.owner.clone(), path)
    };
    if let Some(owner) = owner {
        let state = state.clone();
        spawn(&glib::MainContext::ref_thread_default(), async move {
            let result = call(&bus, &owner, &path, DEVICE, "CancelPairing", None, 5000).await;
            if let Err(error) = result
                && !error.contains("org.bluez.Error.DoesNotExist")
            {
                let mut s = state.borrow_mut();
                s.error = Some(format!("Cannot cancel pairing: {error}"));
                s.publish();
            }
        });
    }
}
pub(super) fn cleanup(state: &Shared) {
    state.borrow_mut().scan_generation += 1;
    cancel(state, "");
    let scans = state.borrow().scans.keys().cloned().collect::<Vec<_>>();
    for scan in scans {
        stop_scan(state, scan);
    }
}

pub(super) fn command(state: &Shared, id: &str, request: Request) -> Result<Value, String> {
    if id == "read" {
        state.borrow_mut().refresh();
        return Ok(state.borrow().publish());
    }
    if id == "power-all" {
        let mut s = state.borrow_mut();
        s.refresh();
        if !s.available {
            return Err("Unavailable:Bluetooth service is not available".into());
        }
        if s.running() || !s.stopping.is_empty() {
            return Err("Bluetooth operation or scan cleanup is still in progress".into());
        }
        let enabled = request
            .enabled
            .ok_or_else(|| invalid("enabled is required"))?;
        let owner = s.owner.clone().ok_or("Bluetooth service is unavailable")?;
        let adapters: Vec<_> = s
            .objects
            .iter()
            .filter(|(_, v)| v.contains_key(ADAPTER))
            .map(|(p, _)| p.as_str().to_owned())
            .collect();
        let mut errors = vec![];
        for adapter in &adapters {
            let result = s
                .sync(
                    &owner,
                    adapter,
                    PROPERTIES,
                    "Set",
                    Some(&(ADAPTER, "Powered", enabled.to_variant()).to_variant()),
                )
                .and_then(|_| {
                    s.sync(
                        &owner,
                        adapter,
                        PROPERTIES,
                        "Get",
                        Some(&(ADAPTER, "Powered").to_variant()),
                    )
                })
                .and_then(|v| {
                    if v.get::<(Variant,)>().and_then(|v| v.0.get::<bool>()) == Some(enabled) {
                        Ok(())
                    } else {
                        Err("Bluetooth power readback did not match".into())
                    }
                });
            if let Err(error) = result {
                errors.push(format!("{adapter}: {error}"));
            }
        }
        s.refresh();
        let value = s.publish();
        return if errors.is_empty() {
            Ok(value)
        } else {
            Err(errors.join("; "))
        };
    }
    if id == "cleanup" {
        cleanup(state);
        return Ok(state.borrow().publish());
    }
    if id == "bluetooth.respond" {
        return state.borrow_mut().respond(&request);
    }
    if id == "bluetooth.cancel" {
        cancel(state, "");
        return Ok(state.borrow().publish());
    }
    let (bus, owner, adapter, device, serial) = {
        let mut s = state.borrow_mut();
        if !s.available {
            return Err("Unavailable:Bluetooth service is not available".into());
        }
        let adapter = s.adapter(&request)?;
        let device = if [
            "bluetooth.pair",
            "bluetooth.connect",
            "bluetooth.disconnect",
            "bluetooth.forget",
        ]
        .contains(&id)
        {
            Some(s.device(&request)?)
        } else {
            None
        };
        if id == "bluetooth.scan" || id == "bluetooth.discoverable" || id == "bluetooth.enabled" {
            request
                .enabled
                .ok_or_else(|| invalid("enabled must be true or false"))?;
        }
        if (id == "bluetooth.scan" || id == "bluetooth.discoverable")
            && request.enabled == Some(false)
        {
            drop(s);
            stop_scan(state, adapter);
            return Ok(state.borrow().publish());
        }
        if s.stopping.contains(&adapter) {
            return Err("Bluetooth scan cleanup is still in progress".into());
        }
        if s.running() {
            return Err("A Bluetooth operation is already in progress".into());
        }
        if !is_setting(id) {
            return Err(invalid("Unknown Bluetooth action"));
        }
        s.next += 1;
        let serial = s.next;
        s.operation = json!({"id":serial,"kind":id.trim_start_matches("bluetooth."),"status":"running","adapter":adapter,"device":device});
        s.error = None;
        if id == "bluetooth.pair" {
            s.deadline = Some(Instant::now() + Duration::from_secs(120));
        }
        s.publish();
        (
            s.bus.clone(),
            s.owner.clone().unwrap(),
            adapter,
            device,
            serial,
        )
    };
    let kind = id.to_owned();
    let state_clone = state.clone();
    spawn(&glib::MainContext::ref_thread_default(), async move {
        let result = perform(
            &state_clone,
            &bus,
            &owner,
            &kind,
            &adapter,
            device.as_deref(),
            request,
        )
        .await;
        let mut s = state_clone.borrow_mut();
        if s.operation["id"] == serial && s.running() {
            s.refresh();
            if s.running() {
                s.finish(result);
            }
        }
    });
    Ok(state.borrow().publish())
}
pub(super) async fn perform(
    state: &Shared,
    bus: &gio::DBusConnection,
    owner: &str,
    kind: &str,
    adapter: &str,
    device: Option<&str>,
    request: Request,
) -> Result<(), String> {
    let serial = state.borrow().operation["id"].clone();
    let active = || {
        let s = state.borrow();
        s.running() && s.operation["id"] == serial && s.owner.as_deref() == Some(owner)
    };
    match kind {
        "bluetooth.enabled" => {
            let enabled = request.enabled.unwrap();
            call(
                bus,
                owner,
                adapter,
                PROPERTIES,
                "Set",
                Some(&(ADAPTER, "Powered", enabled.to_variant()).to_variant()),
                20_000,
            )
            .await?;
            let read = call(
                bus,
                owner,
                adapter,
                PROPERTIES,
                "Get",
                Some(&(ADAPTER, "Powered").to_variant()),
                5000,
            )
            .await?;
            if read.get::<(Variant,)>().and_then(|v| v.0.get::<bool>()) != Some(enabled) {
                return Err("Bluetooth power readback did not match".into());
            }
        }
        "bluetooth.scan" | "bluetooth.discoverable" => {
            let generation = state.borrow().scan_generation;
            let visible = kind == "bluetooth.discoverable";
            let filter = HashMap::from([
                ("Transport", "auto".to_variant()),
                ("Discoverable", visible.to_variant()),
            ]);
            call(
                bus,
                owner,
                adapter,
                ADAPTER,
                "SetDiscoveryFilter",
                Some(&(filter,).to_variant()),
                5000,
            )
            .await?;
            let existing = state.borrow().scans.contains_key(adapter);
            if !existing {
                call(bus, owner, adapter, ADAPTER, "StartDiscovery", None, 5000).await?;
            }
            state
                .borrow_mut()
                .scans
                .insert(adapter.into(), Instant::now() + Duration::from_secs(60));
            if state.borrow().scan_generation != generation || !active() {
                stop_scan(state, adapter.into());
            }
        }
        "bluetooth.pair" => {
            if !state.borrow().registered {
                let path = ObjectPath::try_from(AGENT_PATH).unwrap();
                call(
                    bus,
                    owner,
                    "/org/bluez",
                    "org.bluez.AgentManager1",
                    "RegisterAgent",
                    Some(&(path, "KeyboardDisplay").to_variant()),
                    5000,
                )
                .await?;
                if state.borrow().owner.as_deref() == Some(owner) {
                    state.borrow_mut().registered = true;
                }
            }
            if !active() {
                return Err("Pairing was cancelled".into());
            }
            let path = device.unwrap();
            // The service deadline must cancel BlueZ before the transport gives up.
            call(bus, owner, path, DEVICE, "Pair", None, 130_000).await?;
            if !active() {
                return Err("Pairing was cancelled".into());
            }
            {
                let mut s = state.borrow_mut();
                s.deadline = None;
                s.reject_prompt("Canceled");
                s.publish();
            }
            // A successful bond survives a failed profile connection.
            call(bus, owner, path, DEVICE, "Connect", None, 20_000)
                .await
                .map_err(|e| format!("Paired, but could not connect: {e}"))?;
            verify(bus, owner, path, "Paired", true).await?;
            verify(bus, owner, path, "Connected", true).await?;
        }
        "bluetooth.connect" | "bluetooth.disconnect" => {
            let connect = kind == "bluetooth.connect";
            call(
                bus,
                owner,
                device.unwrap(),
                DEVICE,
                if connect { "Connect" } else { "Disconnect" },
                None,
                20_000,
            )
            .await?;
            verify(bus, owner, device.unwrap(), "Connected", connect).await?;
        }
        "bluetooth.forget" => {
            let path =
                ObjectPath::try_from(device.unwrap()).map_err(|_| invalid("Invalid device"))?;
            call(
                bus,
                owner,
                adapter,
                ADAPTER,
                "RemoveDevice",
                Some(&(path,).to_variant()),
                20_000,
            )
            .await?;
            let value = call(
                bus,
                owner,
                "/",
                "org.freedesktop.DBus.ObjectManager",
                "GetManagedObjects",
                None,
                5000,
            )
            .await?;
            let objects = value.get::<(Objects,)>().ok_or("Invalid BlueZ state")?.0;
            if objects.iter().any(|(p, i)| {
                p.as_str() == device.unwrap()
                    && i.get(DEVICE)
                        .is_some_and(|p| flag(p, "Paired") || flag(p, "Bonded"))
            }) {
                return Err("Device is still paired after removal".into());
            }
        }
        _ => return Err(invalid("Unknown Bluetooth action")),
    }
    Ok(())
}
pub(super) async fn verify(
    bus: &gio::DBusConnection,
    owner: &str,
    path: &str,
    property: &str,
    expected: bool,
) -> Result<(), String> {
    let value = call(
        bus,
        owner,
        path,
        PROPERTIES,
        "Get",
        Some(&(DEVICE, property).to_variant()),
        5000,
    )
    .await?;
    if value.get::<(Variant,)>().and_then(|v| v.0.get::<bool>()) != Some(expected) {
        return Err(format!("Bluetooth {property} readback did not match"));
    }
    Ok(())
}
