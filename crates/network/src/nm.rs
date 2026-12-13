//! NetworkManager over the system D-Bus. Passwords are written, never read back.
use crate::{
    Active, Backend, Change, Device, Hotspot, Ip, Network, NewNetwork, Prefs, Profile, Security,
    Snapshot,
};
use gio::{
    SignalSubscription,
    glib::{Variant, variant::ObjectPath, variant::ToVariant},
};
use std::{collections::HashMap, path::Path, process::Command, rc::Rc};

mod parse;
mod settings;

use parse::*;
use settings::*;

const NM: &str = "org.freedesktop.NetworkManager";
const ROOT: &str = "/org/freedesktop/NetworkManager";
const SETTINGS: &str = "/org/freedesktop/NetworkManager/Settings";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const CONNECTION: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
const ACCESS_POINT: &str = "org.freedesktop.NetworkManager.AccessPoint";
const WIFI_SETTING: &str = "802-11-wireless";
const SECURITY_SETTING: &str = "802-11-wireless-security";
const ETHERNET_SETTING: &str = "802-3-ethernet";
/// Lets polkit ask for authorization only on explicit writes.
const WRITE_TIMEOUT_MS: i32 = 120_000;

type Props = HashMap<String, Variant>;
type Settings = HashMap<String, Props>;

pub struct RealNm;

fn bus() -> Result<gio::DBusConnection, String> {
    gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE).map_err(|e| e.to_string())
}

fn read_call(
    bus: &gio::DBusConnection,
    path: &str,
    interface: &str,
    method: &str,
    args: Option<&Variant>,
) -> Result<Variant, String> {
    // Reading state must not start a stopped NetworkManager through D-Bus activation.
    bus.call_sync(
        Some(NM),
        path,
        interface,
        method,
        args,
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        5000,
        gio::Cancellable::NONE,
    )
    .map_err(|e| format!("Cannot read NetworkManager: {e}"))
}

fn write_call(
    path: &str,
    interface: &str,
    method: &str,
    args: &Variant,
) -> Result<Variant, String> {
    bus()?
        .call_sync(
            Some(NM),
            path,
            interface,
            method,
            Some(args),
            None,
            gio::DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION,
            WRITE_TIMEOUT_MS,
            gio::Cancellable::NONE,
        )
        .map_err(|e| format!("NetworkManager rejected the change: {e}"))
}

/// Live radio preferences, including WWAN even when no modem is attached.
pub(crate) fn radios() -> Result<(bool, bool), String> {
    let reply = read_call(
        &bus()?,
        ROOT,
        PROPERTIES,
        "GetAll",
        Some(&(NM,).to_variant()),
    )?;
    let props = reply
        .get::<(Props,)>()
        .ok_or("Invalid NetworkManager radio state")?
        .0;
    Ok((
        number(&props, "WirelessEnabled").ok_or("Missing Wi-Fi radio state")?,
        number(&props, "WwanEnabled").ok_or("Missing WWAN radio state")?,
    ))
}

pub(crate) fn set_radio(property: &str, enabled: bool) -> Result<(), String> {
    if !["WirelessEnabled", "WwanEnabled"].contains(&property) {
        return Err("Invalid radio property".into());
    }
    write_call(
        ROOT,
        PROPERTIES,
        "Set",
        &(NM, property, enabled.to_variant()).to_variant(),
    )
    .map(drop)
}

fn object(path: &str) -> Result<ObjectPath, String> {
    ObjectPath::try_from(path.to_owned()).map_err(|_| format!("Invalid object path: {path}"))
}

/// NetworkManager does not publish its Wi-Fi backend; its configuration names it.
/// shortcut: ignores section scoping and file precedence; read `NetworkManager --print-config` if that matters.
fn wifi_backend() -> &'static str {
    let mut files = vec![std::path::PathBuf::from(
        "/etc/NetworkManager/NetworkManager.conf",
    )];
    for dir in [
        "/usr/lib/NetworkManager/conf.d",
        "/run/NetworkManager/conf.d",
        "/etc/NetworkManager/conf.d",
    ] {
        if let Ok(entries) = std::fs::read_dir(dir) {
            files.extend(entries.flatten().map(|e| e.path()));
        }
    }
    let iwd = files
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .any(|text| {
            text.lines()
                .any(|line| line.replace(' ', "").trim() == "wifi.backend=iwd")
        });
    if iwd { "iwd" } else { "wpa_supplicant" }
}

impl Backend for RealNm {
    fn read(&self) -> Result<Snapshot, String> {
        let bus = bus()?;
        let reply = read_call(
            &bus,
            "/org/freedesktop",
            "org.freedesktop.DBus.ObjectManager",
            "GetManagedObjects",
            None,
        )?;
        let mut objects: HashMap<String, HashMap<String, Props>> = HashMap::new();
        for entry in children(&reply.child_value(0)) {
            let path = entry.child_value(0).str().unwrap_or_default().to_owned();
            let value = entry
                .child_value(1)
                .get::<HashMap<String, Props>>()
                .ok_or("Invalid NetworkManager object")?;
            objects.insert(path, value);
        }
        let manager = objects
            .get(ROOT)
            .and_then(|o| o.get(NM))
            .ok_or("NetworkManager object is missing")?;
        let permissions = read_call(&bus, ROOT, NM, "GetPermissions", None)?
            .get::<(HashMap<String, String>,)>()
            .ok_or("Invalid NetworkManager permissions")?
            .0;
        let config = |props: &Props, key: &str, interface: &str| {
            string(props, key).and_then(|path| objects.get(&path)?.get(interface))
        };
        let mut profiles = vec![];
        for (path, interfaces) in &objects {
            let Some(props) = interfaces.get(CONNECTION) else {
                continue;
            };
            let settings = read_call(&bus, path, CONNECTION, "GetSettings", None)?
                .get::<(Settings,)>()
                .ok_or("Invalid connection settings")?
                .0;
            if let Some(profile) = profile(path, props, &settings)? {
                profiles.push(profile);
            }
        }
        let active: Vec<Active> = objects
            .iter()
            .filter_map(|(path, o)| {
                let props = o.get(ACTIVE)?;
                Some(Active {
                    path: path.clone(),
                    uuid: string(props, "Uuid")?,
                    name: string(props, "Id")?,
                    kind: string(props, "Type").unwrap_or_default(),
                    state: number(props, "State").unwrap_or(0),
                })
            })
            .collect();
        let mut devices = vec![];
        for (path, interfaces) in &objects {
            let Some(props) = interfaces.get(DEVICE) else {
                continue;
            };
            let kind = number::<u32>(props, "DeviceType").unwrap_or(0);
            // Loopback and the Wi-Fi P2P companion are not network adapters.
            if kind == 30 || kind == 32 || !number(props, "Real").unwrap_or(true) {
                continue;
            }
            let wireless = interfaces.get(WIRELESS);
            let current = wireless.and_then(|w| string(w, "ActiveAccessPoint"));
            let mut networks = vec![];
            if let Some(list) = wireless.and_then(|w| w.get("AccessPoints")) {
                for item in children(list) {
                    let ap_path = item.str().unwrap_or_default();
                    let ap = objects.get(ap_path).and_then(|o| o.get(ACCESS_POINT));
                    networks.extend(ap.and_then(|p| access_point(p, current.as_deref(), ap_path)));
                }
            }
            let active_path = string(props, "ActiveConnection");
            let connection = active
                .iter()
                .find(|a| Some(&a.path) == active_path.as_ref());
            let v4 = config(
                props,
                "Ip4Config",
                "org.freedesktop.NetworkManager.IP4Config",
            );
            let v6 = config(
                props,
                "Ip6Config",
                "org.freedesktop.NetworkManager.IP6Config",
            );
            let speed = wireless
                .and_then(|w| number::<u32>(w, "Bitrate").map(|kbit| kbit / 1000))
                .or_else(|| {
                    interfaces
                        .get("org.freedesktop.NetworkManager.Device.Wired")
                        .and_then(|w| number::<u32>(w, "Speed"))
                })
                .filter(|speed| *speed > 0);
            let mut dns = addresses(v4, "NameserverData", "address", false);
            dns.extend(ipv6_dns(v6));
            let interface = string(props, "Interface").unwrap_or_default();
            // NM_WIFI_DEVICE_CAP_AP, FREQ_VALID, FREQ_2GHZ and FREQ_5GHZ.
            const AP: u32 = 0x40;
            const FREQ_VALID: u32 = 0x100;
            const FREQ_2GHZ: u32 = 0x200;
            const FREQ_5GHZ: u32 = 0x400;
            let caps = wireless
                .and_then(|w| number::<u32>(w, "WirelessCapabilities"))
                .unwrap_or(0);
            devices.push(Device {
                path: path.clone(),
                physical: is_physical(props, &interface),
                interface,
                kind: kind_name(kind).into(),
                state: state_name(number(props, "State").unwrap_or(0)).into(),
                hardware_address: string(props, "HwAddress"),
                connection: connection.map(|c| c.name.clone()),
                uuid: connection.map(|c| c.uuid.clone()),
                speed_mbps: speed,
                ipv4: addresses(v4, "AddressData", "address", true),
                gateway: v4
                    .and_then(|c| string(c, "Gateway"))
                    .or_else(|| v6.and_then(|c| string(c, "Gateway"))),
                dns,
                ipv6: addresses(v6, "AddressData", "address", true),
                networks,
                ap: caps & AP != 0,
                bands: if wireless.is_none() {
                    vec![]
                } else if caps & FREQ_VALID == 0 {
                    vec!["2.4".into(), "5".into()]
                } else {
                    [(FREQ_2GHZ, "2.4"), (FREQ_5GHZ, "5")]
                        .iter()
                        .filter(|(flag, _)| caps & flag != 0)
                        .map(|(_, band)| (*band).to_owned())
                        .collect()
                },
            });
        }
        let primary = string(manager, "PrimaryConnection");
        let primary_uuid = primary
            .as_ref()
            .and_then(|path| objects.get(path)?.get(ACTIVE))
            .and_then(|props| string(props, "Uuid"));
        let connectivity_check_enabled = number(manager, "ConnectivityCheckEnabled");
        Ok(crate::finish_snapshot(Snapshot {
            connectivity: match number::<u32>(manager, "Connectivity").unwrap_or(0) {
                1 => "none",
                2 => "portal",
                3 => "limited",
                4 => "full",
                _ => "unknown",
            }
            .into(),
            connectivity_check_available: connectivity_check_enabled.is_some()
                && number(manager, "ConnectivityCheckAvailable").unwrap_or(false),
            connectivity_check_enabled,
            wifi_backend: wifi_backend().into(),
            dns_mode: read_call(
                &bus,
                "/org/freedesktop/NetworkManager/DnsManager",
                PROPERTIES,
                "Get",
                Some(&("org.freedesktop.NetworkManager.DnsManager", "Mode").to_variant()),
            )
            .ok()
            .and_then(|reply| reply.child_value(0).as_variant()?.str().map(str::to_owned))
            .unwrap_or_else(|| "unknown".into()),
            check_uri: string(manager, "ConnectivityCheckUri"),
            wifi_enabled: number(manager, "WirelessEnabled").unwrap_or(false),
            wifi_hardware_enabled: number(manager, "WirelessHardwareEnabled").unwrap_or(false),
            primary_uuid,
            permissions: permissions.into_iter().collect(),
            devices,
            profiles,
            active,
        }))
    }

    fn set_wifi(&self, enabled: bool) -> Result<(), String> {
        write_call(
            ROOT,
            PROPERTIES,
            "Set",
            &(NM, "WirelessEnabled", enabled.to_variant()).to_variant(),
        )
        .map(drop)
    }

    fn set_connectivity_check(&self, enabled: bool) -> Result<(), String> {
        write_call(
            ROOT,
            PROPERTIES,
            "Set",
            &(NM, "ConnectivityCheckEnabled", enabled.to_variant()).to_variant(),
        )
        .map(drop)
    }

    fn deactivate(&self, active: &str) -> Result<(), String> {
        write_call(
            ROOT,
            NM,
            "DeactivateConnection",
            &(object(active)?,).to_variant(),
        )
        .map(drop)
    }

    fn reapply(&self, device: &str) -> Result<(), String> {
        write_call(
            device,
            DEVICE,
            "Reapply",
            &(Settings::new(), 0u64, 0u32).to_variant(),
        )
        .map(drop)
    }

    fn import(&self, kind: &str, path: &Path) -> Result<(), String> {
        // nmcli carries NetworkManager's own WireGuard and VPN-plugin importers.
        let output = Command::new("nmcli")
            .args(["connection", "import", "type", kind, "file"])
            .arg(path)
            .env("LC_ALL", "C")
            .output()
            .map_err(|e| format!("Cannot run nmcli: {e}"))?;
        if output.status.success() {
            return Ok(());
        }
        let message = String::from_utf8_lossy(&output.stderr);
        Err(format!(
            "NetworkManager could not import the file: {}",
            message.trim().trim_start_matches("Error: ")
        ))
    }

    fn scan(&self, device: &str) -> Result<(), String> {
        match write_call(
            device,
            WIRELESS,
            "RequestScan",
            &(Props::new(),).to_variant(),
        ) {
            // NetworkManager rate-limits scans; the previous results are still fresh.
            Err(e) if e.contains("NotAllowed") => Ok(()),
            result => result.map(drop),
        }
    }

    fn disconnect(&self, device: &str) -> Result<(), String> {
        bus()?
            .call_sync(
                Some(NM),
                device,
                DEVICE,
                "Disconnect",
                None,
                None,
                gio::DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION,
                WRITE_TIMEOUT_MS,
                gio::Cancellable::NONE,
            )
            .map(drop)
            .map_err(|e| format!("NetworkManager rejected the change: {e}"))
    }

    fn activate(&self, profile: &str, device: &str) -> Result<String, String> {
        let reply = write_call(
            ROOT,
            NM,
            "ActivateConnection",
            &(object(profile)?, object(device)?, object("/")?).to_variant(),
        )?;
        Ok(reply.child_value(0).str().unwrap_or_default().to_owned())
    }

    fn add_activate(&self, spec: &NewNetwork, device: &str) -> Result<(String, String), String> {
        // Kept in memory until it works, so a wrong password leaves no broken profile.
        let options = Props::from([("persist".to_owned(), "memory".to_variant())]);
        let reply = write_call(
            ROOT,
            NM,
            "AddAndActivateConnection2",
            &(new_settings(spec)?, object(device)?, object("/")?, options).to_variant(),
        )?;
        let path = |i| reply.child_value(i).str().unwrap_or_default().to_owned();
        Ok((path(0), path(1)))
    }

    fn add(&self, spec: &NewNetwork) -> Result<(), String> {
        write_call(
            SETTINGS,
            "org.freedesktop.NetworkManager.Settings",
            "AddConnection",
            &(new_settings(spec)?,).to_variant(),
        )
        .map(drop)
    }

    fn update(&self, profile: &str, change: &Change) -> Result<(), String> {
        let bus = bus()?;
        let mut settings = read_call(&bus, profile, CONNECTION, "GetSettings", None)?
            .get::<(Settings,)>()
            .ok_or("Invalid connection settings")?
            .0;
        match change {
            Change::Prefs(prefs) => write_prefs(&mut settings, prefs),
            // Flags 0 moves an agent-owned password into NetworkManager's own storage.
            Change::Password(value) => {
                let target = settings.entry(SECURITY_SETTING.into()).or_default();
                target.insert("psk".into(), value.to_variant());
                target.insert("psk-flags".into(), 0u32.to_variant());
            }
        }
        // GetSettings omits secrets; NetworkManager keeps stored ones when none are sent.
        write_call(profile, CONNECTION, "Update", &(settings,).to_variant()).map(drop)
    }

    fn forget(&self, profile: &str) -> Result<(), String> {
        bus()?
            .call_sync(
                Some(NM),
                profile,
                CONNECTION,
                "Delete",
                None,
                None,
                gio::DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION,
                WRITE_TIMEOUT_MS,
                gio::Cancellable::NONE,
            )
            .map(drop)
            .map_err(|e| format!("NetworkManager rejected the change: {e}"))
    }

    fn save(&self, profile: &str) -> Result<(), String> {
        bus()?
            .call_sync(
                Some(NM),
                profile,
                CONNECTION,
                "Save",
                None,
                None,
                gio::DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION,
                WRITE_TIMEOUT_MS,
                gio::Cancellable::NONE,
            )
            .map(drop)
            .map_err(|e| format!("Cannot save the network: {e}"))
    }

    fn open(&self, uri: &str) -> Result<(), String> {
        Command::new("xdg-open")
            .arg(uri)
            .spawn()
            .map(drop)
            .map_err(|e| e.to_string())
    }
}

/// Subscribes to every NetworkManager change except signal-strength and counter noise.
/// The returned subscriptions must stay alive for as long as changes are wanted.
pub fn subscribe(
    on_change: impl Fn(Option<(String, u32)>) + 'static,
) -> Result<[SignalSubscription; 2], String> {
    let bus = bus()?;
    let notify = Rc::new(on_change);
    let changes = notify.clone();
    let objects = bus.subscribe_to_signal(
        Some(NM),
        None,
        None,
        None,
        None,
        gio::DBusSignalFlags::NONE,
        move |signal| {
            if signal.interface_name == PROPERTIES {
                let source = signal.parameters.child_value(0);
                let source = source.str().unwrap_or_default();
                if source == ACCESS_POINT || source.ends_with(".Statistics") {
                    return;
                }
            }
            // A device's failure reason is only available from this signal.
            if signal.interface_name == DEVICE
                && signal.signal_name == "StateChanged"
                && let Some((120u32, _, reason)) = signal.parameters.get::<(u32, u32, u32)>()
            {
                changes(Some((signal.object_path.to_owned(), reason)));
                return;
            }
            changes(None);
        },
    );
    let owner = bus.subscribe_to_signal(
        Some("org.freedesktop.DBus"),
        Some("org.freedesktop.DBus"),
        Some("NameOwnerChanged"),
        Some("/org/freedesktop/DBus"),
        Some(NM),
        gio::DBusSignalFlags::NONE,
        move |_| notify(None),
    );
    Ok([objects, owner])
}

pub const fn security_key_mgmt(security: Security) -> Option<&'static str> {
    match security {
        Security::Wpa2 | Security::Wpa | Security::Wpa3Transition => Some("wpa-psk"),
        Security::Wpa3 => Some("sae"),
        Security::Owe => Some("owe"),
        Security::Open | Security::Enterprise | Security::Wep => None,
    }
}
