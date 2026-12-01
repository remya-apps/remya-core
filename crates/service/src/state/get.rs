//! Get dispatcher: feature states, setting values, catalog and lookups.
use super::*;
use remya_storage::search_index;

impl State {
    pub(super) fn get(&mut self, key: &str) -> Result<Value, String> {
        match key {
            "theme" | BACKUP_EXPORT => self.requests.theme.lock().unwrap().read(),
            BACKUP_RESTORE => {
                let mut control = self
                    .controls()
                    .into_iter()
                    .find(|c| c["id"] == key)
                    .ok_or_else(|| invalid("Unknown setting"))?
                    .clone();
                control["value"] = json!({"preview_method": "PreviewThemeBackup"});
                Ok(control)
            }
            "appearance" => {
                self.appearance.refresh();
                Ok(self.appearance.state())
            }
            "system" => {
                self.appearance.refresh();
                serde_json::to_value(self.appearance.system()).map_err(|error| error.to_string())
            }
            APPLY_TO_SYSTEM => {
                self.appearance.refresh();
                let mut control = self
                    .controls()
                    .into_iter()
                    .find(|c| c["id"] == key)
                    .unwrap()
                    .clone();
                control["appearance"] = self.appearance.state();
                Ok(control)
            }
            STYLE | MODE | CONTRAST => {
                let reason = self
                    .controls()
                    .into_iter()
                    .find(|c| c["id"] == key)
                    .unwrap()["reason"]
                    .clone();
                self.requests.theme.lock().unwrap().setting(key, &reason)
            }
            "configuration" => {
                self.refresh();
                Ok(self.configuration())
            }
            "date-time" | ZONE | MANUAL | AUTO | SYNC | SERVERS => {
                self.refresh_date()?;
                let mut v = self.date.clone();
                v["error"] = json!(self.date_error.as_ref().or(self.auth_error.as_ref()));
                if key != "date-time" {
                    v["id"] = json!(key);
                    v["availability"] = json!("available");
                    v["value"] = match key {
                        ZONE => v["timezone"].clone(),
                        MANUAL => v["local_time"].clone(),
                        AUTO => v["ntp"].clone(),
                        SYNC => v["ntp_synchronized"].clone(),
                        _ => v["time_servers"].clone(),
                    };
                }
                Ok(v)
            }
            "display" => {
                let _ = self.display.refresh();
                Ok(self.display.state())
            }
            "display-brightness" => {
                self.display.refresh()?;
                Ok(self.display.brightness_state())
            }
            _ if key.starts_with("display-brightness:") => {
                self.display.output_brightness(&key[19..])
            }
            remya_display::night_light::GAMMA => Ok(self.night_light.gamma_state()),
            _ if is_display_setting(key) => {
                let _ = self.display.refresh();
                let control = self
                    .controls()
                    .into_iter()
                    .find(|c| c["id"] == key)
                    .ok_or_else(|| invalid("Unknown setting"))?;
                Ok(json!({
                    "id": key,
                    "availability": control["availability"],
                    "reason": control["reason"],
                    "value": self.display.setting_value(key),
                    "error": self.display.error(),
                }))
            }
            "night-light" => {
                let _ = self.night_light.refresh();
                Ok(self.night_light.state())
            }
            _ if is_night_light_setting(key) => {
                let _ = self.night_light.refresh();
                let control = self
                    .controls()
                    .into_iter()
                    .find(|c| c["id"] == key)
                    .ok_or_else(|| invalid("Unknown setting"))?;
                Ok(json!({
                    "id": key,
                    "availability": control["availability"],
                    "reason": control["reason"],
                    "value": self.night_light.setting_value(key),
                    "error": self.night_light.state()["error"],
                }))
            }
            "background" => {
                let _ = self.requests.background.lock().unwrap().refresh();
                Ok(self.background_state())
            }
            "accent" => Ok(self.accent_state()),
            _ if is_background_setting(key) || is_accent_setting(key) => {
                let mut background = self.requests.background.lock().unwrap();
                let _ = background.refresh();
                let control = self
                    .controls()
                    .into_iter()
                    .find(|c| c["id"] == key)
                    .ok_or_else(|| invalid("Unknown setting"))?;
                let value = if is_accent_setting(key) {
                    background.accent_value(key)
                } else {
                    background.setting_value(key)
                };
                Ok(json!({
                    "id": key,
                    "availability": control["availability"],
                    "reason": control["reason"],
                    "value": value,
                    "error": background.error(),
                }))
            }
            // Polled every second: answered from the last state, without a NM read.
            "network-traffic" => Ok(self.network.traffic()),
            "airplane" => remya_network::airplane::read(&self.bluetooth),
            "proxy" => Ok(self.proxy.read()),
            _ if remya_network::proxy::IDS.contains(&key) => self.proxy.get(key),
            _ if key == search_index::ID || search_index::IDS.contains(&key) => {
                Ok(search_index::get(key))
            }
            remya_network::airplane::ENABLED | remya_network::airplane::WIFI => {
                let state = remya_network::airplane::read(&self.bluetooth)?;
                let value = if key == remya_network::airplane::ENABLED {
                    &state["enabled"]
                } else {
                    &state["wifi_enabled"]
                };
                Ok(json!({"id":key,"availability":"available","value":value}))
            }
            "bluetooth" => self.bluetooth.read(),
            _ if remya_bluetooth::is_setting(key) => {
                let state = self.bluetooth.read()?;
                Ok(
                    json!({"id":key,"availability":"available","reason":"Uses system BlueZ.","value":state,"error":state["error"]}),
                )
            }
            "network" => {
                let _ = self.network.refresh();
                Ok(self.network.state())
            }
            _ if is_network_setting(key)
                && self
                    .controls()
                    .iter()
                    .any(|c| c["id"] == key && c["availability"] == "available") =>
            {
                let _ = self.network.refresh();
                Ok(
                    json!({"id":key,"availability":"available","reason":"Uses NetworkManager through the Settings service.","value":self.network.read_value(key),"error":self.network.state()["error"]}),
                )
            }
            "input" => {
                let _ = self.input.refresh();
                Ok(self.input.state())
            }
            "desktop" => {
                let _ = self.desktop.refresh();
                Ok(self.desktop.state())
            }
            _ if input::is_desktop_setting(key) => {
                let _ = self.desktop.refresh();
                Ok(
                    json!({"id":key,"availability":"available","reason":"Uses Hyprland compositor options.","value":self.desktop.setting_value(key),"error":self.desktop.state()["error"]}),
                )
            }
            "themes" => {
                let _ = self.themes.refresh();
                Ok(self.themes.state())
            }
            text_size::FEATURE => {
                let _ = self.text_size.refresh();
                Ok(self.text_size.state())
            }
            language::FEATURE => {
                let _ = self.language.refresh();
                Ok(self.language.state())
            }
            _ if language::is_setting(key) => {
                let _ = self.language.refresh();
                Ok(
                    json!({"id":key,"availability":"available","reason":"Uses systemd-localed.","value":self.language.setting_value(key),"error":self.language.state()["error"]}),
                )
            }
            language::LOCALES => self.language.locales(),
            _ if key.starts_with(language::PREVIEW) => {
                language::preview(&key[language::PREVIEW.len()..])
            }
            "keyboard-layouts" => Ok(input::xkb::Rules::load()?.catalog()),
            _ if text_size::is_setting(key) => {
                let _ = self.text_size.refresh();
                Ok(
                    json!({"id":key,"availability":"available","reason":"Uses the GNOME interface text-scaling-factor.","value":self.text_size.setting_value(),"error":self.text_size.state()["error"]}),
                )
            }
            _ if key.starts_with(packs::PREVIEW) => {
                self.themes.preview(&key[packs::PREVIEW.len()..])
            }
            _ if packs::is_setting(key) => {
                let _ = self.themes.refresh();
                Ok(
                    json!({"id":key,"availability":"available","reason":"Uses GNOME interface settings, GTK, KDE, XCursor and Hyprland.","value":self.themes.setting_value(key),"error":self.themes.state()["error"]}),
                )
            }
            _ if key.starts_with(input::LOOKUP) => self.input.lookup(&key[input::LOOKUP.len()..]),
            _ if input::is_setting(key) => {
                let read = self.input.refresh();
                if key == input::TOUCH_OUTPUT
                    && let Some(reason) = read
                        .as_ref()
                        .err()
                        .map(String::as_str)
                        .or_else(|| self.input.touchscreen_unavailable())
                {
                    return Ok(
                        json!({"id":key,"availability":"unavailable","reason":reason,"value":null,"error":self.input.state()["error"]}),
                    );
                }
                Ok(
                    json!({"id":key,"availability":"available","reason":"Uses Hyprland input settings and key bindings.","value":self.input.setting_value(key),"error":self.input.state()["error"]}),
                )
            }
            "startup" => {
                let _ = self.startup.refresh();
                Ok(self.startup.state())
            }
            _ if key.starts_with("startup-candidates:") => self.startup.candidates(&key[19..]),
            _ if startup::IDS.contains(&key) => {
                let _ = self.startup.refresh();
                Ok(
                    json!({"id":key,"availability":"available","reason":"Uses XDG autostart entries started by UWSM.","value":self.startup.state()}),
                )
            }
            "default-apps" => {
                let _ = self.default_apps.refresh();
                Ok(self.default_apps.state())
            }
            _ if key.starts_with("default-applications:") => {
                self.default_apps.applications(&key[21..])
            }
            _ if key.starts_with("default-types:") => self.default_apps.search(&key[14..]),
            _ if key.starts_with("default-candidates:") => self
                .default_apps
                .candidates(&key[19..].split(',').map(str::to_owned).collect::<Vec<_>>()),
            _ if default_apps::IDS.contains(&key) => {
                let _ = self.default_apps.refresh();
                let mut state = self.default_apps.state();
                state["id"] = json!(key);
                state["availability"] = json!("available");
                state["value"] = state["groups"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|group| group["id"] == key)
                    .map(|group| {
                        json!(
                            group["types"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|t| (
                                    t.as_str().unwrap().to_string(),
                                    state["system"][t.as_str().unwrap()].clone()
                                ))
                                .collect::<std::collections::BTreeMap<_, _>>()
                        )
                    })
                    .unwrap_or(Value::Null);
                Ok(state)
            }
            "input-method-tools" => applications::external_tools::read("time"),
            _ if key.starts_with("external-tools:") => {
                applications::external_tools::read(&key[15..])
            }
            _ if applications::external_tools::is_setting(key) => {
                applications::external_tools::read_setting(key)
            }
            "account-information" => self.account_information(),
            _ if account::IDS.contains(&key) => self
                .account_information()
                .map(|state| AccountInformation::setting(key, state)),
            "storage" | "cleanup" => Ok(self.storage.read(key)),
            "printers" => Ok(self.printers.state()),
            _ if printers::IDS.contains(&key) => Ok(self.printers.setting_value(key)),
            _ if remya_storage::is_setting(key) => Ok(self.storage.read_setting(key)),
            "updates" => {
                self.updates.refresh();
                Ok(self.updates.state())
            }
            _ if updates::is_setting(key) => {
                let mut value = self.updates.state();
                value["id"] = json!(key);
                // Missing tools are a host limit; a missing root updater is reported by `available`/`reason`.
                value["availability"] =
                    json!(if value["missing"].as_array().is_some_and(Vec::is_empty) {
                        "available"
                    } else {
                        "planned"
                    });
                Ok(value)
            }
            "cameras" => {
                let _ = self.cameras.refresh();
                Ok(self.cameras.state())
            }
            _ if remya_camera::is_setting(key) => {
                let _ = self.cameras.refresh();
                let mut value = self.cameras.state();
                value["id"] = json!(key);
                Ok(value)
            }
            "power" | "battery-saver" => Ok(self.power.read()),
            _ if remya_power::is_setting(key) => Ok(self.power.read_setting(key)),
            _ if key.starts_with("battery-history:") => self.power.query(&key[16..]),
            "sound" => {
                let _ = self.sound.refresh();
                let _ = self.power.refresh();
                Ok(self.sound.state())
            }
            _ if sound::is_setting(key) => {
                let _ = self.sound.refresh();
                let _ = self.power.refresh();
                let mut value = self.sound.state();
                value["id"] = json!(key);
                value["availability"] = json!("available");
                Ok(value)
            }
            "appimages" => Ok(self.appimages.state()),
            _ if applications::appimages::is_setting(key)
                && self.controls().iter().any(|c| c["id"] == key) =>
            {
                Ok(self.appimages.read_setting(key))
            }
            "fonts" => self.fonts.families(),
            _ if key.starts_with("font-search:") => self.fonts.search(&key[12..]),
            _ if key.starts_with("font:") => self.fonts.details(&key[5..]),
            "timezones" => {
                let zones = clock::list_timezones()?;
                Ok(
                    json!({"options":zones.iter().map(|z|&z.id).collect::<Vec<_>>(),"labels":zones.iter().map(|z|(z.id.clone(),json!(z.label))).collect::<serde_json::Map<_,_>>()}),
                )
            }
            "system-information" => {
                let _ = self.hostname.refresh();
                let mut value = remya_system_information::read();
                value["hostname"] = self.hostname_state();
                Ok(value)
            }
            "hostname" | hostname::RENAME => {
                let _ = self.hostname.refresh();
                let mut value = self.hostname_state();
                if key == hostname::RENAME {
                    value["id"] = json!(key);
                    value["availability"] = json!("available");
                    value["value"] = value["static_hostname"].clone();
                }
                Ok(value)
            }
            _ if remya_system_information::IDS.contains(&key) => {
                let snapshot = remya_system_information::read();
                let mut field = snapshot["values"][key].clone();
                field["id"] = json!(key);
                field["availability"] = json!("available");
                field["reason"] = json!("Read-only system information");
                Ok(field)
            }
            "about" => Ok(
                json!({"name":"Remy'a Core","version":env!("CARGO_PKG_VERSION"),"repository":"https://github.com/remyhuang03/remya-core","license":"PolyForm-Noncommercial-1.0.0","api_version":1}),
            ),
            "catalog" => {
                let mut v = self.catalog.clone();
                let pages = self.catalog["pages"].as_array().unwrap();
                v["pages"] = json!(
                    pages
                        .iter()
                        .map(|p| json!({
                            "id": p["id"], "title": p["title"], "category": p["category"],
                            "availability": p["availability"], "reason": p["reason"],
                            "description": p["description"], "preview": p["preview"]
                        }))
                        .collect::<Vec<_>>()
                );
                // Summaries omit controls, so clients cannot count coverage themselves.
                let controls = pages
                    .iter()
                    .flat_map(|p| p["sections"].as_array().into_iter().flatten())
                    .flat_map(|s| s["controls"].as_array().into_iter().flatten());
                let (total, planned) = controls.fold((0, 0), |(t, n), c| {
                    (t + 1, n + usize::from(c["availability"] == "planned"))
                });
                v["coverage"] =
                    json!({"supported": total - planned, "planned": planned, "total": total});
                Ok(v)
            }
            _ if key.starts_with("page:") => self.catalog["pages"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["id"] == page_alias(&key[5..]))
                .cloned()
                .ok_or_else(|| invalid("Unknown page")),
            _ => {
                let c = self
                    .controls()
                    .into_iter()
                    .find(|c| c["id"] == key)
                    .ok_or_else(|| invalid("Unknown setting"))?;
                Ok(
                    json!({"id":key,"availability":c["availability"],"reason":c["reason"],"value":null}),
                )
            }
        }
    }
}
