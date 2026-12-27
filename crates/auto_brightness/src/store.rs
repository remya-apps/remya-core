use std::{collections::BTreeMap, fs, io::ErrorKind, ops::RangeInclusive, path::Path};

use serde::{Deserialize, Serialize};

use crate::{Source, curve::Curve};

pub const INTERVALS: RangeInclusive<u32> = 1..=120; // Minutes.

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    pub interval: u32,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub displays: BTreeMap<String, DisplayConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            source: None,
            interval: 5,
            displays: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DisplayConfig {
    #[serde(skip_serializing_if = "is_false")]
    pub disabled: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub curves: BTreeMap<Source, Curve>,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl Config {
    pub fn load(path: &Path) -> Result<Option<Self>, String> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let config: Self = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        config.validate()?;
        Ok(Some(config))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        remya_display::atomic_write(path, text.as_bytes())
    }

    fn validate(&self) -> Result<(), String> {
        if !INTERVALS.contains(&self.interval) {
            return Err("Invalid automatic brightness interval".into());
        }
        if self
            .displays
            .values()
            .any(|display| display.curves.values().any(|curve| !curve.valid()))
        {
            return Err("Invalid automatic brightness curve".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("brightness.toml");
        assert_eq!(Config::load(&path).unwrap(), None);
        let config = Config {
            enabled: true,
            displays: BTreeMap::from([(
                "display.1".into(),
                DisplayConfig {
                    curves: BTreeMap::from([
                        (Source::Sensor, Curve::anchored(39., 50.)),
                        (Source::Camera, Curve::anchored(16., 25.)),
                        (Source::Daylight, Curve::anchored(134., 60.)),
                    ]),
                    ..Default::default()
                },
            )]),
            ..Default::default()
        };
        config.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), Some(config));
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("source ="));
        assert!(!text.contains("disabled ="));
    }

    #[test]
    fn validates_config() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("brightness.toml");
        fs::write(&path, "").unwrap();
        assert_eq!(Config::load(&path).unwrap(), Some(Config::default()));
        for invalid in [
            "interval = 0",
            "interval = 121",
            "unknown = true",
            "[displays.screen.curves.sensor]\nanchor = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]\nlearned = [8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0]",
        ] {
            fs::write(&path, invalid).unwrap();
            assert!(Config::load(&path).is_err());
        }
    }
}
