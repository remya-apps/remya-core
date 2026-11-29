//! Manage and Resolve: adopting external state or reapplying saved preferences.
use super::*;

impl State {
    pub(super) fn manage(&mut self, feature: &str) -> Result<Value, String> {
        match feature {
            "display" => self.display.manage()?,
            "night-light" => self.night_light.manage()?,
            "input" => self.input.manage()?,
            "desktop" => self.desktop.manage()?,
            "themes" => self.themes.manage()?,
            "text-size" => self.text_size.manage()?,
            "language" => self.language.manage()?,
            "hostname" => self.hostname.manage()?,
            "default-apps" => self.default_apps.manage()?,
            "startup" => self.startup.manage()?,
            "network" => self.network.manage()?,
            "background" => self.requests.background.lock().unwrap().manage()?,
            "power" => self.power.manage()?,
            "cameras" => self.cameras.manage()?,
            "cleanup" => self.storage.manage()?,
            "appimages" => self.appimages.manage()?,
            "updates" => self.updates.manage()?,
            "appearance" => return self.appearance.manage(),
            "date-time" => {
                self.refresh_date()?;
                let mut snapshot = self.saved.clone();
                snapshot["version"] = json!(1);
                if !self.date_file().try_exists().map_err(|e| e.to_string())? {
                    write(&self.date_file(), &snapshot)?;
                }
            }
            _ => return Err(invalid("Unknown feature")),
        }
        self.execute("Get", &[feature.into()])
    }

    pub(super) fn resolve(&mut self, feature: &str, source: &str) -> Result<Value, String> {
        if feature == "power" {
            return self.power.resolve(source);
        }
        if let Some(name) = feature.strip_prefix("cameras:") {
            return self.cameras.resolve(name, source);
        }
        if feature == "network" {
            return self.network.resolve(source);
        }
        if feature == "input" {
            return self.input.resolve(source);
        }
        if feature == "desktop" {
            return self.desktop.resolve(source);
        }
        if feature == "themes" {
            return self.themes.resolve(source);
        }
        if feature == text_size::FEATURE {
            return self.text_size.resolve(source);
        }
        if feature == language::FEATURE {
            return match self.language.resolve(source)? {
                Some(values) => {
                    let written = self.request(Request::Language { values }).map(|_| ());
                    self.language.finish(written)
                }
                None => Ok(self.language.state()),
            };
        }
        if feature == "startup" {
            return self.startup.resolve(source);
        }
        if feature == "default-apps" {
            return self.default_apps.resolve(source);
        }
        if feature == "hostname" {
            self.hostname.refresh()?;
            match source {
                "system" => self.hostname.adopt()?,
                "settings" => {
                    let name = self.hostname.saved()?;
                    let expected = self.hostname.expected()?;
                    self.rename_hostname(&name, expected)?;
                }
                _ => return Err(invalid("Unknown resolution")),
            }
            return Ok(self.configuration());
        }
        if feature == "display" {
            self.display.resolve(source)?;
            return Ok(self.configuration());
        }
        if feature == "night-light" {
            self.night_light.resolve(source)?;
            return Ok(self.configuration());
        }
        if feature == "background" {
            self.requests.background.lock().unwrap().resolve(source)?;
            return Ok(self.configuration());
        }
        if !["system", "settings"].contains(&source) {
            return Err(invalid("Unknown resolution"));
        }
        match feature {
            "appearance" => return self.appearance.resolve(source),
            "date-time" => {
                self.refresh_date()?;
                if source == "system" {
                    let state = clock::read_date_time()?;
                    self.save_date(state, &["timezone", "ntp", "time_servers"])?;
                } else {
                    let saved = self.saved.clone();
                    self.set(ZONE, saved["timezone"].as_str().unwrap())?;
                    if self.date["time_servers"] != saved["time_servers"] {
                        self.set(AUTO, "true")?;
                        self.set(SERVERS, &saved["time_servers"].to_string())?;
                    }
                    self.set(
                        AUTO,
                        if saved["ntp"] == true {
                            "true"
                        } else {
                            "false"
                        },
                    )?;
                }
            }
            _ => return Err(invalid("Unknown feature")),
        }
        Ok(self.configuration())
    }
}
