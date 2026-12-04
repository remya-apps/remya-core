//! Builds NetworkManager settings dictionaries from preferences and new networks.
use super::*;

/// Writes every preference Settings owns, leaving the rest of the profile intact.
pub(super) fn write_prefs(settings: &mut Settings, prefs: &Prefs) {
    let metered: i32 = match prefs.metered.as_str() {
        "yes" => 1,
        "no" => 2,
        _ => 0,
    };
    let tls: i32 = match prefs.ip.dns_over_tls.as_str() {
        "no" => 0,
        "opportunistic" => 1,
        "yes" => 2,
        _ => -1,
    };
    let connection = settings.entry("connection".into()).or_default();
    connection.insert("autoconnect".into(), prefs.autoconnect.to_variant());
    connection.insert("metered".into(), metered.to_variant());
    connection.insert("autoconnect-priority".into(), prefs.priority.to_variant());
    connection.insert("dns-over-tls".into(), tls.to_variant());
    let (v4_dns, v6_dns): (Vec<String>, Vec<String>) =
        prefs.ip.dns.iter().cloned().partition(|s| !s.contains(':'));
    let addresses: Vec<Props> = prefs
        .ip
        .addresses
        .iter()
        .filter_map(|a| a.split_once('/'))
        .map(|(address, prefix)| {
            Props::from([
                ("address".to_owned(), address.to_variant()),
                (
                    "prefix".to_owned(),
                    prefix.parse::<u32>().unwrap_or(24).to_variant(),
                ),
            ])
        })
        .collect();
    let v4 = settings.entry("ipv4".into()).or_default();
    // The legacy forms would contradict the data forms.
    for key in ["addresses", "dns", "gateway"] {
        v4.remove(key);
    }
    v4.insert("method".into(), prefs.ip.ipv4.to_variant());
    v4.insert("address-data".into(), addresses.to_variant());
    if !prefs.ip.gateway.is_empty() {
        v4.insert("gateway".into(), prefs.ip.gateway.to_variant());
    }
    v4.insert("dns-data".into(), v4_dns.to_variant());
    v4.insert("ignore-auto-dns".into(), (!prefs.ip.auto_dns).to_variant());
    let v6 = settings.entry("ipv6".into()).or_default();
    v6.remove("dns");
    v6.insert("method".into(), prefs.ip.ipv6.to_variant());
    v6.insert("dns-data".into(), v6_dns.to_variant());
    v6.insert("ignore-auto-dns".into(), (!prefs.ip.auto_dns).to_variant());
    for section in [WIFI_SETTING, ETHERNET_SETTING] {
        if let Some(target) = settings.get_mut(section) {
            target.remove("cloned-mac-address");
            target.remove("assigned-mac-address");
            if !prefs.mac.is_empty() {
                target.insert("assigned-mac-address".into(), prefs.mac.to_variant());
            }
        }
    }
    if let (Some(hotspot), Some(wireless)) = (&prefs.hotspot, settings.get_mut(WIFI_SETTING)) {
        wireless.insert("ssid".into(), hotspot.ssid.as_bytes().to_variant());
        match hotspot.band.as_str() {
            "2.4" => wireless.insert("band".into(), "bg".to_variant()),
            "5" => wireless.insert("band".into(), "a".to_variant()),
            _ => wireless.remove("band"),
        };
        wireless.remove("channel");
    }
}

pub(super) fn new_settings(spec: &NewNetwork) -> Result<Settings, String> {
    let uuid = std::fs::read_to_string("/proc/sys/kernel/random/uuid")
        .map_err(|e| e.to_string())?
        .trim()
        .to_owned();
    let mut settings = Settings::new();
    settings.insert(
        "connection".into(),
        Props::from([
            (
                "id".to_owned(),
                if spec.hotspot_band.is_some() {
                    "Hotspot".to_owned()
                } else {
                    spec.ssid_name()
                }
                .to_variant(),
            ),
            ("uuid".to_owned(), uuid.to_variant()),
            ("type".to_owned(), WIFI_SETTING.to_variant()),
            ("autoconnect".to_owned(), spec.autoconnect.to_variant()),
        ]),
    );
    let mode = if spec.hotspot_band.is_some() {
        "ap"
    } else {
        "infrastructure"
    };
    let mut wireless = Props::from([
        ("ssid".to_owned(), spec.ssid.to_variant()),
        ("mode".to_owned(), mode.to_variant()),
        ("hidden".to_owned(), spec.hidden.to_variant()),
    ]);
    if let Some(key_mgmt) = spec.security.key_mgmt() {
        let mut security = Props::from([("key-mgmt".to_owned(), key_mgmt.to_variant())]);
        if let Some(password) = &spec.password {
            security.insert("psk".into(), password.to_variant());
        }
        if spec.hotspot_band.is_some() {
            // WPA2-only CCMP, as `nmcli device wifi hotspot` sets up, for wide client support.
            for key in ["proto", "pairwise", "group"] {
                let value = if key == "proto" { "rsn" } else { "ccmp" };
                security.insert(key.into(), vec![value].to_variant());
            }
        }
        settings.insert(SECURITY_SETTING.into(), security);
    }
    if let Some(band) = &spec.hotspot_band {
        match band.as_str() {
            "2.4" => drop(wireless.insert("band".into(), "bg".to_variant())),
            "5" => drop(wireless.insert("band".into(), "a".to_variant())),
            _ => {}
        }
        settings.insert(
            "ipv4".into(),
            Props::from([("method".to_owned(), "shared".to_variant())]),
        );
        settings.insert(
            "ipv6".into(),
            Props::from([("method".to_owned(), "ignore".to_variant())]),
        );
    }
    settings.insert(WIFI_SETTING.into(), wireless);
    Ok(settings)
}
