//! Network status, Wi-Fi, Ethernet, VPN, hotspot and saved connections through NetworkManager.
mod actions;
pub mod airplane;
mod manager;
pub mod nm;
pub mod proxy;

use remya_display::atomic_write;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    net::{IpAddr, Ipv4Addr},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub const WIFI_ENABLED: &str = "wifi.enabled";
pub const WIFI_ADAPTER: &str = "wifi.adapter";
pub const WIFI_DISCONNECT: &str = "wifi.disconnect";
pub const WIFI_REFRESH: &str = "wifi.refresh";
pub const WIFI_CONNECT: &str = "wifi.connect";
pub const ADD: &str = "known-networks.add";
pub const AUTOCONNECT: &str = "known-networks.autoconnect";
pub const METERED: &str = "known-networks.metered";
pub const PRIORITY: &str = "known-networks.priority";
pub const MAC: &str = "known-networks.mac";
pub const KNOWN_IP: &str = "known-networks.ip";
pub const KNOWN_DNS: &str = "known-networks.dns";
pub const CHANGE_PASSWORD: &str = "known-networks.change-password";
pub const FORGET: &str = "known-networks.forget";
pub const SIGN_IN: &str = "network-status.sign-in";
pub const CONNECTIVITY_CHECK: &str = "network-status.connectivity-check";
pub const ETHERNET_CONNECT: &str = "ethernet.connect";
pub const ETHERNET_AUTOCONNECT: &str = "ethernet.autoconnect";
pub const ETHERNET_METERED: &str = "ethernet.metered";
pub const ETHERNET_IP: &str = "ethernet.ip";
pub const ETHERNET_DNS: &str = "ethernet.dns";
pub const VPN_CONNECT: &str = "vpn.connect";
pub const VPN_IMPORT: &str = "vpn.import";
pub const VPN_REMOVE: &str = "vpn.remove";
pub const HOTSPOT_ENABLED: &str = "hotspot.enabled";
pub const HOTSPOT_CONFIGURE: &str = "hotspot.configure";

const PERMISSION: &str = "org.freedesktop.NetworkManager.";
const REASON_WAIT: Duration = Duration::from_secs(2);
const MAX_IMPORT_BYTES: u64 = 1 << 20;

pub fn is_network_setting(id: &str) -> bool {
    [
        "wifi.",
        "known-networks.",
        "network-status.",
        "ethernet.",
        "vpn.",
        "hotspot.",
    ]
    .iter()
    .any(|prefix| id.starts_with(prefix))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Security {
    #[default]
    Open,
    Owe,
    Wep,
    Wpa,
    Wpa2,
    Wpa3Transition,
    Wpa3,
    Enterprise,
}

impl Security {
    fn key_mgmt(self) -> Option<&'static str> {
        nm::security_key_mgmt(self)
    }
    fn personal(self) -> bool {
        matches!(
            self,
            Self::Wpa | Self::Wpa2 | Self::Wpa3Transition | Self::Wpa3
        )
    }
    fn creatable(self) -> bool {
        !matches!(self, Self::Enterprise | Self::Wep)
    }
}

/// NM80211ApFlags and NM80211ApSecurityFlags from the access point's beacon.
pub fn security_of(flags: u32, wpa: u32, rsn: u32) -> Security {
    const PSK: u32 = 0x100;
    const EAP: u32 = 0x200;
    const SAE: u32 = 0x400;
    const OWE: u32 = 0x800;
    const OWE_TRANSITION: u32 = 0x1000;
    const SUITE_B: u32 = 0x2000;
    let all = wpa | rsn;
    if all & (EAP | SUITE_B) != 0 {
        Security::Enterprise
    } else if all & SAE != 0 && all & PSK != 0 {
        Security::Wpa3Transition
    } else if all & SAE != 0 {
        Security::Wpa3
    } else if rsn & PSK != 0 {
        Security::Wpa2
    } else if wpa & PSK != 0 {
        Security::Wpa
    } else if all & (OWE | OWE_TRANSITION) != 0 {
        Security::Owe
    } else if flags & 1 != 0 {
        Security::Wep
    } else {
        Security::Open
    }
}

pub fn security_of_profile(key_mgmt: Option<&str>) -> Security {
    match key_mgmt {
        None => Security::Open,
        Some("wpa-psk") => Security::Wpa2,
        Some("sae") => Security::Wpa3,
        Some("owe") => Security::Owe,
        Some("none") => Security::Wep,
        Some(_) => Security::Enterprise,
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Network {
    pub ssid: String,
    #[serde(skip)]
    pub raw: Vec<u8>,
    pub signal: u8,
    pub frequency: u32,
    pub security: Security,
    pub in_use: bool,
    pub known_uuid: Option<String>,
}

/// Addressing and name resolution of one profile, in NetworkManager's terms.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Ip {
    /// `ipv4.method`; Settings writes `auto` or `manual`.
    pub ipv4: String,
    /// `address/prefix`.
    pub addresses: Vec<String>,
    pub gateway: String,
    /// The inverse of `ignore-auto-dns`.
    pub auto_dns: bool,
    /// IPv4 and IPv6 servers, in order.
    pub dns: Vec<String>,
    /// `ipv6.method`; Settings writes `auto` or `disabled`.
    pub ipv6: String,
    /// `default`, `no`, `opportunistic` or `yes`; applies with systemd-resolved.
    pub dns_over_tls: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Hotspot {
    pub ssid: String,
    /// `auto`, `2.4` or `5`.
    pub band: String,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Profile {
    #[serde(skip)]
    pub path: String,
    pub uuid: String,
    pub name: String,
    /// `wifi`, `hotspot`, `ethernet`, `vpn` or `wireguard`.
    pub kind: String,
    pub interface: Option<String>,
    pub vpn_type: Option<String>,
    pub ssid: String,
    #[serde(skip)]
    pub raw: Vec<u8>,
    pub security: Security,
    pub autoconnect: bool,
    pub metered: String,
    pub priority: i32,
    /// `assigned-mac-address`, empty for the NetworkManager default.
    pub mac: String,
    pub ip: Ip,
    pub hotspot: Option<Hotspot>,
    pub hidden: bool,
    pub last_connected: u64,
    pub active: bool,
    pub activating: bool,
    pub read_only: bool,
    #[serde(skip)]
    pub unsaved: bool,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Device {
    #[serde(skip)]
    pub path: String,
    pub interface: String,
    pub kind: String,
    pub state: String,
    pub physical: bool,
    pub hardware_address: Option<String>,
    pub connection: Option<String>,
    pub uuid: Option<String>,
    pub speed_mbps: Option<u32>,
    pub ipv4: Vec<String>,
    pub gateway: Option<String>,
    pub dns: Vec<String>,
    pub ipv6: Vec<String>,
    pub networks: Vec<Network>,
    /// Wi-Fi access point mode.
    pub ap: bool,
    /// Wi-Fi bands: `2.4` and `5`.
    pub bands: Vec<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Active {
    #[serde(skip)]
    pub path: String,
    pub uuid: String,
    pub name: String,
    pub kind: String,
    pub state: u32,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Snapshot {
    pub connectivity: String,
    pub connectivity_check_available: bool,
    pub connectivity_check_enabled: Option<bool>,
    pub check_uri: Option<String>,
    pub wifi_enabled: bool,
    pub wifi_hardware_enabled: bool,
    /// `wpa_supplicant` or `iwd`.
    pub wifi_backend: String,
    /// NetworkManager's DNS plugin, such as `systemd-resolved` or `default`.
    pub dns_mode: String,
    pub primary_uuid: Option<String>,
    pub permissions: BTreeMap<String, String>,
    pub devices: Vec<Device>,
    pub profiles: Vec<Profile>,
    pub active: Vec<Active>,
}

/// Merges access points per network, links saved profiles and fixes display order.
pub fn finish_snapshot(mut snapshot: Snapshot) -> Snapshot {
    for profile in &mut snapshot.profiles {
        let states = snapshot.active.iter().filter(|a| a.uuid == profile.uuid);
        profile.active = states.clone().next().is_some();
        profile.activating = states.into_iter().any(|a| a.state == 1);
    }
    snapshot.profiles.sort_by(|a, b| {
        (b.active, b.last_connected, &a.name).cmp(&(a.active, a.last_connected, &b.name))
    });
    let profiles = snapshot.profiles.clone();
    for device in &mut snapshot.devices {
        device.networks.sort_by_key(|n| (!n.in_use, 255 - n.signal));
        let mut merged: Vec<Network> = vec![];
        for mut network in std::mem::take(&mut device.networks) {
            if merged
                .iter()
                .any(|n| n.raw == network.raw && n.security == network.security)
            {
                continue;
            }
            network.known_uuid = profiles
                .iter()
                .find(|p| p.kind == "wifi" && p.raw == network.raw && !p.unsaved)
                .map(|p| p.uuid.clone());
            merged.push(network);
        }
        device.networks = merged;
    }
    snapshot
        .devices
        .sort_by(|a, b| (!a.physical, &a.interface).cmp(&(!b.physical, &b.interface)));
    snapshot
}

pub struct NewNetwork {
    pub ssid: Vec<u8>,
    pub security: Security,
    pub password: Option<String>,
    pub hidden: bool,
    pub autoconnect: bool,
    /// An access point on this band instead of a client profile.
    pub hotspot_band: Option<String>,
}

impl NewNetwork {
    fn ssid_name(&self) -> String {
        String::from_utf8_lossy(&self.ssid).into_owned()
    }
}

/// The stable preferences of one profile, saved for reconciliation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prefs {
    pub autoconnect: bool,
    pub metered: String,
    pub priority: i32,
    pub mac: String,
    pub ip: Ip,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotspot: Option<Hotspot>,
}

impl From<&Profile> for Prefs {
    fn from(p: &Profile) -> Self {
        Self {
            autoconnect: p.autoconnect,
            metered: p.metered.clone(),
            priority: p.priority,
            mac: p.mac.clone(),
            ip: p.ip.clone(),
            hotspot: p.hotspot.clone(),
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Change {
    Prefs(Box<Prefs>),
    Password(String),
}

pub trait Backend: Send {
    fn read(&self) -> Result<Snapshot, String>;
    fn set_wifi(&self, enabled: bool) -> Result<(), String>;
    fn set_connectivity_check(&self, enabled: bool) -> Result<(), String>;
    fn scan(&self, device: &str) -> Result<(), String>;
    fn disconnect(&self, device: &str) -> Result<(), String>;
    /// `profile` or `device` may be `/` to let NetworkManager choose.
    fn activate(&self, profile: &str, device: &str) -> Result<String, String>;
    fn deactivate(&self, active: &str) -> Result<(), String>;
    /// Applies the profile's saved addressing to the device without reconnecting.
    fn reapply(&self, device: &str) -> Result<(), String>;
    /// Returns the profile and active connection paths.
    fn add_activate(&self, spec: &NewNetwork, device: &str) -> Result<(String, String), String>;
    fn add(&self, spec: &NewNetwork) -> Result<(), String>;
    /// Imports a VPN file of a NetworkManager import type.
    fn import(&self, kind: &str, path: &Path) -> Result<(), String>;
    fn update(&self, profile: &str, change: &Change) -> Result<(), String>;
    fn forget(&self, profile: &str) -> Result<(), String>;
    fn save(&self, profile: &str) -> Result<(), String>;
    fn open(&self, uri: &str) -> Result<(), String>;
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    version: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    connectivity_check: Option<bool>,
    profiles: BTreeMap<String, Prefs>,
}

const CONFIG_VERSION: u8 = 2;

struct Pending {
    active: String,
    profile: String,
    ssid: String,
    uuid: Option<String>,
    new_profile: bool,
    device: String,
    reason: Option<u32>,
    started: Instant,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConnectRequest {
    ssid: Option<String>,
    uuid: Option<String>,
    password: Option<String>,
    hidden_security: Option<Security>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddRequest {
    ssid: String,
    security: Security,
    password: Option<String>,
    #[serde(default)]
    hidden: bool,
    #[serde(default = "enabled")]
    autoconnect: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HotspotRequest {
    ssid: String,
    band: String,
    password: Option<String>,
}

fn enabled() -> bool {
    true
}

fn invalid(message: &str) -> String {
    format!("InvalidArgument:{message}")
}

fn validate_password(security: Security, password: Option<&str>) -> Result<(), String> {
    if !security.personal() {
        return if password.is_some() {
            Err(invalid("This network does not use a password"))
        } else {
            Ok(())
        };
    }
    let password = password.ok_or_else(|| invalid("Enter the network password"))?;
    let hex = password.len() == 64 && password.bytes().all(|b| b.is_ascii_hexdigit());
    if !hex && !(8..=63).contains(&password.len()) {
        return Err(invalid("Use 8 to 63 characters for the password"));
    }
    Ok(())
}

fn validate_ssid(ssid: &str) -> Result<(), String> {
    if ssid.is_empty() || ssid.len() > 32 {
        return Err(invalid("Use 1 to 32 bytes for the network name"));
    }
    Ok(())
}

/// Settings edits automatic and manual IPv4 and automatic or disabled IPv6; other
/// methods set elsewhere may be kept as they are.
fn validate_ip(current: &Ip, ip: &Ip) -> Result<(), String> {
    if !["auto", "manual"].contains(&ip.ipv4.as_str()) && ip.ipv4 != current.ipv4 {
        return Err(invalid("Use automatic or manual IPv4 addressing"));
    }
    for address in &ip.addresses {
        let valid = address.split_once('/').is_some_and(|(addr, prefix)| {
            addr.parse::<Ipv4Addr>().is_ok()
                && prefix.parse::<u8>().is_ok_and(|p| (1..=32).contains(&p))
        });
        if !valid {
            return Err(invalid(
                "Use an IPv4 address with a prefix length from 1 to 32",
            ));
        }
    }
    if ip.ipv4 == "manual" && ip.addresses.is_empty() {
        return Err(invalid("Manual IPv4 needs an address"));
    }
    if !ip.gateway.is_empty() && ip.gateway.parse::<Ipv4Addr>().is_err() {
        return Err(invalid("Use an IPv4 address for the gateway"));
    }
    if ip
        .dns
        .iter()
        .any(|server| server.parse::<IpAddr>().is_err())
    {
        return Err(invalid("Use IPv4 or IPv6 addresses for DNS servers"));
    }
    if !ip.auto_dns && ip.dns.is_empty() {
        return Err(invalid("Manual DNS needs at least one server"));
    }
    if !["auto", "disabled"].contains(&ip.ipv6.as_str()) && ip.ipv6 != current.ipv6 {
        return Err(invalid("Use automatic or disabled IPv6"));
    }
    if !["default", "no", "opportunistic", "yes"].contains(&ip.dns_over_tls.as_str()) {
        return Err(invalid(
            "Use default, no, opportunistic or yes for DNS over TLS",
        ));
    }
    Ok(())
}

pub struct Manager<B> {
    backend: B,
    path: PathBuf,
    writer: fn(&Path, &[u8]) -> Result<(), String>,
    saved: Option<Config>,
    snapshot: Option<Snapshot>,
    read_error: Option<String>,
    config_error: Option<String>,
    failure: Option<Value>,
    pending: Option<Pending>,
    tunnel: Option<Pending>,
    selected: Option<String>,
}

pub type NetworkManager = Manager<nm::RealNm>;

impl NetworkManager {
    pub fn real(path: PathBuf) -> Self {
        Self::new(nm::RealNm, path)
    }
}

#[cfg(test)]
mod tests;
