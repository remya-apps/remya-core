//! Converts NetworkManager D-Bus properties and settings into crate types.
use super::*;

pub(super) fn string(props: &Props, key: &str) -> Option<String> {
    props
        .get(key)
        .and_then(|v| v.str())
        .filter(|s| !s.is_empty() && *s != "/")
        .map(str::to_owned)
}

pub(super) fn number<T: gio::glib::variant::FromVariant>(props: &Props, key: &str) -> Option<T> {
    props.get(key).and_then(|v| v.get::<T>())
}

pub(super) fn children(value: &Variant) -> impl Iterator<Item = Variant> + '_ {
    (0..value.n_children()).map(|i| value.child_value(i))
}

pub(super) fn addresses(
    config: Option<&Props>,
    key: &str,
    value_key: &str,
    prefix: bool,
) -> Vec<String> {
    let Some(list) = config.and_then(|c| c.get(key)) else {
        return vec![];
    };
    children(list)
        .filter_map(|item| {
            let item = item.get::<Props>()?;
            let address = string(&item, value_key)?;
            Some(match number::<u32>(&item, "prefix").filter(|_| prefix) {
                Some(length) => format!("{address}/{length}"),
                None => address,
            })
        })
        .collect()
}

pub(super) fn ipv6_dns(config: Option<&Props>) -> Vec<String> {
    let Some(list) = config.and_then(|c| c.get("Nameservers")) else {
        return vec![];
    };
    children(list)
        .filter_map(|item| <[u8; 16]>::try_from(item.get::<Vec<u8>>()?).ok())
        .map(|bytes| std::net::Ipv6Addr::from(bytes).to_string())
        .collect()
}

/// VMware and similar adapters look like Ethernet to NetworkManager; only real
/// hardware has a bus device in sysfs.
pub(super) fn is_physical(props: &Props, interface: &str) -> bool {
    const IS_SOFTWARE: u32 = 4;
    number::<u32>(props, "Capabilities").unwrap_or(0) & IS_SOFTWARE == 0
        && std::path::Path::new("/sys/class/net")
            .join(interface)
            .join("device")
            .exists()
}

pub(super) fn state_name(state: u32) -> &'static str {
    match state {
        10 => "unmanaged",
        20 => "unavailable",
        30 => "disconnected",
        40..=90 => "connecting",
        100 => "connected",
        110 => "disconnecting",
        120 => "failed",
        _ => "unknown",
    }
}

pub(super) fn kind_name(kind: u32) -> &'static str {
    match kind {
        1 => "ethernet",
        2 => "wifi",
        5 => "bluetooth",
        8 => "modem",
        13 => "bridge",
        16 => "tun",
        29 => "wireguard",
        _ => "other",
    }
}

pub(super) fn access_point(props: &Props, active: Option<&str>, path: &str) -> Option<Network> {
    let raw = props.get("Ssid")?.get::<Vec<u8>>()?;
    if raw.is_empty() {
        return None;
    }
    let frequency = number::<u32>(props, "Frequency").unwrap_or(0);
    Some(Network {
        ssid: String::from_utf8_lossy(&raw).into_owned(),
        raw,
        signal: number::<u8>(props, "Strength").unwrap_or(0),
        frequency,
        security: crate::security_of(
            number(props, "Flags").unwrap_or(0),
            number(props, "WpaFlags").unwrap_or(0),
            number(props, "RsnFlags").unwrap_or(0),
        ),
        in_use: active == Some(path),
        known_uuid: None,
    })
}

pub(super) fn strings(props: Option<&Props>, key: &str) -> Vec<String> {
    props
        .and_then(|p| p.get(key))
        .and_then(|v| v.get::<Vec<String>>())
        .unwrap_or_default()
}

pub(super) fn ip_of(settings: &Settings) -> Ip {
    let v4 = settings.get("ipv4");
    let v6 = settings.get("ipv6");
    let mut dns = strings(v4, "dns-data");
    dns.extend(strings(v6, "dns-data"));
    let addresses = v4
        .and_then(|c| c.get("address-data"))
        .map(|list| {
            children(list)
                .filter_map(|item| {
                    let item = item.get::<Props>()?;
                    Some(format!(
                        "{}/{}",
                        string(&item, "address")?,
                        number::<u32>(&item, "prefix")?
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let connection = settings.get("connection");
    Ip {
        ipv4: v4
            .and_then(|c| string(c, "method"))
            .unwrap_or_else(|| "auto".into()),
        addresses,
        gateway: v4.and_then(|c| string(c, "gateway")).unwrap_or_default(),
        auto_dns: !v4
            .and_then(|c| number::<bool>(c, "ignore-auto-dns"))
            .unwrap_or(false),
        dns,
        ipv6: v6
            .and_then(|c| string(c, "method"))
            .unwrap_or_else(|| "auto".into()),
        dns_over_tls: match connection.and_then(|c| number::<i32>(c, "dns-over-tls")) {
            Some(0) => "no",
            Some(1) => "opportunistic",
            Some(2) => "yes",
            _ => "default",
        }
        .into(),
    }
}

pub(super) fn mac_of(section: Option<&Props>) -> String {
    let Some(section) = section else {
        return String::new();
    };
    string(section, "assigned-mac-address")
        .or_else(|| {
            let bytes = section.get("cloned-mac-address")?.get::<Vec<u8>>()?;
            (!bytes.is_empty()).then(|| {
                bytes
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(":")
            })
        })
        .unwrap_or_default()
}

pub(super) fn profile(
    path: &str,
    props: &Props,
    settings: &Settings,
) -> Result<Option<Profile>, String> {
    let incomplete = || format!("Incomplete NetworkManager settings for {path}");
    let connection = settings.get("connection").ok_or_else(incomplete)?;
    let wireless = settings.get(WIFI_SETTING);
    let kind = match string(connection, "type").ok_or_else(incomplete)?.as_str() {
        WIFI_SETTING if wireless.and_then(|w| string(w, "mode")).as_deref() == Some("ap") => {
            "hotspot"
        }
        WIFI_SETTING => "wifi",
        ETHERNET_SETTING => "ethernet",
        "vpn" => "vpn",
        "wireguard" => "wireguard",
        _ => return Ok(None),
    };
    let raw = match wireless {
        Some(w) => w
            .get("ssid")
            .and_then(|v| v.get::<Vec<u8>>())
            .ok_or_else(incomplete)?,
        None if kind == "wifi" => return Err(incomplete()),
        None => vec![],
    };
    let security = settings
        .get(SECURITY_SETTING)
        .and_then(|s| string(s, "key-mgmt"));
    let flags = number::<u32>(props, "Flags").unwrap_or(0);
    let ssid = String::from_utf8_lossy(&raw).into_owned();
    Ok(Some(Profile {
        path: path.to_owned(),
        uuid: string(connection, "uuid").ok_or_else(incomplete)?,
        name: string(connection, "id").ok_or_else(incomplete)?,
        kind: kind.into(),
        interface: string(connection, "interface-name"),
        vpn_type: settings
            .get("vpn")
            .and_then(|v| string(v, "service-type"))
            .map(|s| s.rsplit('.').next().unwrap_or_default().to_owned()),
        hotspot: (kind == "hotspot").then(|| Hotspot {
            ssid: ssid.clone(),
            band: match wireless.and_then(|w| string(w, "band")).as_deref() {
                Some("bg") => "2.4",
                Some("a") => "5",
                _ => "auto",
            }
            .into(),
        }),
        ssid,
        raw,
        security: crate::security_of_profile(security.as_deref()),
        autoconnect: number(connection, "autoconnect").unwrap_or(true),
        metered: match number::<i32>(connection, "metered").unwrap_or(0) {
            1 => "yes",
            2 => "no",
            _ => "automatic",
        }
        .into(),
        priority: number(connection, "autoconnect-priority").unwrap_or(0),
        mac: mac_of(wireless.or_else(|| settings.get(ETHERNET_SETTING))),
        ip: ip_of(settings),
        hidden: wireless.and_then(|w| number(w, "hidden")).unwrap_or(false),
        last_connected: number(connection, "timestamp").unwrap_or(0),
        active: false,
        activating: false,
        // Unsaved and externally generated profiles.
        unsaved: flags & 1 != 0,
        read_only: flags & 8 != 0 || number(connection, "read-only").unwrap_or(false),
    }))
}
