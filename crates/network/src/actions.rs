//! Setting writes: profile preferences, connections, VPN, hotspot and import.
use super::*;

impl<B: Backend> Manager<B> {
    /// Writes one profile's preferences, verifies readback and saves them.
    fn change_profile(&mut self, uuid: &str, prefs: Prefs) -> Result<Value, String> {
        self.guard_preferences()?;
        self.allowed("settings.modify.system", "change saved connections")?;
        let profile = self.profile(uuid)?;
        if profile.read_only {
            return Err("Unavailable:This saved connection is read-only".into());
        }
        let ip_changed = prefs.ip != profile.ip;
        self.backend
            .update(&profile.path, &Change::Prefs(Box::new(prefs.clone())))?;
        self.refresh()?;
        let after = self.profile(uuid)?;
        if Prefs::from(&after) != prefs {
            return Err("NetworkManager readback does not match the requested value".into());
        }
        let saved = self.saved.as_mut().ok_or("Network configuration missing")?;
        saved.profiles.insert(uuid.to_owned(), prefs);
        let copy = saved.clone();
        self.persist(&copy)?;
        if ip_changed {
            self.reapply(uuid)?;
        }
        Ok(self.state())
    }

    /// Applies new addressing to a connected device; the profile is already saved.
    pub(crate) fn reapply(&mut self, uuid: &str) -> Result<(), String> {
        let device = self
            .snapshot()?
            .devices
            .iter()
            .find(|d| d.uuid.as_deref() == Some(uuid))
            .map(|d| d.path.clone());
        if let Some(device) = device {
            self.backend
                .reapply(&device)
                .map_err(|e| format!("Saved; reconnect to apply it: {e}"))?;
            self.refresh()?;
        }
        Ok(())
    }

    fn begin_connect(&mut self, request: ConnectRequest) -> Result<(), String> {
        self.refresh()?;
        let adapter = self.require_adapter()?;
        if !self.snapshot()?.wifi_enabled {
            return Err("Unavailable:Wi-Fi is turned off".into());
        }
        self.allowed("network-control", "change network connections")?;
        let network = request
            .ssid
            .as_ref()
            .and_then(|ssid| adapter.networks.iter().find(|n| &n.ssid == ssid));
        let hidden = request.hidden_security.is_some();
        let uuid = request.uuid.or_else(|| {
            if hidden {
                let ssid = request.ssid.as_deref()?.as_bytes();
                self.snapshot()
                    .ok()?
                    .profiles
                    .iter()
                    .find(|profile| profile.kind == "wifi" && profile.raw == ssid)
                    .map(|profile| profile.uuid.clone())
            } else {
                network.and_then(|network| network.known_uuid.clone())
            }
        });
        if let Some(uuid) = uuid {
            let profile = self.profile(&uuid)?;
            if profile.kind != "wifi" {
                return Err(invalid("This connection is not a Wi-Fi network"));
            }
            if request
                .hidden_security
                .is_some_and(|security| security != profile.security)
            {
                return Err(invalid("The saved network uses a different security type"));
            }
            if let Some(password) = &request.password {
                if !profile.security.personal() {
                    return Err(invalid("This network cannot use a password here"));
                }
                validate_password(profile.security, Some(password))?;
                self.backend
                    .update(&profile.path, &Change::Password(password.clone()))?;
            }
            let active = self.backend.activate(&profile.path, &adapter.path)?;
            self.drop_trial();
            self.pending = Some(Pending {
                active,
                profile: profile.path,
                ssid: profile.ssid,
                uuid: Some(uuid),
                new_profile: false,
                device: adapter.path,
                reason: None,
                started: Instant::now(),
            });
            return Ok(());
        }
        let (ssid, raw, security) = if let Some(security) = request.hidden_security {
            let ssid = request
                .ssid
                .as_deref()
                .ok_or_else(|| invalid("Hidden networks require an SSID"))?;
            validate_ssid(ssid)?;
            (ssid, ssid.as_bytes(), security)
        } else {
            let network = network.ok_or_else(|| invalid("Network not found; refresh the list"))?;
            (
                network.ssid.as_str(),
                network.raw.as_slice(),
                network.security,
            )
        };
        if !security.creatable() {
            return Err("Unavailable:Settings cannot create this type of network".into());
        }
        validate_password(security, request.password.as_deref())?;
        let ssid = ssid.to_owned();
        let spec = NewNetwork {
            ssid: raw.to_owned(),
            security,
            password: request.password,
            hidden,
            autoconnect: true,
            hotspot_band: None,
        };
        let (profile, active) = self.backend.add_activate(&spec, &adapter.path)?;
        self.drop_trial();
        self.pending = Some(Pending {
            active,
            profile,
            ssid,
            uuid: None,
            new_profile: true,
            device: adapter.path,
            reason: None,
            started: Instant::now(),
        });
        Ok(())
    }

    /// A newer attempt replaces an unconfirmed profile.
    fn drop_trial(&mut self) {
        if let Some(previous) = self.pending.take()
            && previous.new_profile
        {
            let _ = self.backend.forget(&previous.profile);
        }
    }

    fn profile_request<T: serde::de::DeserializeOwned>(
        value: &str,
        message: &str,
    ) -> Result<(String, T), String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Request<T> {
            uuid: String,
            value: T,
        }
        // Messages from the parser could quote a password.
        let request: Request<T> = serde_json::from_str(value).map_err(|_| invalid(message))?;
        Ok((request.uuid, request.value))
    }

    /// Changes one preference of a saved connection of one of `kinds`.
    fn edit(
        &mut self,
        value: &str,
        kinds: &[&str],
        apply: impl FnOnce(&Profile, &Snapshot, &mut Prefs, Value) -> Result<(), String>,
    ) -> Result<Value, String> {
        let (uuid, requested): (String, Value) =
            Self::profile_request(value, "Expected uuid and value")?;
        self.refresh()?;
        let profile = self.profile(&uuid)?;
        if !kinds.contains(&profile.kind.as_str()) {
            return Err(invalid("This setting does not apply to this connection"));
        }
        let mut prefs = Prefs::from(&profile);
        apply(&profile, self.snapshot()?, &mut prefs, requested)?;
        self.change_profile(&uuid, prefs)
    }

    fn set_tunnel(&mut self, value: &str) -> Result<(), String> {
        let (uuid, connect): (String, bool) =
            Self::profile_request(value, "Expected uuid and true or false")?;
        self.refresh()?;
        let profile = self.profile(&uuid)?;
        if !["vpn", "wireguard"].contains(&profile.kind.as_str()) {
            return Err(invalid("This connection is not a VPN"));
        }
        self.allowed("network-control", "change network connections")?;
        if connect {
            let active = self.backend.activate(&profile.path, "/")?;
            self.tunnel = Some(Pending {
                active,
                profile: profile.path,
                ssid: profile.name,
                uuid: Some(uuid),
                new_profile: false,
                device: "/".into(),
                reason: None,
                started: Instant::now(),
            });
        } else if let Some(active) = self.active_of(&uuid) {
            self.tunnel = None;
            self.backend.deactivate(&active.path)?;
        }
        Ok(())
    }

    /// Imports through `nmcli`; the new VPN stays disconnected until it is chosen.
    fn import(&mut self, value: &str) -> Result<(), String> {
        let path = Path::new(value);
        let kind = match path.extension().and_then(|e| e.to_str()) {
            Some("conf") => "wireguard",
            Some("ovpn") => "openvpn",
            _ => return Err(invalid("Choose a WireGuard .conf or OpenVPN .ovpn file")),
        };
        let metadata = fs::metadata(path).map_err(|_| invalid("Choose an existing file"))?;
        if !path.is_absolute() || !metadata.is_file() || metadata.len() > MAX_IMPORT_BYTES {
            return Err(invalid(
                "Choose a VPN file of at most 1 MiB by its full path",
            ));
        }
        self.refresh()?;
        self.allowed("settings.modify.system", "add VPN connections")?;
        let before: Vec<String> = self
            .snapshot()?
            .profiles
            .iter()
            .map(|p| p.uuid.clone())
            .collect();
        self.backend.import(kind, path)?;
        self.refresh()?;
        let added: Vec<Profile> = self
            .snapshot()?
            .profiles
            .iter()
            .filter(|p| {
                !before.contains(&p.uuid) && ["vpn", "wireguard"].contains(&p.kind.as_str())
            })
            .cloned()
            .collect();
        if added.is_empty() {
            return Err("NetworkManager did not add the VPN".into());
        }
        for profile in added {
            if let Some(active) = self.active_of(&profile.uuid) {
                self.backend.deactivate(&active.path)?;
            }
            if profile.autoconnect {
                let mut prefs = Prefs::from(&profile);
                prefs.autoconnect = false;
                self.backend
                    .update(&profile.path, &Change::Prefs(Box::new(prefs)))?;
            }
        }
        // Inventory adoption records the new profiles as they now are.
        if let Some(saved) = &mut self.saved {
            saved.profiles.retain(|uuid, _| before.contains(uuid));
        }
        self.refresh()
    }

    fn set_hotspot(&mut self, enabled: bool) -> Result<(), String> {
        self.refresh()?;
        let adapter = self.require_adapter()?;
        let profile = self
            .hotspot_profile()
            .ok_or("Unavailable:Set up the hotspot name and password first")?;
        self.allowed("network-control", "change network connections")?;
        if !enabled {
            if let Some(active) = self.active_of(&profile.uuid) {
                self.backend.deactivate(&active.path)?;
            }
            return Ok(());
        }
        if !adapter.ap {
            return Err("Unavailable:This Wi-Fi adapter cannot share a hotspot".into());
        }
        if !self.snapshot()?.wifi_enabled {
            return Err("Unavailable:Wi-Fi is turned off".into());
        }
        let active = self.backend.activate(&profile.path, &adapter.path)?;
        self.tunnel = Some(Pending {
            active,
            profile: profile.path,
            ssid: profile.name,
            uuid: Some(profile.uuid),
            new_profile: false,
            device: adapter.path,
            reason: None,
            started: Instant::now(),
        });
        Ok(())
    }

    fn configure_hotspot(&mut self, value: &str) -> Result<Value, String> {
        // Messages from the parser could quote the password.
        let request: HotspotRequest = serde_json::from_str(value)
            .map_err(|_| invalid("Expected ssid, band and an optional password"))?;
        validate_ssid(&request.ssid)?;
        if !["auto", "2.4", "5"].contains(&request.band.as_str()) {
            return Err(invalid("Use auto, 2.4 or 5 for the band"));
        }
        if let Some(password) = &request.password {
            validate_password(Security::Wpa2, Some(password))?;
        }
        self.guard_preferences()?;
        let adapter = self.require_adapter()?;
        if !adapter.ap {
            return Err("Unavailable:This Wi-Fi adapter cannot share a hotspot".into());
        }
        if request.band != "auto" && !adapter.bands.contains(&request.band) {
            return Err(invalid("This Wi-Fi adapter does not support that band"));
        }
        self.allowed("settings.modify.system", "change saved connections")?;
        let hotspot = Hotspot {
            ssid: request.ssid.clone(),
            band: request.band,
        };
        let Some(profile) = self.hotspot_profile() else {
            if request.password.is_none() {
                return Err(invalid("Enter a hotspot password"));
            }
            self.backend.add(&NewNetwork {
                ssid: request.ssid.into_bytes(),
                security: Security::Wpa2,
                password: request.password,
                hidden: false,
                autoconnect: false,
                hotspot_band: Some(hotspot.band),
            })?;
            self.refresh()?;
            if self.hotspot_profile().is_none() {
                return Err("NetworkManager did not save the hotspot".into());
            }
            return Ok(self.state());
        };
        if let Some(password) = request.password {
            self.backend
                .update(&profile.path, &Change::Password(password))?;
        }
        let mut prefs = Prefs::from(&profile);
        prefs.hotspot = Some(hotspot);
        let state = self.change_profile(&profile.uuid, prefs)?;
        // A running access point picks up its new name, band or password on restart.
        if profile.active {
            self.backend.activate(&profile.path, &adapter.path)?;
            self.refresh()?;
            return Ok(self.state());
        }
        Ok(state)
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<Value, String> {
        let result = self.set_inner(key, value)?;
        self.manage()?;
        Ok(result)
    }

    fn set_inner(&mut self, key: &str, value: &str) -> Result<Value, String> {
        self.failure = None;
        let flag = || match value {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(invalid("Expected true or false")),
        };
        match key {
            WIFI_ENABLED => {
                let enabled = flag()?;
                self.refresh()?;
                if !self.snapshot()?.wifi_hardware_enabled {
                    return Err("Unavailable:Wi-Fi is blocked by a hardware switch".into());
                }
                self.allowed("enable-disable-wifi", "turn Wi-Fi on or off")?;
                self.backend.set_wifi(enabled)?;
                self.refresh()?;
                if self.snapshot()?.wifi_enabled != enabled {
                    return Err("NetworkManager readback does not match the requested value".into());
                }
            }
            CONNECTIVITY_CHECK => {
                let enabled = flag()?;
                self.guard_preferences()?;
                if !self.snapshot()?.connectivity_check_available {
                    return Err(
                        "Unavailable:NetworkManager has no connectivity check address".into(),
                    );
                }
                self.allowed(
                    "enable-disable-connectivity-check",
                    "change connectivity checking",
                )?;
                self.backend.set_connectivity_check(enabled)?;
                self.refresh()?;
                if self.snapshot()?.connectivity_check_enabled != enabled {
                    return Err("NetworkManager readback does not match the requested value".into());
                }
                let saved = self.saved.as_mut().ok_or("Network configuration missing")?;
                saved.connectivity_check = enabled;
                let copy = saved.clone();
                self.persist(&copy)?;
            }
            WIFI_ADAPTER => {
                self.refresh()?;
                let known = self
                    .snapshot()?
                    .devices
                    .iter()
                    .any(|d| d.kind == "wifi" && d.interface == value);
                if !known {
                    return Err(invalid("Choose a detected Wi-Fi adapter"));
                }
                self.selected = Some(value.to_owned());
            }
            WIFI_DISCONNECT => {
                self.refresh()?;
                let adapter = self.require_adapter()?;
                self.allowed("network-control", "change network connections")?;
                self.backend.disconnect(&adapter.path)?;
                self.refresh()?;
            }
            WIFI_REFRESH => {
                self.refresh()?;
                let adapter = self.require_adapter()?;
                if !self.snapshot()?.wifi_enabled {
                    return Err("Unavailable:Wi-Fi is turned off".into());
                }
                self.allowed("wifi.scan", "scan for networks")?;
                self.backend.scan(&adapter.path)?;
            }
            WIFI_CONNECT => {
                // Messages from the parser could quote the password.
                let request: ConnectRequest = serde_json::from_str(value)
                    .map_err(|_| invalid("Expected ssid or uuid, and an optional password"))?;
                if request.ssid.is_some() == request.uuid.is_some()
                    || (request.hidden_security.is_some() && request.ssid.is_none())
                {
                    return Err(invalid("Provide either ssid or uuid"));
                }
                self.begin_connect(request)?;
                self.refresh()?;
            }
            ADD => {
                let request: AddRequest = serde_json::from_str(value)
                    .map_err(|_| invalid("Expected ssid, security, and an optional password"))?;
                validate_ssid(&request.ssid)?;
                if !request.security.creatable() {
                    return Err("Unavailable:Settings cannot create this type of network".into());
                }
                validate_password(request.security, request.password.as_deref())?;
                self.refresh()?;
                self.allowed("settings.modify.system", "change saved networks")?;
                let ssid = request.ssid.into_bytes();
                let saved =
                    |s: &Snapshot| s.profiles.iter().any(|p| p.kind == "wifi" && p.raw == ssid);
                if saved(self.snapshot()?) {
                    return Err(invalid("This network is already saved"));
                }
                self.backend.add(&NewNetwork {
                    ssid: ssid.clone(),
                    security: request.security,
                    password: request.password,
                    hidden: request.hidden,
                    autoconnect: request.autoconnect,
                    hotspot_band: None,
                })?;
                self.refresh()?;
                if !saved(self.snapshot()?) {
                    return Err("NetworkManager did not save the network".into());
                }
            }
            AUTOCONNECT | ETHERNET_AUTOCONNECT => {
                let kinds: &[&str] = if key == AUTOCONNECT {
                    &["wifi"]
                } else {
                    &["ethernet"]
                };
                return self.edit(value, kinds, |_, _, prefs, v| {
                    prefs.autoconnect = v
                        .as_bool()
                        .ok_or_else(|| invalid("Expected true or false"))?;
                    Ok(())
                });
            }
            METERED | ETHERNET_METERED => {
                let kinds: &[&str] = if key == METERED {
                    &["wifi"]
                } else {
                    &["ethernet"]
                };
                return self.edit(value, kinds, |_, _, prefs, v| {
                    let v = v.as_str().unwrap_or_default();
                    if !["automatic", "yes", "no"].contains(&v) {
                        return Err(invalid("Use automatic, yes or no"));
                    }
                    prefs.metered = v.to_owned();
                    Ok(())
                });
            }
            PRIORITY => {
                return self.edit(value, &["wifi"], |_, snapshot, prefs, v| {
                    if snapshot.wifi_backend == "iwd" {
                        return Err("Unavailable:iwd chooses networks itself".into());
                    }
                    prefs.priority = v
                        .as_i64()
                        .filter(|p| (-999..=999).contains(p))
                        .ok_or_else(|| invalid("Use a priority from -999 to 999"))?
                        as i32;
                    Ok(())
                });
            }
            MAC => {
                return self.edit(value, &["wifi"], |profile, snapshot, prefs, v| {
                    if snapshot.wifi_backend == "iwd" {
                        return Err("Unavailable:iwd randomizes addresses itself".into());
                    }
                    let v = v.as_str().unwrap_or("-");
                    if !["", "permanent", "stable", "random"].contains(&v) && v != profile.mac {
                        return Err(invalid("Use default, permanent, stable or random"));
                    }
                    prefs.mac = v.to_owned();
                    Ok(())
                });
            }
            KNOWN_IP | KNOWN_DNS | ETHERNET_IP | ETHERNET_DNS => {
                let kinds: &[&str] = if key.starts_with("known-") {
                    &["wifi"]
                } else {
                    &["ethernet"]
                };
                return self.edit(value, kinds, |profile, _, prefs, v| {
                    let ip: Ip = serde_json::from_value(v)
                        .map_err(|_| invalid("Expected ipv4, addresses, gateway, auto_dns, dns, ipv6 and dns_over_tls"))?;
                    validate_ip(&profile.ip, &ip)?;
                    prefs.ip = ip;
                    Ok(())
                });
            }
            CHANGE_PASSWORD => {
                let (uuid, password): (String, String) =
                    Self::profile_request(value, "Expected uuid and value")?;
                self.guard_preferences()?;
                self.allowed("settings.modify.system", "change saved networks")?;
                let profile = self.profile(&uuid)?;
                if !profile.security.personal() || profile.kind != "wifi" {
                    return Err(
                        "Unavailable:Settings changes personal network passwords only".into(),
                    );
                }
                if profile.read_only {
                    return Err("Unavailable:This saved connection is read-only".into());
                }
                validate_password(profile.security, Some(&password))?;
                self.backend
                    .update(&profile.path, &Change::Password(password))?;
                self.refresh()?;
            }
            FORGET | VPN_REMOVE => {
                self.refresh()?;
                self.allowed("settings.modify.system", "change saved connections")?;
                let profile = self.profile(value)?;
                let tunnel = ["vpn", "wireguard"].contains(&profile.kind.as_str());
                if (key == VPN_REMOVE) != tunnel {
                    return Err(invalid("Use the matching page to remove this connection"));
                }
                if profile.read_only {
                    return Err("Unavailable:This saved connection is read-only".into());
                }
                self.backend.forget(&profile.path)?;
                self.refresh()?;
                if self.snapshot()?.profiles.iter().any(|p| p.uuid == value) {
                    return Err("NetworkManager did not remove the connection".into());
                }
            }
            ETHERNET_CONNECT => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Request {
                    interface: String,
                    value: bool,
                }
                let request: Request = serde_json::from_str(value)
                    .map_err(|_| invalid("Expected interface and true or false"))?;
                self.refresh()?;
                let device = self
                    .snapshot()?
                    .devices
                    .iter()
                    .find(|d| {
                        d.kind == "ethernet" && d.physical && d.interface == request.interface
                    })
                    .cloned()
                    .ok_or_else(|| invalid("Choose a detected Ethernet adapter"))?;
                self.allowed("network-control", "change network connections")?;
                if request.value {
                    if device.state == "unavailable" {
                        return Err("Unavailable:Plug in a network cable first".into());
                    }
                    self.backend.activate("/", &device.path)?;
                } else {
                    self.backend.disconnect(&device.path)?;
                }
                self.refresh()?;
            }
            VPN_CONNECT => {
                self.set_tunnel(value)?;
                self.refresh()?;
            }
            VPN_IMPORT => self.import(value)?,
            HOTSPOT_ENABLED => {
                self.set_hotspot(flag()?)?;
                self.refresh()?;
            }
            HOTSPOT_CONFIGURE => return self.configure_hotspot(value),
            SIGN_IN => {
                self.refresh()?;
                let snapshot = self.snapshot()?;
                if snapshot.connectivity != "portal" {
                    return Err("Unavailable:This network does not need a sign-in".into());
                }
                let uri = snapshot
                    .check_uri
                    .clone()
                    .filter(|uri| uri.starts_with("http://") || uri.starts_with("https://"))
                    .ok_or("Unavailable:NetworkManager has no sign-in address")?;
                self.backend.open(&uri)?;
            }
            _ => return Err("ReadOnly:This network setting cannot be changed".into()),
        }
        Ok(self.state())
    }
}
