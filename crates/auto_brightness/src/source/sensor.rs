use super::Availability;
use gio::{
    DBusConnection, SignalSubscription,
    glib::{self, Variant, variant::ToVariant},
};
use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

const NAME: &str = "net.hadess.SensorProxy";
const PATH: &str = "/net/hadess/SensorProxy";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const TIMEOUT: i32 = 3000;
type Properties = HashMap<String, Variant>;

fn bus() -> Result<DBusConnection, String> {
    gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE).map_err(|e| e.to_string())
}

fn call(
    bus: &DBusConnection,
    interface: &str,
    method: &str,
    parameters: Option<&Variant>,
) -> Result<Variant, String> {
    bus.call_sync(
        Some(NAME),
        PATH,
        interface,
        method,
        parameters,
        None,
        gio::DBusCallFlags::NONE,
        TIMEOUT,
        gio::Cancellable::NONE,
    )
    .map_err(|e| e.to_string())
}

fn properties(bus: &DBusConnection) -> Result<Properties, String> {
    call(bus, PROPERTIES, "GetAll", Some(&(NAME,).to_variant()))?
        .get::<(Properties,)>()
        .map(|(properties,)| properties)
        .ok_or_else(|| "Cannot read light sensor properties".into())
}

fn has_sensor(root: &Path) -> bool {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .any(|device| {
            device
                .file_name()
                .to_string_lossy()
                .starts_with("iio:device")
                && fs::read_dir(device.path())
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|file| {
                        let name = file.file_name();
                        let name = name.to_string_lossy();
                        (name.starts_with("in_illuminance") || name.starts_with("in_intensity"))
                            && file.path().is_file()
                    })
        })
}

pub fn availability() -> Availability {
    let found = bus().and_then(|bus| {
        call(
            &bus,
            PROPERTIES,
            "Get",
            Some(&(NAME, "HasAmbientLight").to_variant()),
        )?
        .get::<(Variant,)>()
        .and_then(|(value,)| value.get::<bool>())
        .ok_or_else(|| "Cannot read light sensor availability".into())
    });
    let reason = match found {
        Ok(true) => "",
        Err(_) if has_sensor(Path::new("/sys/bus/iio/devices")) => {
            "Install iio-sensor-proxy to use the light sensor"
        }
        _ => "No light sensor found",
    };
    Availability {
        available: reason.is_empty(),
        reason: reason.into(),
    }
}

fn equivalent_lux(level: f64, unit: &str) -> f64 {
    if unit == "vendor" {
        (level / 100.0 * 838.0_f64.ln()).exp_m1()
    } else {
        level
    }
}

#[derive(Default)]
struct Reading {
    properties: Properties,
}

impl Reading {
    fn value(&self) -> Option<f64> {
        let available = self.properties.get("HasAmbientLight")?.get::<bool>()?;
        let unit = self.properties.get("LightLevelUnit")?.str()?;
        let level = self.properties.get("LightLevel")?.get::<f64>()?;
        (available && matches!(unit, "lux" | "vendor") && level.is_finite() && level >= 0.0)
            .then(|| equivalent_lux(level, unit))
            .filter(|value| value.is_finite())
    }

    fn update(&mut self, properties: Properties) -> Option<Option<f64>> {
        let changed = ["HasAmbientLight", "LightLevel", "LightLevelUnit"]
            .iter()
            .any(|key| properties.contains_key(*key));
        self.properties.extend(properties);
        changed.then(|| self.value())
    }

    fn initial(&mut self, mut properties: Properties) -> Option<f64> {
        // Preserve signal updates received while a re-claim was in flight.
        properties.extend(std::mem::take(&mut self.properties));
        self.properties = properties;
        self.value()
    }
}

pub struct Sensor {
    bus: DBusConnection,
    subscriptions: Vec<SignalSubscription>,
    generation: Arc<AtomicU64>,
    claim_lock: Arc<Mutex<()>>,
}

impl Sensor {
    pub fn read(&self) -> Result<Option<f64>, String> {
        properties(&self.bus).map(|properties| Reading { properties }.value())
    }

    /// Call from the service main thread. Callbacks run on its GLib default main context.
    pub fn claim(changed: impl Fn(Option<f64>) + Send + Sync + 'static) -> Result<Self, String> {
        let bus = bus()?;
        let changed = Arc::new(changed);
        let reading = Arc::new(Mutex::new(Reading::default()));
        let generation = Arc::new(AtomicU64::new(1));
        let claim_lock = Arc::new(Mutex::new(()));
        let updates = bus.subscribe_to_signal(
            Some(NAME),
            Some(PROPERTIES),
            Some("PropertiesChanged"),
            Some(PATH),
            Some(NAME),
            gio::DBusSignalFlags::NONE,
            {
                let reading = reading.clone();
                let changed = changed.clone();
                move |signal| {
                    if let Some((_, properties, _)) =
                        signal.parameters.get::<(String, Properties, Vec<String>)>()
                    {
                        let value = reading.lock().unwrap().update(properties);
                        if let Some(value) = value {
                            changed(value);
                        }
                    }
                }
            },
        );
        let owner = bus.subscribe_to_signal(
            Some("org.freedesktop.DBus"),
            Some("org.freedesktop.DBus"),
            Some("NameOwnerChanged"),
            Some("/org/freedesktop/DBus"),
            Some(NAME),
            gio::DBusSignalFlags::NONE,
            {
                let bus = bus.clone();
                let reading = reading.clone();
                let changed = changed.clone();
                let generation = generation.clone();
                let claim_lock = claim_lock.clone();
                move |signal| {
                    let Some((_, old, new)) = signal.parameters.get::<(String, String, String)>()
                    else {
                        return;
                    };
                    let current = generation.fetch_add(1, Ordering::SeqCst) + 1;
                    *reading.lock().unwrap() = Reading::default();
                    if !old.is_empty() {
                        changed(None);
                    }
                    if new.is_empty() {
                        return;
                    }
                    let (bus, reading, changed, generation, claim_lock) = (
                        bus.clone(),
                        reading.clone(),
                        changed.clone(),
                        generation.clone(),
                        claim_lock.clone(),
                    );
                    std::thread::spawn(move || {
                        let result = {
                            let _lock = claim_lock.lock().unwrap();
                            if generation.load(Ordering::SeqCst) != current {
                                return;
                            }
                            call(&bus, NAME, "ClaimLight", None).and_then(|_| properties(&bus))
                        };
                        glib::idle_add_once(move || {
                            if generation.load(Ordering::SeqCst) == current {
                                let value = result.ok().and_then(|properties| {
                                    reading.lock().unwrap().initial(properties)
                                });
                                changed(value);
                            }
                        });
                    });
                }
            },
        );
        let sensor = Self {
            bus,
            subscriptions: vec![updates, owner],
            generation,
            claim_lock,
        };
        call(&sensor.bus, NAME, "ClaimLight", None)?;
        let value = reading.lock().unwrap().initial(properties(&sensor.bus)?);
        changed(value);
        Ok(sensor)
    }
}

impl Drop for Sensor {
    fn drop(&mut self) {
        self.subscriptions.clear();
        self.generation.fetch_add(1, Ordering::SeqCst);
        let _lock = self.claim_lock.lock().unwrap();
        let _ = call(&self.bus, NAME, "ReleaseLight", None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_vendor_units() {
        assert_eq!(equivalent_lux(42.0, "lux"), 42.0);
        assert_eq!(equivalent_lux(0.0, "vendor"), 0.0);
        assert!((equivalent_lux(50.0, "vendor") - (838.0_f64.sqrt() - 1.0)).abs() < 1e-9);
        assert!((equivalent_lux(100.0, "vendor") - 837.0).abs() < 1e-9);
    }

    #[test]
    fn detects_light_channels() {
        let root = tempfile::tempdir().unwrap();
        let device = root.path().join("iio:device0");
        fs::create_dir(&device).unwrap();
        fs::write(device.join("in_accel_x_raw"), "").unwrap();
        assert!(!has_sensor(root.path()));
        for channel in ["in_illuminance_input", "in_intensity_raw"] {
            let file = device.join(channel);
            fs::write(&file, "").unwrap();
            assert!(has_sensor(root.path()));
            fs::remove_file(file).unwrap();
        }
    }

    #[test]
    fn preserves_sensor_loss_during_reclaim() {
        let mut reading = Reading::default();
        let properties = Properties::from([
            ("HasAmbientLight".into(), true.to_variant()),
            ("LightLevelUnit".into(), "lux".to_variant()),
            ("LightLevel".into(), 30.0_f64.to_variant()),
        ]);
        assert_eq!(reading.initial(properties.clone()), Some(30.0));
        assert_eq!(
            reading.update(Properties::from([(
                "LightLevel".into(),
                50.0_f64.to_variant()
            ),])),
            Some(Some(50.0))
        );
        let mut reading = Reading::default();
        assert_eq!(
            reading.update(Properties::from([(
                "HasAmbientLight".into(),
                false.to_variant()
            ),])),
            Some(None)
        );
        assert_eq!(reading.initial(properties), None);
    }

    #[test]
    fn updates_units_and_rejects_invalid_readings() {
        let mut reading = Reading::default();
        assert_eq!(
            reading.initial(Properties::from([
                ("HasAmbientLight".into(), true.to_variant()),
                ("LightLevelUnit".into(), "lux".to_variant()),
                ("LightLevel".into(), 50.0_f64.to_variant()),
            ])),
            Some(50.0)
        );
        assert_eq!(
            reading.update(Properties::from([(
                "LightLevelUnit".into(),
                "vendor".to_variant()
            )])),
            Some(Some(equivalent_lux(50.0, "vendor")))
        );
        assert_eq!(
            reading.update(Properties::from([(
                "LightLevel".into(),
                f64::NAN.to_variant()
            )])),
            Some(None)
        );
    }
}
