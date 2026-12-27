mod displays;

use crate::{signal, state::State};
use displays::Connected;
use gio::glib;
use remya_auto_brightness::{
    Source,
    policy::{Action, Backend, Controller, OutputState},
    source::{Availability, camera, daylight, sensor},
    store::{Config, INTERVALS},
};
use remya_display::software_dimming;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const TOPIC: &str = "auto-brightness";
const SOURCES: [Source; 3] = [Source::Sensor, Source::Daylight, Source::Camera];
const DAYLIGHT_INTERVAL: Duration = Duration::from_secs(300);
const SENSOR_UNAVAILABLE: &str = "The light sensor is unavailable";

pub enum Event {
    Set {
        key: String,
        value: String,
        reply: mpsc::Sender<Result<Value, String>>,
    },
    Manual {
        output: String,
        percent: u32,
    },
    Gamma {
        output: String,
        percent: u32,
    },
    Backlight,
    Outputs,
    Windows,
    Power,
    Lid(bool),
    Screen(bool),
    Sleep(bool),
    Light(Option<f64>),
    Measured(Result<f64, camera::MeasureError>),
    Refresh,
}

struct Pending {
    receiver: mpsc::Receiver<Event>,
    config: PathBuf,
    recovery: PathBuf,
}

#[derive(Default)]
struct CameraStatus {
    running: bool,
    stopping: bool,
}

type CameraWorker = Arc<(Mutex<CameraStatus>, Condvar)>;

#[derive(Clone)]
pub struct AutoBrightness {
    sender: mpsc::Sender<Event>,
    published: Arc<Mutex<Value>>,
    pending: Arc<Mutex<Option<Pending>>>,
    camera: CameraWorker,
}

impl AutoBrightness {
    pub fn new(config: PathBuf, recovery: PathBuf) -> Self {
        let (sender, receiver) = mpsc::channel();
        let published = json!({
            "enabled":false,"source":null,"sources":SOURCES.map(|id| json!({"id":id,"available":false,"reason":""})),
            "interval":5,"level":null,"read_at":null,"paused":null,"error":null,"outputs":[]
        });
        Self {
            sender,
            published: Arc::new(Mutex::new(published)),
            pending: Arc::new(Mutex::new(Some(Pending {
                receiver,
                config,
                recovery,
            }))),
            camera: Arc::default(),
        }
    }

    pub fn start(
        &self,
        state: Arc<Mutex<State>>,
        bus: gio::DBusConnection,
        software_dimming: Arc<Mutex<software_dimming::SoftwareDimming>>,
    ) {
        let Some(pending) = self.pending.lock().unwrap().take() else {
            return;
        };
        let handle = self.clone();
        thread::spawn(move || Engine::new(handle, pending, state, bus, software_dimming).run());
    }

    pub fn send(&self, event: Event) {
        let _ = self.sender.send(event);
    }

    pub fn get(&self) -> Value {
        let value = self.published.lock().unwrap().clone();
        self.send(Event::Refresh);
        value
    }

    pub fn set(&self, key: &str, value: &str) -> Result<Value, String> {
        let (reply, result) = mpsc::channel();
        self.send(Event::Set {
            key: key.into(),
            value: value.into(),
            reply,
        });
        result
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| "Automatic brightness did not respond".to_owned())?
    }

    pub fn shutdown(&self) {
        let (status, restored) = &*self.camera;
        let mut status = status.lock().unwrap();
        status.stopping = true;
        let _ =
            restored.wait_timeout_while(status, Duration::from_secs(3), |status| status.running);
    }
}

fn availability() -> [Availability; 3] {
    [
        sensor::availability(),
        daylight::availability(),
        camera::availability(),
    ]
}

fn effective(config: &Config, sources: &[Availability; 3]) -> Option<Source> {
    config.source.or_else(|| {
        SOURCES[..2]
            .iter()
            .copied()
            .find(|source| sources[*source as usize].available)
    })
}

fn unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn percent(value: &Value) -> Option<u32> {
    value["percent"]
        .as_u64()
        .and_then(|value| u32::try_from(value).ok())
}

struct Engine {
    handle: AutoBrightness,
    pending: Pending,
    state: Arc<Mutex<State>>,
    bus: gio::DBusConnection,
    software_dimming: Arc<Mutex<software_dimming::SoftwareDimming>>,
    started: Instant,
    controller: Controller,
    sources: [Availability; 3],
    source: Option<Source>,
    sensor: Arc<Mutex<Option<sensor::Sensor>>>,
    sensor_requested: bool,
    connected: BTreeMap<String, Connected>,
    managed: BTreeSet<String>,
    lid: bool,
    screen: Option<bool>,
    sleep: bool,
    paused: Option<&'static str>,
    sample_at: Option<Duration>,
    measuring: bool,
    accept_measurement: bool,
    read_at: Option<i64>,
    error: Option<String>,
    config_error: Option<String>,
}

impl Engine {
    fn new(
        handle: AutoBrightness,
        pending: Pending,
        state: Arc<Mutex<State>>,
        bus: gio::DBusConnection,
        software_dimming: Arc<Mutex<software_dimming::SoftwareDimming>>,
    ) -> Self {
        camera::recover(&pending.recovery);
        let (config, config_error) = match Config::load(&pending.config) {
            Ok(config) => (config.unwrap_or_default(), None),
            Err(error) => (Config::default(), Some(error)),
        };
        let sources = availability();
        let source = effective(&config, &sources);
        let controller = Controller::new(config, source.unwrap_or(Source::Daylight));
        Self {
            handle,
            pending,
            state,
            bus,
            software_dimming,
            controller,
            sources,
            source,
            started: Instant::now(),
            sensor: Arc::default(),
            sensor_requested: false,
            connected: BTreeMap::new(),
            managed: BTreeSet::new(),
            lid: false,
            screen: None,
            sleep: false,
            paused: None,
            sample_at: Some(Duration::ZERO),
            measuring: false,
            accept_measurement: false,
            read_at: None,
            error: None,
            config_error,
        }
    }

    fn enabled(&self) -> bool {
        self.controller.config().enabled
    }

    fn available(&self) -> bool {
        self.source
            .is_some_and(|source| self.sources[source as usize].available)
    }

    fn now(&self) -> Duration {
        self.started.elapsed()
    }

    fn active(&self) -> bool {
        self.enabled()
            && self.paused.is_none()
            && self.available()
            && !(self.source == Some(Source::Sensor)
                && self.error.as_deref() == Some(SENSOR_UNAVAILABLE))
    }

    fn deadline(&self) -> Option<Duration> {
        if !self.active() {
            return None;
        }
        self.controller
            .next_deadline(self.now())
            .into_iter()
            .chain(self.sample_at.filter(|_| {
                self.source == Some(Source::Daylight)
                    || (self.source == Some(Source::Camera) && !self.measuring)
            }))
            .min()
    }

    fn run(mut self) {
        self.refresh_displays();
        self.sync_source();
        self.publish();
        loop {
            let event = if let Some(deadline) = self.deadline() {
                match self
                    .pending
                    .receiver
                    .recv_timeout(deadline.saturating_sub(self.now()))
                {
                    Ok(event) => Some(event),
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            } else {
                match self.pending.receiver.recv() {
                    Ok(event) => Some(event),
                    Err(_) => break,
                }
            };
            let mut event = event;
            let mut refresh = false;
            loop {
                let next = event
                    .take()
                    .or_else(|| self.pending.receiver.try_recv().ok());
                let Some(next) = next else {
                    if refresh {
                        self.refresh_displays();
                        refresh = false;
                        continue;
                    }
                    break;
                };
                match next {
                    Event::Windows if !self.controller.has_holds() => continue,
                    Event::Power if !self.enabled() => continue,
                    Event::Outputs | Event::Windows | Event::Power => {
                        refresh = true;
                        continue;
                    }
                    _ => {}
                }
                if refresh {
                    self.refresh_displays();
                    self.publish();
                    refresh = false;
                }
                self.event(next);
                self.save(false);
                self.publish();
            }
            if self.active() {
                if self.sample_at.is_some_and(|at| at <= self.now()) {
                    self.sample();
                }
                for action in self.controller.poll(self.now()) {
                    self.action(action);
                }
            }
            self.save(false);
            self.publish();
        }
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Set { key, value, reply } => {
                let result = self.set(&key, &value);
                if result.is_ok() {
                    self.save(true);
                }
                self.publish();
                let _ = reply.send(result.map(|()| self.json()));
            }
            Event::Manual { output, percent } => {
                if self.enabled() {
                    self.refresh_fullscreen();
                }
                self.controller.manual(self.now(), &output, percent, true);
            }
            Event::Gamma { output, percent } => {
                if self.enabled() {
                    self.refresh_fullscreen();
                    self.controller.gamma(self.now(), &output, percent);
                }
            }
            Event::Backlight if self.enabled() => {
                let backlight = self.state.lock().unwrap().display.backlight_state();
                for value in backlight["outputs"].as_array().into_iter().flatten() {
                    if let (Some(output), Some(percent)) =
                        (value["output"].as_str(), percent(value))
                    {
                        self.controller.observed(self.now(), output, percent);
                    }
                }
            }
            Event::Backlight => {}
            Event::Lid(closed) => {
                self.lid = closed;
                self.update_pause();
            }
            Event::Screen(on) => {
                self.screen = Some(on);
                self.refresh_displays();
            }
            Event::Sleep(sleeping) => {
                self.sleep = sleeping;
                if sleeping {
                    self.update_pause();
                } else {
                    self.refresh_displays();
                }
            }
            Event::Light(level)
                if self.enabled()
                    && self.source == Some(Source::Sensor)
                    && self.paused.is_none() =>
            {
                match level {
                    Some(level) => {
                        self.sources[Source::Sensor as usize] = Availability {
                            available: true,
                            reason: String::new(),
                        };
                        self.reading(level);
                    }
                    None => {
                        self.controller.cancel_candidate();
                        self.error = Some(SENSOR_UNAVAILABLE.into());
                    }
                }
            }
            Event::Light(_) => {}
            Event::Measured(result) => {
                self.measuring = false;
                if self.active() && self.source == Some(Source::Camera) && self.accept_measurement {
                    match result {
                        Ok(level) => self.reading(level),
                        Err(error) => {
                            // Repeating this would only blink the camera light. The end of
                            // a pause samples again.
                            if matches!(error, camera::MeasureError::NoImage) {
                                self.sample_at = None;
                            }
                            self.error = Some(error.to_string());
                        }
                    }
                }
            }
            Event::Refresh => {
                self.sources = availability();
                self.sync_source();
                self.refresh_displays();
            }
            Event::Outputs | Event::Windows | Event::Power => unreachable!(),
        }
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        self.sources = availability();
        self.sync_source();
        let parse_bool = || {
            value
                .parse::<bool>()
                .map_err(|_| "InvalidArgument:Expected true or false".to_owned())
        };
        let old = self.managed_brightness();
        match key {
            "auto-brightness.enabled" => {
                let enabled = parse_bool()?;
                if enabled && !self.available() {
                    return Err(format!("Unavailable:{}", self.unavailable_reason()));
                }
                let changed = self.enabled() != enabled;
                self.controller.set_auto_enabled(enabled);
                if changed {
                    self.read_at = None;
                    self.error = None;
                    self.accept_measurement = false;
                    self.sample_at = Some(self.now());
                    if enabled {
                        self.connected.clear();
                        self.controller.displays(self.now(), vec![]);
                        self.refresh_displays();
                    } else {
                        self.state.lock().unwrap().display.forget_automatic();
                    }
                }
            }
            "auto-brightness.source" => {
                let source = match value {
                    "sensor" => Source::Sensor,
                    "daylight" => Source::Daylight,
                    "camera" => Source::Camera,
                    _ => return Err("InvalidArgument:Unknown light source".into()),
                };
                if !self.sources[source as usize].available {
                    return Err(format!(
                        "Unavailable:{}",
                        self.sources[source as usize].reason
                    ));
                }
                self.controller.configure_source(source);
            }
            "auto-brightness.interval" => {
                let interval = value
                    .parse::<u32>()
                    .ok()
                    .filter(|interval| {
                        INTERVALS.contains(interval) && interval.to_string() == value
                    })
                    .ok_or("InvalidArgument:Expected 1 to 120 minutes")?;
                self.controller.set_interval(interval);
                if self.source == Some(Source::Camera) && self.read_at.is_some() {
                    self.sample_at =
                        Some(self.now() + Duration::from_secs(u64::from(interval) * 60));
                }
            }
            "auto-brightness.reset" if value == "reset" => self.controller.reset(),
            _ if key.starts_with("auto-brightness.output:") => {
                let output = &key["auto-brightness.output:".len()..];
                let enabled = parse_bool()?;
                let connected = self
                    .connected
                    .get(output)
                    .ok_or("InvalidArgument:Unknown display output")?;
                if connected.backend.is_some() {
                    self.controller.set_enabled(output, enabled);
                } else {
                    self.controller
                        .set_display_enabled(&connected.identity, enabled);
                }
            }
            _ => {
                return Err("InvalidArgument:Unknown automatic brightness setting or value".into());
            }
        }
        self.sync_source();
        self.update_pause();
        self.sync_management(&old);
        Ok(())
    }

    fn unavailable_reason(&self) -> &str {
        self.source
            .map_or("No light source is available", |source| {
                self.sources[source as usize].reason.as_str()
            })
    }

    fn sync_source(&mut self) {
        let source = effective(self.controller.config(), &self.sources);
        if self.source != source {
            self.source = source;
            self.controller
                .set_source(source.unwrap_or(Source::Daylight));
            self.read_at = None;
            self.error = None;
            self.accept_measurement = false;
            self.sample_at = Some(self.now());
        }
        self.update_pause();
        self.sync_sensor(false);
    }

    fn sync_sensor(&mut self, reread: bool) {
        let wanted = self.enabled() && self.source == Some(Source::Sensor);
        if self.sensor_requested == wanted && !(wanted && (self.available() || reread)) {
            return;
        }
        self.sensor_requested = wanted;
        let available = self.available();
        let sensor = self.sensor.clone();
        let sender = self.handle.sender.clone();
        glib::MainContext::default().invoke(move || {
            let mut slot = sensor.lock().unwrap();
            if !wanted {
                *slot = None;
            } else if let Some(sensor) = slot.as_ref() {
                if reread {
                    let _ = sender.send(Event::Light(sensor.read().ok().flatten()));
                }
            } else if available {
                let events = sender.clone();
                match sensor::Sensor::claim(move |level| {
                    let _ = events.send(Event::Light(level));
                }) {
                    Ok(sensor) => *slot = Some(sensor),
                    Err(_) => {
                        let _ = sender.send(Event::Light(None));
                    }
                }
            }
        });
    }

    fn pause_reason(&self) -> Option<&'static str> {
        if !self.enabled() {
            return None;
        }
        if self.lid && matches!(self.source, Some(Source::Sensor | Source::Camera)) {
            Some("Paused while the lid is closed")
        } else if self.screen == Some(false) {
            Some("Paused while the screens are off")
        } else if self.sleep {
            Some("Paused during sleep")
        } else {
            None
        }
    }

    fn update_pause(&mut self) {
        let before = self.paused;
        self.paused = self.pause_reason();
        if before != self.paused {
            self.update_controller_displays();
            if self.paused.is_some() {
                self.accept_measurement = false;
                self.controller.cancel_candidate();
            } else {
                self.sample_at = Some(self.now());
                self.sync_sensor(true);
            }
        }
    }

    fn reading(&mut self, level: f64) {
        self.error = None;
        self.read_at = Some(unix_seconds());
        self.controller.reading(self.now(), level);
    }

    fn sample(&mut self) {
        match self.source {
            Some(Source::Daylight) => {
                self.sample_at = Some(self.now() + DAYLIGHT_INTERVAL);
                match daylight::Location::local() {
                    Ok(location) => self.reading(location.equivalent_lux(unix_seconds())),
                    Err(error) => self.error = Some(error),
                }
            }
            Some(Source::Camera) if !self.measuring => {
                let worker = self.handle.camera.clone();
                let (status, _) = &*worker;
                {
                    let mut status = status.lock().unwrap();
                    if status.stopping {
                        self.sample_at = None;
                        return;
                    }
                    status.running = true;
                }
                self.measuring = true;
                self.accept_measurement = true;
                self.sample_at = Some(
                    self.now()
                        + Duration::from_secs(u64::from(self.controller.config().interval) * 60),
                );
                let recovery = self.pending.recovery.clone();
                let handle = self.handle.clone();
                thread::spawn(move || {
                    let result = camera::measure(&recovery);
                    let (status, restored) = &*worker;
                    status.lock().unwrap().running = false;
                    restored.notify_all();
                    handle.send(Event::Measured(result));
                });
            }
            _ => {}
        }
    }

    fn action(&mut self, action: Action) {
        match action {
            Action::Sample => self.sample(),
            Action::ResetGamma { output } => {
                match self.software_dimming.lock().unwrap().set(&output, "100") {
                    Ok(value) if value["available"] == true => {
                        signal(&self.bus, software_dimming::TOPIC, &value)
                    }
                    Ok(value) => eprintln!("Automatic brightness gamma reset: {}", value["reason"]),
                    Err(error) => eprintln!("Automatic brightness gamma reset: {error}"),
                }
            }
            Action::Write { output, percent } => self.write(&output, percent),
        }
    }

    fn write(&mut self, output: &str, wanted: u32) {
        let ddc = self
            .connected
            .get(output)
            .and_then(|connected| connected.backend)
            == Some(Backend::Ddc);
        let started = self.started;
        let controller = &mut self.controller;
        let mut state = self.state.lock().unwrap();
        let result = (|| {
            // Monitor buttons, or a manual Set that won the lock, may have changed it.
            let value = state.display.output_brightness(output)?;
            let observed = percent(&value).ok_or_else(|| {
                value["reason"]
                    .as_str()
                    .unwrap_or("Brightness unavailable")
                    .to_owned()
            })?;
            if controller.observed(started.elapsed(), output, observed) {
                return Ok((observed, None));
            }
            let value = state.display.set_automatic_brightness(output, wanted)?;
            let actual =
                percent(&value).ok_or_else(|| "Brightness readback unavailable".to_owned())?;
            Ok((actual, Some(value)))
        })();
        drop(state);
        match result {
            Ok((actual, value)) => {
                self.controller.written(self.now(), output, Ok(actual));
                if ddc && let Some(value) = value {
                    signal(&self.bus, "display-brightness", &value);
                }
            }
            Err(error) => self.controller.written(self.now(), output, Err(error)),
        }
    }

    fn save(&mut self, force: bool) {
        if self.controller.take_dirty() || force {
            self.config_error = self.controller.config().save(&self.pending.config).err();
        }
    }

    fn json(&self) -> Value {
        let enabled = self.enabled();
        let config = self.controller.config();
        let policy = self
            .controller
            .outputs()
            .into_iter()
            .map(|output| (output.output.clone(), output))
            .collect::<BTreeMap<_, _>>();
        let outputs = self
            .connected
            .iter()
            .filter(|(_, connected)| enabled || !connected.disabled)
            .map(|(name, connected)| {
                let mut output = policy.get(name).cloned().unwrap_or_else(|| OutputState {
                    output: name.clone(),
                    enabled: !config
                        .displays
                        .get(&connected.identity)
                        .is_some_and(|display| display.disabled),
                    held: false,
                    error: connected.error.clone(),
                });
                output.held &= enabled;
                output
            })
            .collect::<Vec<_>>();
        let error = self
            .config_error
            .as_deref()
            .or(self.error.as_deref())
            .or_else(|| (!self.available()).then(|| self.unavailable_reason()));
        json!({
            "enabled":enabled,
            "source": self.source,
            "sources": SOURCES.iter().zip(&self.sources).map(|(source, availability)| json!({"id":source,"available":availability.available,"reason":availability.reason})).collect::<Vec<_>>(),
            "interval":config.interval,
            "level":self.controller.level().map(f64::round),
            "read_at":self.read_at,
            "paused":self.paused,
            "error":error,
            "outputs":outputs,
        })
    }

    fn publish(&self) {
        let value = self.json();
        {
            let mut published = self.handle.published.lock().unwrap();
            if *published == value {
                return;
            }
            published.clone_from(&value);
        }
        signal(&self.bus, TOPIC, &value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_selection_preserves_explicit_choice() {
        let mut sources = std::array::from_fn(|_| Availability {
            available: true,
            reason: String::new(),
        });
        let mut config = Config::default();
        assert_eq!(effective(&config, &sources), Some(Source::Sensor));
        sources[0].available = false;
        assert_eq!(effective(&config, &sources), Some(Source::Daylight));
        sources[1].available = false;
        assert_eq!(effective(&config, &sources), None);
        config.source = Some(Source::Sensor);
        assert_eq!(effective(&config, &sources), Some(Source::Sensor));
    }
}
