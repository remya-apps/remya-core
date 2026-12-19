//! Ambient light sources. Every source reports an equivalent illuminance in lux.
pub mod camera;
pub mod daylight;
pub mod sensor;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Sensor,
    Daylight,
    Camera,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Availability {
    pub available: bool,
    pub reason: String,
}
