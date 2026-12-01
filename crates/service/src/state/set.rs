//! Set dispatcher: validates availability and routes writes to each feature.
use super::*;
use remya_storage::search_index;

impl State {
    pub(super) fn set(&mut self, key: &str, value: &str) -> Result<Value, String> {
        if key == remya_power::idle::START_ID {
            if value != "start" {
                return Err(invalid("Use start to ensure hypridle is running"));
            }
            self.power.ensure_idle()?;
            return Ok(json!({"running":true}));
        }
        if key == remya_display::night_light::GAMMA {
            return self.night_light.set_gamma(value);
        }
        if let Some(output) = key.strip_prefix("display-brightness:") {
            return self.display.set_output_brightness(output, value);
        }
        if remya_power::is_setting(key) {
            return self.power.set(key, value);
        }
        let control = self
            .controls()
            .into_iter()
            .find(|c| c["id"] == key)
            .ok_or_else(|| invalid("Unknown setting"))?;
        if control["availability"] != "available" {
            return Err(format!("Unavailable:{}", control["reason"]));
        }
        if key == BACKUP_RESTORE {
            let theme = self
                .requests
                .theme
                .lock()
                .unwrap()
                .restore_theme_backup(value)?;
            self.theme_error = None;
            return Ok(theme);
        }
        if key == BACKUP_EXPORT {
            return Err(invalid("Use Get to export the theme backup."));
        }
        if printers::IDS.contains(&key) {
            return self.printers.set(key, value);
        }
        if let Some(page) = linked_page(key) {
            if value != "open" {
                return Err(invalid("Use open to open the linked Settings page"));
            }
            return self.execute("Open", &[page.into()]);
        }
        if account::IDS.contains(&key) {
            self.account.set(key, value, atomic_write)?;
            return self.account_information();
        }
        if [
            remya_network::airplane::ENABLED,
            remya_network::airplane::WIFI,
        ]
        .contains(&key)
        {
            let result = remya_network::airplane::set(&self.bluetooth, key, value);
            let _ = self.network.refresh();
            return result;
        }
        if remya_network::proxy::IDS.contains(&key) {
            return self.proxy.set(key, value);
        }
        if search_index::IDS.contains(&key) {
            return search_index::set(key, value);
        }
        if remya_bluetooth::is_setting(key) {
            return self.bluetooth.set(key, value);
        }
        if is_network_setting(key) {
            return self.network.set(key, value);
        }
        if input::is_setting(key) {
            return self.input.set(key, value);
        }
        if input::is_desktop_setting(key) {
            return self.desktop.set(key, value);
        }
        if packs::is_setting(key) {
            return self.themes.set(key, value);
        }
        if text_size::is_setting(key) {
            return self.text_size.set(value);
        }
        if language::is_setting(key) {
            let values = self.language.plan(key, value)?;
            let written = self.request(Request::Language { values }).map(|_| ());
            return self.language.finish(written);
        }
        if startup::IDS.contains(&key) {
            return self.startup.set(key, value);
        }
        if default_apps::IDS.contains(&key) {
            return self.default_apps.set(key, value);
        }
        if remya_storage::is_setting(key) {
            if self.uninstalling {
                return Err("Busy:Wait for the application uninstall to finish".into());
            }
            if self.updates.busy() {
                return Err("Busy:Wait for the system update operation to finish".into());
            }
            let request = match key {
                "cleanup.package-cache" => {
                    let p: remya_storage::packages::PackageCache = remya_storage::payload(value)?;
                    remya_storage::packages::validate_keep(p.keep)?;
                    Some(Request::PackageCache {
                        keep: p.keep,
                        uninstalled: p.uninstalled,
                    })
                }
                "cleanup.orphans" => {
                    let p: remya_storage::packages::RemovePackages = remya_storage::payload(value)?;
                    Some(Request::RemovePackages {
                        packages: p.packages,
                    })
                }
                _ => None,
            };
            if let Some(request) = request {
                let session = self
                    .privileged
                    .as_ref()
                    .ok_or_else(|| {
                        self.auth_error
                            .clone()
                            .unwrap_or("Open Settings and authorize system changes first".into())
                    })?
                    .clone();
                return self.storage.start_privileged(move || {
                    session
                        .try_lock()
                        .map_err(|_| "Busy:Another authorized operation is running")?
                        .call(&request)
                });
            }
            return self.storage.set(key, value);
        }
        if updates::is_setting(key) {
            if self.uninstalling {
                return Err("Busy:Wait for the application uninstall to finish".into());
            }
            if self.storage.busy() {
                return Err("Busy:Wait for the storage operation to finish".into());
            }
            return self.updates.set(key, value);
        }
        if remya_camera::is_setting(key) {
            return self.cameras.set(key, value);
        }
        if sound::is_setting(key) {
            return self.sound.set(key, value);
        }
        if applications::appimages::is_setting(key) {
            return self.appimages.set(key, value);
        }
        if applications::external_tools::is_setting(key) {
            if value != "open" {
                return Err(invalid("Use open to launch the configuration tool"));
            }
            return applications::external_tools::open(key);
        }
        if applications::IDS.contains(&key) {
            return Err("ReadOnly:Read installed-apps or installed-app:<desktop-id>".into());
        }
        if key == hostname::RENAME {
            hostname::validate_name(value)?;
            self.hostname.refresh()?;
            let expected = self.hostname.prepare(value)?;
            return self.rename_hostname(value, expected);
        }
        if remya_system_information::IDS.contains(&key) {
            return Err("ReadOnly:System information cannot be changed".into());
        }
        if is_display_setting(key) {
            return self.display.set(key, value);
        }
        if is_night_light_setting(key) {
            return self.night_light.set(key, value);
        }
        if is_background_setting(key) {
            return self.requests.background.lock().unwrap().set(key, value);
        }
        if is_accent_setting(key) {
            return self
                .requests
                .background
                .lock()
                .unwrap()
                .set_accent(key, value);
        }
        if fonts::IDS.contains(&key) {
            return match key {
                fonts::INSTALL => self.fonts.install(value),
                fonts::UNINSTALL => self.fonts.uninstall(value),
                _ => Err("ReadOnly:Use get font-search:<query> or get font:<family>".into()),
            };
        }
        if key == APPLY_TO_SYSTEM {
            if value != "apply" {
                return Err(invalid(
                    "Use apply to apply the Remy'a theme mode to the system",
                ));
            }
            let theme = self.requests.theme.lock().unwrap().read()?;
            let mode = if theme["theme"]["theme_mode"] == "dark" {
                SystemThemeMode::Dark
            } else {
                SystemThemeMode::Light
            };
            return self.appearance.apply(mode);
        }
        if THEME.field(key).is_some() {
            let value = self.requests.theme.lock().unwrap().set(key, value)?;
            self.theme_error = None;
            return Ok(value);
        }
        self.refresh_date()?;
        let (request, keys) = match key {
            ZONE => {
                if !clock::list_timezones()?.iter().any(|z| z.id == value) {
                    return Err(invalid("Unknown time zone"));
                }
                (
                    Request::Timezone {
                        timezone: value.into(),
                    },
                    vec!["timezone"],
                )
            }
            AUTO => {
                let enabled = match value {
                    "true" => true,
                    "false" => false,
                    _ => return Err(invalid("Use true or false")),
                };
                (Request::Automatic { enabled }, vec!["ntp"])
            }
            SYNC => {
                if value != "sync" {
                    return Err(invalid("Use sync"));
                }
                (Request::Sync {}, vec![])
            }
            SERVERS => {
                let servers = serde_json::from_str::<Vec<String>>(value)
                    .map_err(|_| invalid("Expected JSON server array"))?;
                if servers.len() > 16
                    || servers
                        .iter()
                        .any(|s| s.is_empty() || s.contains([' ', '/', '\n']) || s.starts_with('-'))
                {
                    return Err(invalid("Invalid time servers"));
                }
                (Request::Servers { servers }, vec!["time_servers"])
            }
            MANUAL => {
                #[derive(serde::Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Manual {
                    local_time: String,
                    timezone: String,
                }
                let p: Manual = serde_json::from_str(value)
                    .map_err(|_| invalid("Expected local_time and timezone"))?;
                (
                    Request::Manual {
                        local_time: p.local_time,
                        timezone: p.timezone,
                    },
                    vec!["ntp"],
                )
            }
            _ => return Err(invalid("Unknown setting")),
        };
        let state = self.privileged(request)?;
        self.save_date(state, &keys)
    }
}
