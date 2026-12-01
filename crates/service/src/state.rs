mod date_reconcile;
mod get;
mod manage;
mod search;
mod set;

use crate::paths::Roots;
use crate::privileged::{Request, STOPPED, Session};
use crate::shared_tables::{BACKUP_EXPORT, BACKUP_RESTORE, CONTRAST, MODE, STYLE, THEME};
use gio::glib::{Variant, variant::ToVariant};
use gio::prelude::AppInfoExt;
use remya_appearance::packs::{self, ThemePacks};
use remya_appearance::text_size::{self, TextSize};
use remya_appearance::{APPLY_TO_SYSTEM, DesktopTheme, SystemThemeMode};
use remya_applications as applications;
use remya_background::{
    BackgroundManager, RealDesktop, is_accent_setting, is_background_setting, manager::Paths,
};
use remya_date_time as clock;
use remya_date_time::language::{self, Language};
use remya_default_apps::{self as default_apps, DefaultApps};
use remya_display::{
    DisplayManager, Hyprctl, NightLight, RealSunset, atomic_write, is_display_setting,
    is_night_light_setting,
};
use remya_fonts::{self as fonts, FontManager, RealFontconfig};
use remya_input::{self as input, Input, RealHypr};
use remya_network::{NetworkManager, is_network_setting};
use remya_printers::{self as printers, Printers, RealCups};
use remya_sound::{self as sound, Sound, pulse::RealPulse};
use remya_startup::{self as startup, Startup};
use remya_system_information::account::{self, AccountInformation};
use remya_system_information::hostname::{self, HostnameManager};
use remya_updates::{self as updates, Updates};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    process::{Child, Command},
    sync::{Arc, Mutex},
};

pub fn linked_page(id: &str) -> Option<&'static str> {
    match id {
        "power.743773bd" => Some("battery-saver"),
        "power.03bd05ee" => Some("battery-usage"),
        _ => None,
    }
}

pub const ZONE: &str = "date-time.fb2a23dc";
pub const MANUAL: &str = "date-time.6422d209";
pub const AUTO: &str = "date-time.db451de3";
pub const SYNC: &str = "date-time.098d06ec";
pub const SERVERS: &str = "date-time.7e33a213";
fn invalid(message: &str) -> String {
    format!("InvalidArgument:{message}")
}
fn prefs(state: &clock::DateTimeState) -> Value {
    json!({"timezone":state.timezone,"ntp":state.ntp,"time_servers":state.time_servers})
}
fn write(path: &std::path::Path, value: &Value) -> Result<(), String> {
    atomic_write(
        path,
        toml::to_string(value)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )
}
/// `system-information` is the public name of the About page.
pub fn page_alias(page: &str) -> &str {
    if page == "system-information" {
        "about"
    } else {
        page
    }
}
fn load(path: &std::path::Path) -> Result<Option<Value>, String> {
    match fs::read_to_string(path) {
        Ok(s) => toml::from_str(&s)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Hyprland reads `$XDG_CONFIG_HOME/hypr`; relative XDG values are ignored.
fn hypr_config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|p| p.join(".config"))
        })
        .unwrap_or_default()
        .join("hypr")
}

/// Desktop Exec may wrap the GUI with env and escape literal percent signs.
fn settings_executable(commandline: &str) -> Option<PathBuf> {
    gio::glib::shell_parse_argv(commandline)
        .ok()?
        .into_iter()
        .map(|arg| PathBuf::from(arg.to_string_lossy().replace("%%", "%")))
        .find(|arg| arg.file_name().is_some_and(|name| name == "remya_settings"))
        .and_then(gio::glib::find_program_in_path)
}

fn background_paths(roots: &Roots) -> Paths {
    let dirs = xdg::BaseDirectories::new();
    Paths {
        config: roots.system.join("background.toml"),
        accent: roots.shared.join("accent.toml"),
        media: roots.data.join("backgrounds"),
        cache: roots.cache.join("background-previews"),
        hyprpaper: hypr_config_dir().join("hyprpaper.conf"),
        units: dirs
            .get_config_home()
            .unwrap_or_default()
            .join("systemd/user"),
        home: std::env::var_os("HOME").map(PathBuf::from),
    }
}

pub struct State {
    pub catalog: Value,
    pub appearance: DesktopTheme,
    pub date: Value,
    pub hostname: HostnameManager,
    pub account: AccountInformation,
    roots: Roots,
    saved: Value,
    pub theme_error: Option<String>,
    pub date_error: Option<String>,
    date_reconcile_error: Option<String>,
    pub display: DisplayManager<Hyprctl>,
    pub night_light: NightLight<RealSunset>,
    fonts: FontManager<RealFontconfig>,
    pub default_apps: DefaultApps<default_apps::RealDesktop>,
    pub startup: Startup<startup::RealSystemd>,
    pub input: Input<RealHypr>,
    pub desktop: Input<RealHypr>,
    pub themes: ThemePacks,
    pub text_size: TextSize,
    pub language: Language<language::RealSystem>,
    pub appimages: applications::appimages::AppImages,
    pub network: NetworkManager,
    pub bluetooth: remya_bluetooth::Bluetooth,
    pub proxy: remya_network::proxy::Proxy,
    pub cameras: remya_camera::Cameras<remya_camera::native::Native>,
    pub sound: Sound<RealPulse>,
    pub power: remya_power::Power,
    pub updates: Updates,
    pub uninstalling: bool,
    pub storage: remya_storage::Storage,
    pub printers: Printers<RealCups>,
    pub auth_error: Option<String>,
    privileged: Option<Arc<Mutex<Session>>>,
    gui: Option<Child>,
    auth_attempted: bool,
    pub restart_suggested: bool,
    pub navigation: String,
    pub requests: crate::requests::Requests,
}
impl State {
    pub fn new(roots: Roots) -> Self {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../assets/catalog.json")).expect("catalog");
        let requests = crate::requests::Requests::new(
            &roots,
            &catalog,
            BackgroundManager::new(RealDesktop, background_paths(&roots)),
        );
        Self {
            catalog,
            requests,
            appearance: DesktopTheme::new(roots.system.join("appearance.toml")),
            date: json!({}),
            hostname: HostnameManager::new(roots.system.join("hostname.toml"), atomic_write),
            account: AccountInformation::new(roots.system.join("avatar.png")),
            display: DisplayManager::new(
                Hyprctl,
                hypr_config_dir(),
                roots.system.join("display.toml"),
            ),
            night_light: NightLight::new(
                RealSunset,
                hypr_config_dir().join("hyprsunset.conf"),
                roots.system.join("night-light.toml"),
            ),
            fonts: FontManager::new(
                RealFontconfig,
                fonts::user_font_directory().unwrap_or_default(),
            ),
            default_apps: DefaultApps::new(
                default_apps::RealDesktop,
                roots.system.join("default-apps.toml"),
            ),
            startup: Startup::new(
                startup::RealSystemd,
                startup::Directories::detect(),
                roots.system.join("startup.toml"),
            ),
            input: Input::new(
                &input::INPUT,
                RealHypr,
                hypr_config_dir(),
                roots.system.join("input.toml"),
            ),
            desktop: Input::new(
                &input::DESKTOP,
                RealHypr,
                hypr_config_dir(),
                roots.system.join("desktop.toml"),
            ),
            themes: ThemePacks::new(roots.system.join("themes.toml")),
            text_size: TextSize::new(roots.system.join("text-size.toml")),
            language: Language::new(language::RealSystem, roots.system.join("language.toml")),
            bluetooth: remya_bluetooth::Bluetooth::new(),
            proxy: remya_network::proxy::Proxy::new(),
            cameras: remya_camera::Cameras::new(
                remya_camera::native::Native,
                roots.system.join("cameras.toml"),
            ),
            sound: Sound::new(RealPulse),
            power: remya_power::Power::new(
                roots.system.join("power.json"),
                hypr_config_dir().join("hypridle.conf"),
                roots.state.join("power.sqlite3"),
            ),
            updates: Updates::new(roots.system.join("updates.json"), atomic_write),
            uninstalling: false,
            storage: remya_storage::Storage::real(roots.system.join("cleanup.toml"))
                .expect("absolute HOME"),
            network: NetworkManager::real(roots.system.join("network.toml")),
            printers: Printers::new(RealCups),
            appimages: applications::appimages::AppImages::real(
                roots.system.join("appimages.toml"),
            )
            .expect("absolute HOME"),
            saved: Value::Null,
            theme_error: None,
            date_error: None,
            date_reconcile_error: None,
            auth_error: None,
            privileged: None,
            gui: None,
            auth_attempted: false,
            restart_suggested: false,
            navigation: "home".into(),
            roots,
        }
    }
    fn date_file(&self) -> PathBuf {
        self.roots.system.join("date-time.toml")
    }
    pub fn refresh(&mut self) {
        self.appearance.refresh();
        self.theme_error = self.refresh_theme().err();
        self.date_error = self.refresh_date().err();
        let _ = self.hostname.refresh();
        let _ = self.default_apps.refresh();
        let _ = self.startup.refresh();
        let _ = self.input.refresh();
        let _ = self.desktop.refresh();
        let _ = self.themes.refresh();
        let _ = self.text_size.refresh();
        let _ = self.language.refresh();
        // Failures stay in the manager's state for every reader.
        let _ = self.network.refresh();
        // A detection failure is retained by the manager and reported in its state.
        let _ = self.display.refresh();
        // Failures stay in the manager's state for every reader.
        let _ = self.night_light.refresh();
        let _ = self.requests.background.lock().unwrap().refresh();
        let _ = self.sound.refresh();
        let _ = self.power.refresh();
        let _ = self.cameras.refresh();
    }
    fn refresh_theme(&mut self) -> Result<(), String> {
        self.requests
            .theme
            .lock()
            .unwrap()
            .refresh_theme(self.appearance.system().mode)
    }
    pub fn theme_state(&self) -> Value {
        self.requests.theme.lock().unwrap().value.clone()
    }
    pub fn background_state(&self) -> Value {
        self.requests.background.lock().unwrap().state()
    }
    pub fn accent_state(&self) -> Value {
        self.requests.background.lock().unwrap().accent_state()
    }
    fn refresh_date(&mut self) -> Result<clock::DateTimeState, String> {
        let observed = clock::read_date_time()?;
        let actual = prefs(&observed);
        let file = self.date_file();
        let loaded = load(&file)?;
        let mut saved = actual.clone();
        if let Some(value) = loaded.as_ref() {
            if value["version"] != 1
                || !value.is_object()
                || value
                    .as_object()
                    .unwrap()
                    .keys()
                    .any(|k| !["version", "timezone", "ntp", "time_servers"].contains(&k.as_str()))
            {
                return Err("Invalid date/time configuration".into());
            }
            for (k, v) in value.as_object().unwrap() {
                if k != "version" {
                    saved[k] = v.clone();
                }
            }
        }
        let zone = saved["timezone"].as_str().ok_or("Invalid saved timezone")?;
        if !clock::list_timezones()?.iter().any(|z| z.id == zone)
            || !saved["ntp"].is_boolean()
            || saved["time_servers"]
                .as_array()
                .is_none_or(|v| v.iter().any(|s| s.as_str().is_none()))
        {
            return Err("Invalid saved date/time preferences".into());
        }
        self.saved = saved;
        self.set_date(&observed)?;
        Ok(observed)
    }
    fn set_date(&mut self, state: &clock::DateTimeState) -> Result<(), String> {
        let actual = prefs(state);
        let mut map = serde_json::to_value(state).map_err(|e| e.to_string())?;
        map["unix_micros"] = json!(state.unix_micros.to_string());
        map["saved_timezone"] = self.saved["timezone"].clone();
        map["saved"] = self.saved.clone();
        map["conflict"] = json!(actual != self.saved);
        map["restart_suggested"] = json!(self.restart_suggested);
        self.date = map;
        Ok(())
    }
    fn save_date(&mut self, state: clock::DateTimeState, keys: &[&str]) -> Result<Value, String> {
        let values = prefs(&state);
        let mut next = self.saved.clone();
        for key in keys {
            next[*key] = values[*key].clone();
        }
        let mut file = next.clone();
        file["version"] = json!(1);
        write(&self.date_file(), &file)?;
        self.saved = next;
        self.date_error = None;
        self.date_reconcile_error = None;
        self.set_date(&state)?;
        Ok(self.date_state())
    }
    pub fn begin_authorization(&mut self) -> bool {
        if self.auth_attempted {
            return false;
        }
        self.auth_attempted = true;
        true
    }
    pub fn finish_authorization(&mut self, result: Result<Session, String>) {
        match result {
            Ok(session) => {
                self.privileged = Some(Arc::new(Mutex::new(session)));
                self.auth_error = None;
                self.date_error = None;
            }
            Err(error) => self.auth_error = Some(error),
        }
    }
    pub fn prepare_uninstall(
        &mut self,
        value: &str,
    ) -> Result<impl FnOnce() -> Result<Value, String> + Send + use<>, String> {
        if self.uninstalling {
            return Err("Busy:An application uninstall is already running".into());
        }
        let control = self
            .controls()
            .into_iter()
            .find(|control| control["id"] == applications::UNINSTALL)
            .ok_or_else(|| invalid("Unknown setting"))?;
        if control["availability"] != "available" {
            return Err(format!("Unavailable:{}", control["reason"]));
        }
        let removal: applications::Removal = serde_json::from_str(value)
            .map_err(|e| invalid(&format!("Invalid uninstall request: {e}")))?;
        let session = if applications::needs_authorization(&removal.id) {
            if self.updates.busy() {
                return Err("Busy:Wait for the system update operation to finish".into());
            }
            Some(
                self.privileged
                    .as_ref()
                    .ok_or_else(|| {
                        self.auth_error
                            .clone()
                            .unwrap_or("Open Settings and authorize system changes first".into())
                    })?
                    .clone(),
            )
        } else {
            None
        };
        self.uninstalling = true;
        Ok(move || match session {
            Some(shared) => {
                let response = json!({"removed":removal.id});
                shared
                    .try_lock()
                    .map_err(|_| "Busy:Another authorized operation is running")?
                    .call::<()>(&Request::Uninstall { removal })?;
                Ok(response)
            }
            None => applications::uninstall(&removal, false),
        })
    }

    fn request<T: serde::de::DeserializeOwned>(&mut self, request: Request) -> Result<T, String> {
        self.with_privileged(|session| session.call(&request))
    }

    fn with_privileged<T>(
        &mut self,
        run: impl FnOnce(&mut Session) -> Result<T, String>,
    ) -> Result<T, String> {
        if self.updates.busy() {
            return Err("Busy:Wait for the system update operation to finish".into());
        }
        let shared = self
            .privileged
            .as_ref()
            .ok_or_else(|| {
                self.auth_error
                    .clone()
                    .unwrap_or("Open Settings and authorize system changes first".into())
            })?
            .clone();
        let mut session = shared
            .try_lock()
            .map_err(|_| "Busy:Another authorized operation is running")?;
        let result = if session.is_alive() {
            run(&mut session)
        } else {
            Err(STOPPED.into())
        };
        if !session.is_alive() {
            self.privileged = None;
            self.auth_error = Some(STOPPED.into());
        }
        result
    }
    fn privileged(&mut self, request: Request) -> Result<clock::DateTimeState, String> {
        self.request(request)
    }
    pub fn hostname_state(&self) -> Value {
        let mut value = self.hostname.state();
        value["authorized"] = json!(self.privileged.is_some());
        value["authorizing"] =
            json!(self.auth_attempted && self.privileged.is_none() && self.auth_error.is_none());
        value
    }
    fn rename_hostname(&mut self, name: &str, expected: String) -> Result<Value, String> {
        let result = self.request(Request::Hostname {
            expected_static: expected,
            hostname: name.into(),
        });
        self.hostname.finish(name, result)?;
        Ok(self.hostname_state())
    }
    pub fn date_state(&self) -> Value {
        let mut date = self.date.clone();
        date["authorized"] = json!(self.privileged.is_some());
        date["authorizing"] =
            json!(self.auth_attempted && self.privileged.is_none() && self.auth_error.is_none());
        date["error"] = json!(
            self.date_error
                .as_ref()
                .or(self.date_reconcile_error.as_ref())
                .or(self.auth_error.as_ref())
        );
        date
    }
    pub fn configuration(&self) -> Value {
        json!({"appearance": self.appearance.state(),"date-time":self.date_state(),"display":self.display.state(),"night-light":self.night_light.state(),"hostname":self.hostname_state(),"background":self.background_state(),"default-apps":self.default_apps.state(),"startup":self.startup.state(),"input":self.input.state(),"language":self.language.state(),"desktop":self.desktop.state(),"themes":self.themes.state(),"text-size":self.text_size.state(),"network":self.network.state(),"sound":self.sound.state(),"power":self.power.state(),"cameras":self.cameras.state()})
    }
    pub fn controls(&self) -> Vec<&Value> {
        self.catalog["pages"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|p| p["sections"].as_array().unwrap())
            .flat_map(|s| s["controls"].as_array().unwrap())
            .collect()
    }
    pub fn execute(&mut self, method: &str, args: &[String]) -> Result<Value, String> {
        match method {
            "PreviewThemeBackup" => self
                .requests
                .theme
                .lock()
                .unwrap()
                .preview_theme_backup(&args[0]),
            "Replace" => Err(invalid("Replace requires an application setting id")),
            "Get" => self.get(&args[0]),
            "Set" => self.set(&args[0], &args[1]),
            "List" => {
                let mut controls = self.controls().into_iter().map(|c| json!({"id":c["id"],"title":c["title"],"availability":c["availability"],"reason":c["reason"]})).collect::<Vec<_>>();
                controls.extend(self.requests.apps.lock().unwrap().controls());
                let start = args[0]
                    .parse::<usize>()
                    .map_err(|_| invalid("Invalid list cursor"))?;
                if start > controls.len() {
                    return Err(invalid("Invalid list cursor"));
                }
                let end = (start + 32).min(controls.len());
                Ok(
                    json!({"api_version":1,"next_cursor":if end<controls.len(){Some(end.to_string())}else{None},"controls":controls[start..end],"apps":self.requests.apps.lock().unwrap().list()}),
                )
            }
            "Search" => {
                let apps = self.requests.apps.lock().unwrap().search(&args[0]);
                Ok(search::ranked(&self.catalog, &args[0], apps))
            }
            "Open" => {
                let page = &args[0];
                if page == "repository" {
                    open_repository_url()?;
                } else {
                    if !["home", "about", "licenses"].contains(&page.as_str())
                        && !self.catalog["pages"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|p| p["id"] == page_alias(page))
                    {
                        return Err(invalid("Unknown page"));
                    }
                    self.navigation = page.clone();
                    self.open_gui()?;
                    self.ensure_idle();
                }
                Ok(json!({"opened":page}))
            }
            "Manage" => self.manage(&args[0]),
            "Resolve" => self.resolve(&args[0], &args[1]),
            "Reload" => {
                self.refresh();
                if let Some(error) = &self.theme_error {
                    return Err(error.clone());
                }
                Ok(
                    json!({"theme":self.theme_state(),"system":self.appearance.system(),"configuration":self.configuration()}),
                )
            }
            "Restart" => {
                self.request::<()>(Request::Restart {})?;
                Ok(json!({"restarting":true}))
            }
            "Close" => {
                let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
                    .map_err(|e| e.to_string())?;
                let owned = bus
                    .call_sync(
                        Some("org.freedesktop.DBus"),
                        "/org/freedesktop/DBus",
                        "org.freedesktop.DBus",
                        "NameHasOwner",
                        Some(&("top.remya.settings",).to_variant()),
                        None,
                        gio::DBusCallFlags::NONE,
                        5000,
                        gio::Cancellable::NONE,
                    )
                    .map_err(|e| e.to_string())?
                    .get::<(bool,)>()
                    == Some((true,));
                if owned {
                    bus.call_sync(
                        Some("top.remya.settings"),
                        "/top/remya/settings",
                        "org.gtk.Actions",
                        "Activate",
                        Some(
                            &(
                                "close",
                                Vec::<Variant>::new(),
                                std::collections::HashMap::<String, Variant>::new(),
                            )
                                .to_variant(),
                        ),
                        None,
                        gio::DBusCallFlags::NONE,
                        5000,
                        gio::Cancellable::NONE,
                    )
                    .map_err(|e| e.to_string())?;
                }
                Ok(json!({"closed":true}))
            }
            "Quit" if self.uninstalling => Err("Busy:Wait for the application uninstall to finish".into()),
            "Quit" if self.updates.busy() => Err("Busy:An update operation is running; wait for it to finish before quitting the service".into()),
            "Quit" if self.storage.busy() => Err("Busy:A storage operation is running; wait for it to finish before quitting the service".into()),
            "Quit" => Ok(json!({"quitting":true})),
            _ => Err(invalid("Unknown method")),
        }
    }
    pub fn ensure_idle(&self) {
        if !self.roots.system.join("power.json").exists() {
            return;
        }
        if let Err(error) = self.power.ensure_idle() {
            eprintln!("hypridle startup: {error}");
        }
    }

    pub fn account_information(&self) -> Result<Value, String> {
        let google = self.requests.google_account.avatar();
        let mut value = match google.path.as_deref().filter(|path| path.is_file()) {
            Some(path) => self.account.read_using(path)?,
            None => self.account.read()?,
        };
        value["google_avatar_sync"] = google.enabled.into();
        value["google_avatar_error"] = google.error.into();
        Ok(value)
    }

    pub fn reap_gui(&mut self) {
        if self
            .gui
            .as_mut()
            .and_then(|p| p.try_wait().ok())
            .flatten()
            .is_some()
        {
            self.bluetooth.cleanup();
            if self.input.is_recording() {
                // A closed or crashed recorder must not leave compositor shortcuts suspended.
                let _ = self.input.stop_recording();
            }
            self.gui = None;
        }
    }
    pub fn reap_authorization(&mut self) -> bool {
        let dead = self.privileged.as_ref().is_some_and(|shared| {
            shared
                .try_lock()
                .is_ok_and(|mut session| !session.is_alive())
        });
        if dead {
            self.privileged = None;
            self.auth_error = Some(STOPPED.into());
        }
        dead
    }
    pub fn shutdown(&mut self) {
        self.power.shutdown();
        if let Some(mut gui) = self.gui.take() {
            let _ = gui.kill();
            let _ = gui.wait();
        }
        self.privileged = None;
        self.updates.shutdown();
        self.appimages.shutdown();
        self.bluetooth.cleanup();
        // Never leave an unconfirmed display change behind when the service stops.
        let _ = self.display.revert_pending();
    }
    pub fn open_gui(&mut self) -> Result<(), String> {
        if self
            .gui
            .as_mut()
            .and_then(|p| p.try_wait().ok())
            .flatten()
            .is_some()
        {
            self.gui = None;
        }
        if self.gui.is_none() {
            self.reap_authorization();
            if self.privileged.is_none() && self.auth_error.is_some() {
                self.auth_attempted = false;
                self.auth_error = None;
            }
            let binary = gio::DesktopAppInfo::new("top.remya.settings.desktop")
                .and_then(|app| app.commandline())
                .and_then(|command| settings_executable(&command.to_string_lossy()))
                .or_else(|| gio::glib::find_program_in_path("remya_settings"))
                .ok_or("Unavailable:Remy'a Settings is not installed")?;
            self.gui = Some(
                Command::new(binary)
                    .args(["--gui", &self.navigation])
                    .spawn()
                    .map_err(|e| e.to_string())?,
            );
        }
        Ok(())
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(mut gui) = self.gui.take() {
            let _ = gui.kill();
            let _ = gui.wait();
        }
    }
}

const MAX_REAPED_CHILDREN: usize = 16;

/// Bounded nonblocking reaper for short-lived fire-and-forget subprocesses.
struct ChildReaper {
    children: Vec<Child>,
    running: bool,
    capacity: usize,
}

impl ChildReaper {
    const fn new(capacity: usize) -> Self {
        Self {
            children: Vec::new(),
            running: false,
            capacity,
        }
    }

    fn reap_finished(&mut self) -> usize {
        self.children
            .retain_mut(|child| matches!(child.try_wait(), Ok(None)));
        self.children.len()
    }

    fn spawn(reaper: &'static Mutex<Self>, command: &mut Command) -> Result<(), String> {
        let mut state = reaper.lock().unwrap_or_else(|e| e.into_inner());
        if state.reap_finished() >= state.capacity {
            return Err("Busy:Too many open requests in progress".into());
        }
        let child = command.spawn().map_err(|e| e.to_string())?;
        state.children.push(child);
        if !state.running {
            state.running = true;
            std::thread::spawn(move || Self::reap_loop(reaper));
        }
        Ok(())
    }

    fn reap_loop(reaper: &'static Mutex<Self>) {
        let mut delay = std::time::Duration::from_millis(50);
        loop {
            std::thread::sleep(delay);
            let mut state = reaper.lock().unwrap_or_else(|e| e.into_inner());
            if state.reap_finished() == 0 {
                state.running = false;
                return;
            }
            delay = (delay * 2).min(std::time::Duration::from_millis(500));
        }
    }

    #[cfg(test)]
    fn kill_all(&mut self) {
        for child in &mut self.children {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.children.clear();
    }
}

fn open_repository_url() -> Result<(), String> {
    static REAPER: std::sync::OnceLock<Mutex<ChildReaper>> = std::sync::OnceLock::new();
    let reaper = REAPER.get_or_init(|| Mutex::new(ChildReaper::new(MAX_REAPED_CHILDREN)));
    let mut command = Command::new("xdg-open");
    command
        .arg("https://github.com/remyhuang03/remya-settings")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    ChildReaper::spawn(reaper, &mut command)
}

#[cfg(test)]
mod tests;
