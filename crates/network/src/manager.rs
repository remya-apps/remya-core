//! Manager lifecycle: configuration reconciliation, snapshots and state reads.
use super::*;

impl<B: Backend> Manager<B> {
    pub fn new(backend: B, path: PathBuf) -> Self {
        Self {
            backend,
            path,
            writer: atomic_write,
            saved: None,
            snapshot: None,
            read_error: None,
            config_error: None,
            failure: None,
            pending: None,
            tunnel: None,
            selected: None,
        }
    }

    fn persist(&self, config: &Config) -> Result<(), String> {
        let bytes = toml::to_string(config).map_err(|e| e.to_string())?;
        (self.writer)(&self.path, bytes.as_bytes())
    }

    fn observed(&self) -> Result<Config, String> {
        let snapshot = self.snapshot()?;
        Ok(Config {
            version: CONFIG_VERSION,
            connectivity_check: snapshot
                .connectivity_check_enabled
                .or_else(|| self.saved.as_ref()?.connectivity_check),
            profiles: snapshot
                .profiles
                .iter()
                .filter(|p| !p.unsaved)
                .map(|p| (p.uuid.clone(), p.into()))
                .collect(),
        })
    }

    fn load_saved(&self) -> Result<Option<Config>, String> {
        match fs::read_to_string(&self.path) {
            Ok(text) => {
                let invalid = |e: toml::de::Error| format!("Invalid network configuration: {e}");
                let raw: toml::Table = toml::from_str(&text).map_err(invalid)?;
                if raw.get("version").and_then(toml::Value::as_integer)
                    != Some(CONFIG_VERSION.into())
                {
                    return Err(
                        "The saved network configuration is from another Settings version".into(),
                    );
                }
                Ok(Some(toml::from_str(&text).map_err(invalid)?))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    pub(crate) fn save_system(&mut self) -> Result<(), String> {
        let observed = self.observed()?;
        let result = self.persist(&observed);
        self.config_error = result.as_ref().err().cloned();
        result?;
        self.saved = Some(observed);
        Ok(())
    }

    fn settle(&mut self, tunnel: bool) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        let slot = if tunnel { &self.tunnel } else { &self.pending };
        let Some(pending) = slot else {
            return;
        };
        let state = snapshot
            .active
            .iter()
            .find(|a| a.path == pending.active)
            .map(|a| a.state);
        // Still activating, or ended with its failure reason still on the way: a
        // reader's refresh can overtake the debounced device signal.
        if state == Some(1)
            || (state != Some(2)
                && pending.reason.is_none()
                && pending.started.elapsed() < REASON_WAIT)
        {
            return;
        }
        let pending = if tunnel {
            self.tunnel.take()
        } else {
            self.pending.take()
        }
        .unwrap();
        if state == Some(2) {
            if pending.new_profile
                && let Err(error) = self.backend.save(&pending.profile)
            {
                self.failure = Some(
                    json!({"message":error,"ssid":pending.ssid,"uuid":null,"needs_password":false}),
                );
            }
            return;
        }
        if pending.new_profile {
            let _ = self.backend.forget(&pending.profile);
        }
        // NM_DEVICE_STATE_REASON no-secrets and supplicant-disconnect.
        let needs_password = !tunnel && matches!(pending.reason, Some(7 | 8));
        let message = match pending.reason {
            Some(7 | 8) if !tunnel => {
                format!("Could not connect to {}: check the password", pending.ssid)
            }
            Some(11) => format!("Connecting to {} timed out", pending.ssid),
            _ => format!("Could not connect to {}", pending.ssid),
        };
        self.failure = Some(
            json!({"message":message,"ssid":pending.ssid,"uuid":pending.uuid,"needs_password":needs_password}),
        );
    }

    /// The failure reason of a device, reported by its state signal.
    pub fn device_failed(&mut self, device: &str, reason: u32) {
        if let Some(pending) = &mut self.pending
            && pending.device == device
        {
            pending.reason = Some(reason);
        }
    }

    pub(crate) fn read_snapshot(&mut self) -> Result<(), String> {
        match self.backend.read() {
            Ok(snapshot) => {
                self.snapshot = Some(snapshot);
                self.read_error = None;
                Ok(())
            }
            Err(error) => {
                self.snapshot = None;
                self.read_error = Some(error.clone());
                Err(error)
            }
        }
    }

    pub fn refresh(&mut self) -> Result<(), String> {
        self.read_snapshot()?;
        let result = (|| {
            self.saved = self.load_saved()?;
            let observed = self.observed()?;
            if self.saved.is_some() && self.saved.as_ref() != Some(&observed) {
                self.persist(&observed)?;
            }
            self.saved = Some(observed);
            Ok(())
        })();
        self.config_error = result.err();
        self.settle(false);
        self.settle(true);
        Ok(())
    }

    /// Start managing only after a successful live read.
    pub fn manage(&mut self) -> Result<(), String> {
        self.refresh()?;
        if let Some(error) = &self.config_error {
            return Err(error.clone());
        }
        if !self.path.try_exists().map_err(|e| e.to_string())? {
            self.save_system()?;
        }
        Ok(())
    }

    pub(crate) fn snapshot(&self) -> Result<&Snapshot, String> {
        self.snapshot.as_ref().ok_or_else(|| {
            self.read_error
                .clone()
                .unwrap_or_else(|| "NetworkManager is unavailable".into())
        })
    }

    fn adapter(&self) -> Option<&Device> {
        let wifi = || {
            self.snapshot
                .iter()
                .flat_map(|s| &s.devices)
                .filter(|d| d.kind == "wifi")
        };
        wifi()
            .find(|d| Some(&d.interface) == self.selected.as_ref())
            .or_else(|| wifi().find(|d| d.state == "connected"))
            .or_else(|| wifi().next())
    }

    pub(crate) fn require_adapter(&self) -> Result<Device, String> {
        self.snapshot()?;
        self.adapter()
            .cloned()
            .ok_or_else(|| "Unavailable:No Wi-Fi adapter was detected".to_owned())
    }

    pub(crate) fn allowed(&self, permission: &str, action: &str) -> Result<(), String> {
        let key = format!("{PERMISSION}{permission}");
        if self.snapshot()?.permissions.get(&key).map(String::as_str) == Some("no") {
            return Err(format!(
                "Unavailable:You are not allowed to {action} on this system"
            ));
        }
        Ok(())
    }

    fn conflicts(&self) -> Vec<Value> {
        let (Some(saved), Some(snapshot)) = (&self.saved, &self.snapshot) else {
            return vec![];
        };
        let mut conflicts = vec![];
        if let Some((expected, actual)) = saved
            .connectivity_check
            .zip(snapshot.connectivity_check_enabled)
            && expected != actual
        {
            conflicts.push(json!({"uuid":null,"name":"Internet connectivity check",
                "saved":expected,"system":actual}));
        }
        for profile in snapshot.profiles.iter().filter(|p| !p.unsaved) {
            let Some(prefs) = saved.profiles.get(&profile.uuid) else {
                continue;
            };
            let actual = Prefs::from(profile);
            if *prefs != actual {
                conflicts.push(
                    json!({"uuid":profile.uuid,"name":profile.name,"saved":prefs,"system":actual}),
                );
            }
        }
        conflicts
    }

    fn writable(&self) -> bool {
        self.saved.is_some() && self.read_error.is_none() && self.config_error.is_none()
    }

    /// Preference writes need a valid saved configuration.
    pub(crate) fn guard_preferences(&mut self) -> Result<(), String> {
        self.refresh()?;
        if !self.writable() {
            return Err(self
                .config_error
                .clone()
                .unwrap_or_else(|| "Network configuration is not writable".into()));
        }
        Ok(())
    }

    pub(crate) fn profile(&self, uuid: &str) -> Result<Profile, String> {
        self.snapshot()?
            .profiles
            .iter()
            .find(|p| p.uuid == uuid)
            .cloned()
            .ok_or_else(|| invalid("Unknown connection"))
    }

    pub(crate) fn hotspot_profile(&self) -> Option<Profile> {
        self.snapshot()
            .ok()?
            .profiles
            .iter()
            .find(|p| p.kind == "hotspot")
            .cloned()
    }

    pub(crate) fn active_of(&self, uuid: &str) -> Option<Active> {
        self.snapshot()
            .ok()?
            .active
            .iter()
            .find(|a| a.uuid == uuid)
            .cloned()
    }

    pub fn state(&self) -> Value {
        let mut value = self
            .snapshot
            .as_ref()
            .map_or_else(|| json!({}), |s| serde_json::to_value(s).unwrap());
        if let (Some(pending), Some(list)) = (
            &self.pending,
            value.get_mut("profiles").and_then(Value::as_array_mut),
        ) {
            // A profile on trial appears only once it has connected.
            if pending.new_profile {
                let path_uuid = self.snapshot.as_ref().and_then(|s| {
                    s.profiles
                        .iter()
                        .find(|p| p.path == pending.profile)
                        .map(|p| p.uuid.clone())
                });
                list.retain(|p| p["uuid"].as_str() != path_uuid.as_deref());
            }
        }
        value["api_version"] = json!(1);
        value["available"] = json!(self.snapshot.is_some());
        value["initialized"] = json!(self.saved.is_some());
        value["writable"] = json!(self.writable());
        let conflicts = self.conflicts();
        value["conflict"] = json!(!conflicts.is_empty());
        value["conflicts"] = json!(conflicts);
        value["config_invalid"] = json!(self.read_error.is_none() && self.config_error.is_some());
        value["error"] = json!(self.read_error.as_ref().or(self.config_error.as_ref()));
        value["failure"] = json!(self.failure);
        value["connecting"] = json!(self.pending.as_ref().map(|p| &p.ssid));
        value["adapter"] = json!(self.adapter().map(|d| &d.interface));
        value
    }

    /// Byte counters of the active adapter since it came up; clients derive speeds.
    pub fn traffic(&self) -> Value {
        let interface = self.snapshot.as_ref().and_then(|s| {
            s.devices
                .iter()
                .find(|d| d.uuid.is_some() && d.uuid == s.primary_uuid)
                .map(|d| d.interface.clone())
        });
        let counter = |name: &str| {
            let path = format!("/sys/class/net/{}/statistics/{name}", interface.as_deref()?);
            fs::read_to_string(path).ok()?.trim().parse::<u64>().ok()
        };
        json!({"interface":interface,"rx_bytes":counter("rx_bytes"),"tx_bytes":counter("tx_bytes")})
    }

    /// `Get(<control-id>)` value for a readable control.
    pub fn read_value(&self, id: &str) -> Value {
        let state = self.state();
        let primary = self.snapshot.as_ref().and_then(|s| {
            s.devices
                .iter()
                .find(|d| d.uuid.is_some() && d.uuid == s.primary_uuid)
        });
        let primary_field = |field: fn(&Device) -> Value| primary.map_or(Value::Null, field);
        let filter = |key: &str, keep: &dyn Fn(&Value) -> bool| {
            json!(
                state[key]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|v| keep(v))
                    .collect::<Vec<_>>()
            )
        };
        match id {
            "network-status.connection" => state["connectivity"].clone(),
            "network-status.traffic" | "network-status.usage" => self.traffic(),
            "network-status.name" => primary_field(|d| json!(d.connection)),
            "network-status.type" => primary_field(|d| json!(d.kind)),
            "network-status.ipv4" => primary_field(|d| json!(d.ipv4)),
            "network-status.gateway" => primary_field(|d| json!(d.gateway)),
            "network-status.dns" => primary_field(|d| json!(d.dns)),
            "network-status.ipv6" => primary_field(|d| json!(d.ipv6)),
            "network-status.link-speed" => primary_field(|d| json!(d.speed_mbps)),
            "network-status.hardware-address" => primary_field(|d| json!(d.hardware_address)),
            "network-status.adapters" | "network-status.virtual-adapters" => {
                let physical = id == "network-status.adapters";
                filter("devices", &|d| d["physical"] == physical)
            }
            CONNECTIVITY_CHECK => state["connectivity_check_enabled"].clone(),
            WIFI_ENABLED => state["wifi_enabled"].clone(),
            WIFI_ADAPTER => state["adapter"].clone(),
            "wifi.current" => json!(
                self.adapter()
                    .and_then(|d| d.networks.iter().find(|n| n.in_use))
            ),
            "wifi.networks" => json!(self.adapter().map(|d| &d.networks)),
            "ethernet.status" | "ethernet.details" => filter("devices", &|d| {
                d["kind"] == "ethernet" && d["physical"] == true
            }),
            "vpn.connections" => filter("profiles", &|p| {
                p["kind"] == "vpn" || p["kind"] == "wireguard"
            }),
            "vpn.external" => filter("devices", &|d| {
                ["tun", "wireguard"].contains(&d["kind"].as_str().unwrap_or_default())
                    && d["state"] == "unmanaged"
            }),
            HOTSPOT_ENABLED => json!(self.hotspot_profile().is_some_and(|p| p.active)),
            "hotspot.name" | "hotspot.band" => {
                json!(self.hotspot_profile().and_then(|p| p.hotspot))
            }
            "hotspot.source" => primary_field(|d| json!(d.connection)),
            _ => Value::Null,
        }
    }

    pub fn resolve(&mut self, source: &str) -> Result<Value, String> {
        self.read_snapshot()?;
        match source {
            // Also replaces an unreadable file, by the user's explicit choice.
            "system" => {
                self.saved = self.load_saved().unwrap_or_else(|_| self.saved.clone());
            }
            "settings" => {
                let loaded = self.load_saved();
                self.config_error = loaded.as_ref().err().cloned();
                self.saved = loaded?;
                self.allowed("settings.modify.system", "change saved connections")?;
                if let Some(saved) = self.saved.clone() {
                    self.restore(&saved)?;
                }
            }
            _ => return Err(invalid("Unknown resolution")),
        }
        self.save_system()?;
        Ok(self.state())
    }

    fn restore(&mut self, saved: &Config) -> Result<(), String> {
        let connectivity_check = saved
            .connectivity_check
            .zip(self.snapshot()?.connectivity_check_enabled);
        let check_changed = connectivity_check.filter(|(expected, actual)| expected != actual);
        if let Some((expected, _)) = check_changed {
            self.backend.set_connectivity_check(expected)?;
        }
        let mut changed = vec![];
        for profile in self.snapshot()?.profiles.iter().filter(|p| !p.unsaved) {
            let Some(prefs) = saved.profiles.get(&profile.uuid) else {
                continue;
            };
            if *prefs != Prefs::from(profile) {
                self.backend
                    .update(&profile.path, &Change::Prefs(Box::new(prefs.clone())))?;
                changed.push((profile.uuid.clone(), prefs.ip != profile.ip, prefs));
            }
        }
        self.read_snapshot()?;
        if let Some((expected, _)) = check_changed
            && self.snapshot()?.connectivity_check_enabled != Some(expected)
        {
            return Err("NetworkManager readback does not match the saved values".into());
        }
        for (uuid, _, prefs) in &changed {
            if Prefs::from(&self.profile(uuid)?) != **prefs {
                return Err("NetworkManager readback does not match the saved values".into());
            }
        }
        for (uuid, ip_changed, _) in changed {
            if ip_changed {
                self.reapply(&uuid)?;
            }
        }
        Ok(())
    }
}
