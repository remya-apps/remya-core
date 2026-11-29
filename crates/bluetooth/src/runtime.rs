use super::*;
use gio::glib::{self, variant::ToVariant};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};

mod actions;
mod agent;
use actions::{cancel, cleanup, command, stop_scan};
use agent::{AGENT_XML, agent};

type Shared = Rc<RefCell<Runtime>>;
struct Runtime {
    bus: gio::DBusConnection,
    owner: Option<String>,
    registered: bool,
    objects: Objects,
    scans: HashMap<String, Instant>,
    stopping: std::collections::HashSet<String>,
    scan_generation: u64,
    operation: Value,
    prompt: Value,
    pending: Option<gio::DBusMethodInvocation>,
    next: u64,
    deadline: Option<Instant>,
    error: Option<String>,
    available: bool,
    output: Arc<Mutex<Value>>,
    dirty: Arc<AtomicBool>,
}
impl Runtime {
    fn publish(&self) -> Value {
        let mut value = snapshot(&self.objects);
        value["available"] = json!(self.available);
        value["error"] = json!(self.error);
        value["operation"] = self.operation.clone();
        value["prompt"] = self.prompt.clone();
        let mut scans = self.scans.keys().cloned().collect::<Vec<_>>();
        scans.sort();
        value["scanning"] = json!(scans);
        let mut saved = self.output.lock().unwrap();
        if *saved != value {
            *saved = value.clone();
            self.dirty.store(true, Ordering::Release);
        }
        value
    }
    fn sync(
        &self,
        destination: &str,
        path: &str,
        interface: &str,
        method: &str,
        args: Option<&Variant>,
    ) -> Result<Variant, String> {
        self.bus
            .call_sync(
                Some(destination),
                path,
                interface,
                method,
                args,
                None,
                gio::DBusCallFlags::NO_AUTO_START,
                3000,
                gio::Cancellable::NONE,
            )
            .map_err(|e| e.to_string())
    }
    fn refresh(&mut self) {
        let owner = self
            .sync(
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "GetNameOwner",
                Some(&(BLUEZ,).to_variant()),
            )
            .ok()
            .and_then(|v| v.get::<(String,)>().map(|v| v.0));
        if self.owner != owner {
            self.registered = false;
            self.scans.clear();
            self.stopping.clear();
            if self.running() {
                self.finish(Err("Bluetooth service changed during the operation".into()));
            }
            self.owner = owner;
        }
        let result = self
            .owner
            .as_deref()
            .ok_or_else(|| "Bluetooth service is not running".to_owned())
            .and_then(|owner| {
                self.sync(
                    owner,
                    "/",
                    "org.freedesktop.DBus.ObjectManager",
                    "GetManagedObjects",
                    None,
                )
            })
            .and_then(|v| {
                v.get::<(Objects,)>()
                    .map(|v| v.0)
                    .ok_or_else(|| "Invalid BlueZ device state".into())
            });
        match result {
            Ok(objects) => {
                self.objects = objects;
                self.available = true;
                if self.error.as_deref().is_some_and(|e| {
                    e == "Bluetooth service is not running" || e == "Invalid BlueZ device state"
                }) {
                    self.error = None;
                }
                self.scans.retain(|path, _| {
                    self.objects.iter().any(|(p, interfaces)| {
                        p.as_str() == path
                            && interfaces.get(ADAPTER).is_some_and(|p| flag(p, "Powered"))
                    })
                });
                if self.running() {
                    let path = self.operation["device"]
                        .as_str()
                        .or_else(|| self.operation["adapter"].as_str())
                        .unwrap_or_default();
                    if self.operation["kind"] != "forget"
                        && !self.objects.keys().any(|p| p.as_str() == path)
                    {
                        self.finish(Err("Bluetooth device or adapter was removed".into()));
                    }
                }
            }
            Err(error) => {
                self.available = false;
                self.error = Some(error);
            }
        }
        self.publish();
    }
    fn running(&self) -> bool {
        self.operation["status"] == "running"
    }
    fn finish(&mut self, result: Result<(), String>) {
        self.reject_prompt("Canceled");
        self.deadline = None;
        match result {
            Ok(()) => {
                self.operation["status"] = json!("completed");
                self.error = None;
            }
            Err(error) => {
                self.operation["status"] = json!("failed");
                self.error = Some(error);
            }
        }
        self.publish();
    }
    fn reject_prompt(&mut self, kind: &str) {
        if let Some(invocation) = self.pending.take() {
            invocation
                .return_dbus_error(&format!("org.bluez.Error.{kind}"), "Pairing request ended");
        }
        self.prompt = Value::Null;
    }
    fn adapter(&self, request: &Request) -> Result<String, String> {
        let path = request
            .adapter
            .as_deref()
            .ok_or_else(|| invalid("An adapter is required"))?;
        if !self
            .objects
            .iter()
            .any(|(p, i)| p.as_str() == path && i.contains_key(ADAPTER))
        {
            return Err(invalid("Adapter no longer exists"));
        }
        Ok(path.into())
    }
    fn device(&self, request: &Request) -> Result<String, String> {
        let adapter = self.adapter(request)?;
        let path = request
            .device
            .as_deref()
            .ok_or_else(|| invalid("A device is required"))?;
        if !self.objects.iter().any(|(p, i)| {
            p.as_str() == path
                && i.get(DEVICE)
                    .is_some_and(|d| string(d, "Adapter").as_deref() == Some(&adapter))
        }) {
            return Err(invalid("Device does not belong to this adapter"));
        }
        Ok(path.into())
    }
    fn respond(&mut self, request: &Request) -> Result<Value, String> {
        if self.pending.is_none() || request.request != self.prompt["id"].as_u64() {
            return Err(invalid("Pairing request expired"));
        }
        if request.accept == Some(false) {
            self.reject_prompt("Rejected");
            return Ok(self.publish());
        }
        let reply = match self.prompt["kind"].as_str().unwrap_or_default() {
            "RequestPinCode" => {
                let pin = request
                    .pin
                    .as_deref()
                    .filter(|s| {
                        !s.is_empty()
                            && s.len() <= 16
                            && s.chars().all(|c| c.is_ascii_alphanumeric())
                    })
                    .ok_or_else(|| invalid("PIN must contain 1 to 16 ASCII letters or digits"))?;
                (pin,).to_variant()
            }
            "RequestPasskey" => (request
                .passkey
                .filter(|p| *p <= 999_999)
                .ok_or_else(|| invalid("Passkey must be between 000000 and 999999"))?,)
                .to_variant(),
            _ => {
                if request.accept != Some(true) {
                    return Err(invalid("Confirm or reject this pairing request"));
                }
                ().to_variant()
            }
        };
        self.pending.take().unwrap().return_value(Some(&reply));
        self.prompt = Value::Null;
        Ok(self.publish())
    }
}

async fn call(
    bus: &gio::DBusConnection,
    owner: &str,
    path: &str,
    interface: &str,
    method: &str,
    args: Option<&Variant>,
    timeout: i32,
) -> Result<Variant, String> {
    bus.call_future(
        Some(owner),
        path,
        interface,
        method,
        args,
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        timeout,
    )
    .await
    .map_err(|e| e.to_string())
}
fn spawn(context: &glib::MainContext, work: impl std::future::Future<Output = ()> + 'static) {
    drop(context.spawn_local(work));
}

pub(super) fn run(
    receiver: mpsc::Receiver<Command>,
    output: Arc<Mutex<Value>>,
    dirty: Arc<AtomicBool>,
) -> Result<(), String> {
    let context = glib::MainContext::new();
    context
        .with_thread_default(|| {
            let address =
                gio::dbus_address_get_for_bus_sync(gio::BusType::System, gio::Cancellable::NONE)
                    .map_err(|e| e.to_string())?;
            let bus = gio::DBusConnection::for_address_sync(
                &address,
                gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
                    | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
                None,
                gio::Cancellable::NONE,
            )
            .map_err(|e| e.to_string())?;
            let state = Rc::new(RefCell::new(Runtime {
                bus: bus.clone(),
                owner: None,
                registered: false,
                objects: Objects::new(),
                scans: HashMap::new(),
                stopping: std::collections::HashSet::new(),
                scan_generation: 0,
                operation: Value::Null,
                prompt: Value::Null,
                pending: None,
                next: 0,
                deadline: None,
                error: None,
                available: false,
                output,
                dirty,
            }));
            let weak = Rc::downgrade(&state);
            let info = gio::DBusNodeInfo::for_xml(AGENT_XML)
                .unwrap()
                .lookup_interface(AGENT)
                .unwrap();
            let registration = bus
                .register_object(AGENT_PATH, &info)
                .method_call(move |_, sender, _, _, method, args, invocation| {
                    if let Some(state) = weak.upgrade() {
                        agent(&state, sender, method, &args, invocation);
                    } else {
                        invocation
                            .return_dbus_error("org.bluez.Error.Canceled", "Settings stopped");
                    }
                })
                .build()
                .map_err(|e| e.to_string())?;
            let changed = Rc::new(Cell::new(false));
            let invalidate = changed.clone();
            let _objects = bus.subscribe_to_signal(
                Some(BLUEZ),
                None,
                None,
                None,
                None,
                gio::DBusSignalFlags::NONE,
                move |_| invalidate.set(true),
            );
            let invalidate = changed.clone();
            let _owner = bus.subscribe_to_signal(
                Some("org.freedesktop.DBus"),
                Some("org.freedesktop.DBus"),
                Some("NameOwnerChanged"),
                None,
                Some(BLUEZ),
                gio::DBusSignalFlags::NONE,
                move |_| invalidate.set(true),
            );
            state.borrow_mut().refresh();
            context.block_on(async {
                let mut next_refresh = Instant::now();
                let mut last_refresh = Instant::now();
                loop {
                    match receiver.try_recv() {
                        Ok(command_) => {
                            let result = command(&state, &command_.id, command_.request);
                            let _ = command_.reply.send(result);
                        }
                        Err(mpsc::TryRecvError::Disconnected) => {
                            cleanup(&state);
                            break;
                        }
                        Err(mpsc::TryRecvError::Empty) => {}
                    }
                    let now = Instant::now();
                    if now >= next_refresh
                        || (changed.get()
                            && now.duration_since(last_refresh) >= Duration::from_millis(250))
                    {
                        state.borrow_mut().refresh();
                        changed.set(false);
                        last_refresh = now;
                        next_refresh = now + Duration::from_secs(2);
                    }
                    let expired = state
                        .borrow()
                        .scans
                        .iter()
                        .filter(|(_, deadline)| **deadline <= now)
                        .map(|(path, _)| path.clone())
                        .collect::<Vec<_>>();
                    for path in expired {
                        stop_scan(&state, path);
                    }
                    if state.borrow().deadline.is_some_and(|d| d <= now) {
                        cancel(&state, "Bluetooth pairing timed out");
                    }
                    glib::timeout_future(Duration::from_millis(50)).await;
                }
                glib::timeout_future(Duration::from_millis(100)).await;
            });
            let _ = bus.unregister_object(registration);
            let _ = bus.close_sync(gio::Cancellable::NONE);
            Ok(())
        })
        .map_err(|e| e.to_string())?
}
