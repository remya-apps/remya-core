//! Request paths whose work must not run under the system-feature State lock.
use crate::{
    ai,
    auto_brightness::{AutoBrightness, Event},
    passkey_request,
    paths::Roots,
    shared_tables::{CODE_THEME, PREFERENCES, SharedFile},
    state::State,
};
use remya_applications as applications;
use remya_background::{BackgroundManager, RealDesktop};
use remya_display::software_dimming::{OUTPUT_PREFIX, SoftwareDimming};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};

pub const GOOGLE_ACCOUNT: &str = "google-account";
pub const AUTO_BRIGHTNESS: &str = "auto-brightness";
pub fn is_auto_brightness(id: &str) -> bool {
    id == AUTO_BRIGHTNESS || id.starts_with("auto-brightness.")
}
const GOOGLE_CONNECT: &str = "google-account.connect";
const GOOGLE_AVATAR_SYNC: &str = "google-account.avatar-sync";
const GOOGLE_CANCEL: &str = "google-account.cancel";
const GOOGLE_DISCONNECT: &str = "google-account.disconnect";

const SHARED_REASON: &str = "Applies to all Remy'a apps.";

pub fn is_google_account_write(id: &str) -> bool {
    [
        GOOGLE_CONNECT,
        GOOGLE_CANCEL,
        GOOGLE_DISCONNECT,
        GOOGLE_AVATAR_SYNC,
    ]
    .contains(&id)
}

#[derive(Clone)]
pub struct Requests {
    pub ai: Arc<ai::Ai>,
    pub google_account: Arc<remya_google_account::Account>,
    pub theme: Arc<Mutex<SharedFile>>,
    /// One file for each of [`PREFERENCES`].
    pub shared: Arc<[Mutex<SharedFile>]>,
    pub background: Arc<Mutex<BackgroundManager<RealDesktop>>>,
    pub apps: Arc<Mutex<remya_app_preferences::Store>>,
    pub software_dimming: Arc<Mutex<SoftwareDimming>>,
    pub auto_brightness: AutoBrightness,
    auto_brightness_reasons: Arc<BTreeMap<String, Value>>,
    kiosk: Arc<Mutex<remya_kiosk::Kiosk>>,
    code_themes: remya_code_highlight::Store,
    highlighter: Arc<remya_code_highlight::Highlighter>,
    catalog_prefixes: Arc<BTreeSet<String>>,
}

impl Requests {
    pub fn new(roots: &Roots, catalog: &Value, background: BackgroundManager<RealDesktop>) -> Self {
        let mut prefixes = BTreeSet::from([GOOGLE_ACCOUNT.to_owned()]);
        let mut auto_brightness_reasons = BTreeMap::new();
        for page in catalog["pages"].as_array().unwrap() {
            prefixes.insert(
                page["id"]
                    .as_str()
                    .unwrap()
                    .split('.')
                    .next()
                    .unwrap()
                    .to_owned(),
            );
            for section in page["sections"].as_array().unwrap() {
                for control in section["controls"].as_array().unwrap() {
                    let id = control["id"].as_str().unwrap();
                    if is_auto_brightness(id) {
                        auto_brightness_reasons.insert(id.to_owned(), control["reason"].clone());
                    }
                    prefixes.insert(
                        control["id"]
                            .as_str()
                            .unwrap()
                            .split('.')
                            .next()
                            .unwrap()
                            .to_owned(),
                    );
                }
            }
        }
        let code_themes = remya_code_highlight::Store::new(
            roots.data.join("code-themes"),
            remya_display::atomic_write,
        );
        Self {
            theme: Arc::new(Mutex::new(SharedFile::theme(
                roots.shared.join("theme.toml"),
            ))),
            shared: PREFERENCES
                .map(|table| {
                    let path = roots.shared.join(format!("{}.toml", table.name));
                    Mutex::new(if table.name == CODE_THEME.name {
                        SharedFile::code_theme(path, code_themes.clone())
                    } else {
                        SharedFile::new(table, path)
                    })
                })
                .into(),
            background: Arc::new(Mutex::new(background)),
            ai: Arc::new(ai::Ai::new(
                roots.shared.join("ai.toml"),
                roots.cache.join("models-dev.json"),
            )),
            google_account: Arc::new(remya_google_account::Account::new(
                roots.shared.join("google-oauth-client.json"),
                roots.cache.clone(),
            )),
            apps: Arc::new(Mutex::new(remya_app_preferences::Store::new(
                roots.system.parent().expect("config root").into(),
                remya_app_preferences::data_roots(),
                prefixes.clone(),
                remya_display::atomic_write,
            ))),
            software_dimming: Arc::default(),
            auto_brightness: AutoBrightness::new(
                roots.system.join("auto-brightness.toml"),
                roots.state.join("auto-brightness-camera.json"),
            ),
            auto_brightness_reasons: Arc::new(auto_brightness_reasons),
            kiosk: Arc::new(Mutex::new(remya_kiosk::Kiosk::new(
                roots.system.join(remya_kiosk::CONFIG_FILE),
            ))),
            code_themes,
            highlighter: Arc::default(),
            catalog_prefixes: Arc::new(prefixes),
        }
    }

    pub fn is_app_setting(&self, id: &str) -> bool {
        remya_app_preferences::setting_prefix(id)
            .is_some_and(|prefix| !self.catalog_prefixes.contains(prefix))
    }

    pub fn stop_kiosk(&self) -> Result<(), String> {
        self.kiosk.lock().unwrap().stop_preview()
    }

    pub fn execute(
        &self,
        state: &Mutex<State>,
        method: &str,
        args: &[String],
    ) -> Option<Result<Value, String>> {
        let key = args.first().map(String::as_str).unwrap_or_default();
        if is_auto_brightness(key) {
            return match method {
                "Get" => Some(self.get_auto_brightness(key)),
                "Set" => Some(self.auto_brightness.set(key, &args[1])),
                _ => None,
            };
        }
        if let Some(output) = key.strip_prefix(OUTPUT_PREFIX) {
            return match method {
                "Get" => Some(Ok(self.software_dimming.lock().unwrap().get(output))),
                "Set" => Some(
                    self.software_dimming
                        .lock()
                        .unwrap()
                        .set(output, &args[1])
                        .inspect(|value| {
                            self.brightness_changed(key, &args[1], value);
                        }),
                ),
                _ => None,
            };
        }
        // Check the static table first so unrelated requests never wait for a file lock.
        for (table, file) in PREFERENCES.iter().zip(self.shared.iter()) {
            let owns = table.field(key).is_some();
            match method {
                "Get" if table.name == key => {
                    let file = file.lock().unwrap();
                    return Some(file.read().map(|value| file.published(value)));
                }
                "Get" if owns => {
                    return Some(file.lock().unwrap().setting(key, &SHARED_REASON.into()));
                }
                "Set" if owns => {
                    // The theme file is stored before its choice; a failure keeps the last value.
                    if table.name == CODE_THEME.name
                        && let Err(error) = self.ensure_code_theme(&args[1])
                    {
                        return Some(Err(error));
                    }
                    let mut file = file.lock().unwrap();
                    return Some(file.set(key, &args[1]).map(|value| file.published(value)));
                }
                _ => {}
            }
        }
        if ["Get", "Set", "Replace"].contains(&method) && self.is_app_setting(key) {
            let mut apps = self.apps.lock().unwrap();
            return Some(match method {
                "Get" => apps.get(key),
                "Set" => apps.set(key, &args[1], None),
                "Replace" => apps.set(key, &args[1], Some(&args[2])),
                _ => unreachable!(),
            });
        }
        match method {
            "Highlight" => Some(self.highlight(key)),
            "GoogleTasks" => Some(self.google_account.tasks_request(key)),
            "GoogleCalendar" => Some(self.google_account.calendar_request(key)),
            "OpenApp" => Some(self.apps.lock().unwrap().open(key, &args[1])),
            "Get" if ai::Ai::is_get(key) => Some(self.ai.get(key)),
            "Set" if ai::SET_IDS.contains(&key) => Some(self.ai.set(key, &args[1])),
            "Set" if key == passkey_request::DELETE => Some(Err(
                "InvalidArgument:Use PasskeyCredentials with an anonymous PIN pipe.".into(),
            )),
            "Set" if key == passkey_request::OPEN_PROVIDER => {
                Some(passkey_request::open_provider(&args[1]))
            }
            "Set" if remya_kiosk::IDS.contains(&key) => {
                Some(self.kiosk.lock().unwrap().set(key, &args[1]))
            }
            "Set" if is_google_account_write(key) => Some(self.write_google_account(key, &args[1])),
            "Get" => match key {
                GOOGLE_ACCOUNT => Some(Ok(serde_json::json!(self.google_account.status()))),
                "passkeys" => Some(Ok(passkey_request::state())),
                passkey_request::LIST
                | passkey_request::DELETE
                | passkey_request::OPEN_PROVIDER => {
                    let mut value = passkey_request::state();
                    value["id"] = key.into();
                    let supported = if key == passkey_request::OPEN_PROVIDER {
                        value["providers"]
                            .as_array()
                            .is_some_and(|providers| !providers.is_empty())
                    } else {
                        value["available"] == true
                    };
                    value["availability"] = if supported { "available" } else { "planned" }.into();
                    Some(Ok(value))
                }
                "kiosk" => Some(Ok(self.kiosk.lock().unwrap().read())),
                _ if remya_kiosk::IDS.contains(&key) => {
                    Some(Ok(self.kiosk.lock().unwrap().read_setting(key)))
                }
                "theme" => Some(self.theme.lock().unwrap().read()),
                "accent" => Some(Ok(self.background.lock().unwrap().accent_state())),
                "installed-apps" => Some(applications::read()),
                _ if key.starts_with("installed-apps:") => Some(applications::search(&key[15..])),
                _ if key.starts_with("installed-app:") => Some(applications::details(&key[14..])),
                _ if applications::IDS.contains(&key) => {
                    Some(applications::read().map(|mut value| {
                        value["id"] = key.into();
                        value["availability"] = "available".into();
                        value
                    }))
                }
                _ => None,
            },
            "Set" if key == applications::UNINSTALL => {
                let work = state.lock().unwrap().prepare_uninstall(&args[1]);
                let work_started = work.is_ok();
                let result = work.and_then(|work| work());
                let mut state = state.lock().unwrap();
                // A rejected concurrent uninstall must not clear the active one's guard.
                if work_started {
                    state.uninstalling = false;
                    state.reap_authorization();
                }
                Some(result)
            }
            _ => None,
        }
    }

    fn get_auto_brightness(&self, key: &str) -> Result<Value, String> {
        if key == AUTO_BRIGHTNESS {
            return Ok(self.auto_brightness.get());
        }
        let reason = self
            .auto_brightness_reasons
            .get(key)
            .ok_or("InvalidArgument:Unknown setting")?;
        let state = self.auto_brightness.get();
        let value = match key {
            "auto-brightness.enabled" => state["enabled"].clone(),
            "auto-brightness.source" => state["source"].clone(),
            "auto-brightness.interval" => json!(state["interval"].to_string()),
            "auto-brightness.output" => Value::Object(
                state["outputs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|output| {
                        Some((
                            output["output"].as_str()?.to_owned(),
                            output["enabled"].clone(),
                        ))
                    })
                    .collect(),
            ),
            _ => Value::Null,
        };
        Ok(json!({"id":key,"availability":"available","reason":reason,"value":value}))
    }

    pub fn brightness_changed(&self, key: &str, raw: &str, response: &Value) {
        if let Some(output) = key.strip_prefix(OUTPUT_PREFIX) {
            if response["available"] == true
                && let Ok(percent) = raw.parse()
            {
                self.auto_brightness.send(Event::Gamma {
                    output: output.into(),
                    percent,
                });
            }
            return;
        }
        let (output, requested) = if let Some(output) = key.strip_prefix("display-brightness:") {
            (output.to_owned(), raw.parse::<u32>().ok())
        } else if key == remya_display::manager::BRIGHTNESS {
            let Ok(request) = serde_json::from_str::<Value>(raw) else {
                return;
            };
            let Some(output) = request["output"].as_str() else {
                return;
            };
            (
                output.to_owned(),
                request["value"]
                    .as_str()
                    .and_then(|value| value.parse().ok()),
            )
        } else {
            return;
        };
        if let Some(percent) = response["outputs"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|brightness| brightness["output"] == output)
            .and_then(|brightness| brightness["percent"].as_u64().map(|percent| percent as u32))
            .or(requested)
        {
            self.auto_brightness.send(Event::Manual { output, percent });
        }
    }

    fn ensure_code_theme(&self, choice: &str) -> Result<(), String> {
        remya_code_highlight::validate_choice(choice)
            .map_err(|error| format!("InvalidArgument:{error}"))?;
        self.code_themes
            .ensure(choice)
            .map(|_| ())
            .map_err(|error| format!("OperationFailed:{error}"))
    }

    /// Uses the slot's saved theme file when it parses, else the app's role colors.
    fn highlight(&self, raw: &str) -> Result<Value, String> {
        let request = remya_code_highlight::Request::parse(raw)
            .map_err(|error| format!("InvalidArgument:{error}"))?;
        let index = PREFERENCES
            .iter()
            .position(|table| table.name == CODE_THEME.name)
            .expect("code theme table");
        let choice = self.shared[index]
            .lock()
            .unwrap()
            .code_theme_choice(request.dark);
        let theme = self
            .highlighter
            .theme_for_choice(&choice, &self.code_themes)
            .ok()
            .flatten();
        self.highlighter.highlight(&request, theme.as_deref())
    }

    fn write_google_account(&self, id: &str, raw: &str) -> Result<Value, String> {
        match id {
            GOOGLE_CONNECT => {
                if !raw.trim_start().starts_with('{') {
                    return Err(
                        "InvalidArgument:Expected {calendar?:bool,tasks?:bool,profile?:bool}."
                            .into(),
                    );
                }
                let requested = serde_json::from_str(raw).map_err(
                    |_| "InvalidArgument:Expected {calendar?:bool,tasks?:bool,profile?:bool}.",
                )?;
                self.google_account.connect(requested)
            }
            GOOGLE_AVATAR_SYNC => {
                let enabled: bool =
                    serde_json::from_str(raw).map_err(|_| "InvalidArgument:Expected a boolean.")?;
                self.google_account.set_avatar_sync(enabled)
            }
            GOOGLE_CANCEL | GOOGLE_DISCONNECT => {
                let value = serde_json::from_str::<Value>(raw)
                    .map_err(|_| "InvalidArgument:Expected an empty object.")?;
                if !value.as_object().is_some_and(serde_json::Map::is_empty) {
                    return Err("InvalidArgument:Expected an empty object.".into());
                }
                if id == GOOGLE_CANCEL {
                    Ok(self.google_account.cancel_authorization())
                } else {
                    self.google_account.disconnect()
                }
            }
            _ => unreachable!(),
        }
        .map(|status| serde_json::json!(status))
    }
}
