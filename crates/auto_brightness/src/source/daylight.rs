use super::Availability;
use std::fs;

#[derive(Debug, PartialEq)]
pub struct Location {
    latitude: f64,
    longitude: f64,
}

impl Location {
    pub fn local() -> Result<Self, String> {
        let link = fs::read_link("/etc/localtime").map_err(|_| "Cannot determine the time zone")?;
        let (_, zone) = link
            .to_str()
            .and_then(|path| path.split_once("zoneinfo/"))
            .ok_or("Cannot determine the time zone")?;
        let zone = zone
            .strip_prefix("posix/")
            .or_else(|| zone.strip_prefix("right/"))
            .unwrap_or(zone);
        ["zone1970.tab", "zone.tab"]
            .iter()
            .filter_map(|name| fs::read_to_string(format!("/usr/share/zoneinfo/{name}")).ok())
            .find_map(|table| find(&table, zone))
            .ok_or_else(|| "The time zone has no known location".into())
    }

    pub fn elevation(&self, unix_seconds: i64) -> f64 {
        let days = unix_seconds as f64 / 86400.0;
        let t = (days + 2440587.5 - 2451545.0) / 36525.0;
        let longitude = (280.46646 + t * (36000.76983 + 0.0003032 * t)).to_radians();
        let anomaly = (357.52911 + t * (35999.05029 - 0.0001537 * t)).to_radians();
        let eccentricity = 0.016708634 - t * (0.000042037 + 0.0000001267 * t);
        let center = ((1.914602 - t * (0.004817 + 0.000014 * t)) * anomaly.sin()
            + (0.019993 - 0.000101 * t) * (2.0 * anomaly).sin()
            + 0.000289 * (3.0 * anomaly).sin())
        .to_radians();
        let omega = (125.04 - 1934.136 * t).to_radians();
        let apparent = longitude + center - (0.00569 + 0.00478 * omega.sin()).to_radians();
        let obliquity = (23.439291 - 0.0130042 * t + 0.00256 * omega.cos()).to_radians();
        let declination = (obliquity.sin() * apparent.sin()).asin();
        let y = (obliquity / 2.0).tan().powi(2);
        let equation = y * (2.0 * longitude).sin() - 2.0 * eccentricity * anomaly.sin()
            + 4.0 * eccentricity * y * anomaly.sin() * (2.0 * longitude).cos()
            - 0.5 * y * y * (4.0 * longitude).sin()
            - 1.25 * eccentricity * eccentricity * (2.0 * anomaly).sin();
        let hour = (days.rem_euclid(1.0) * 360.0 + self.longitude + equation.to_degrees() - 180.0)
            .to_radians();
        let latitude = self.latitude.to_radians();
        (latitude.sin() * declination.sin() + latitude.cos() * declination.cos() * hour.cos())
            .clamp(-1.0, 1.0)
            .asin()
            .to_degrees()
    }

    pub fn equivalent_lux(&self, unix_seconds: i64) -> f64 {
        // An assumed indoor level from the time of day, not a measurement.
        let points: [(f64, f64); 5] = [
            (-6.0, 5.0),
            (0.0, 40.0),
            (10.0, 150.0),
            (30.0, 400.0),
            (60.0, 800.0),
        ];
        let elevation = self.elevation(unix_seconds);
        if elevation <= points[0].0 {
            return points[0].1;
        }
        for pair in points.windows(2) {
            let (low, dim) = pair[0];
            let (high, bright) = pair[1];
            if elevation < high {
                let fraction = (elevation - low) / (high - low);
                return (dim.ln_1p() + fraction * (bright.ln_1p() - dim.ln_1p())).exp_m1();
            }
        }
        800.0
    }
}

fn coordinate(value: &str, degrees: usize) -> Option<f64> {
    let (sign, digits) = value.split_at_checked(1)?;
    let sign = match sign {
        "+" => 1.0,
        "-" => -1.0,
        _ => return None,
    };
    if !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (degree, rest) = digits.split_at_checked(degrees)?;
    let (minutes, seconds) = rest.split_at_checked(2)?;
    let seconds = match seconds.len() {
        0 => 0.0,
        2 => seconds.parse::<f64>().ok()?,
        _ => return None,
    };
    let minutes = minutes.parse::<f64>().ok()?;
    let degree = degree.parse::<f64>().ok()?;
    let limit = if degrees == 2 { 90.0 } else { 180.0 };
    let absolute = degree + minutes / 60.0 + seconds / 3600.0;
    (minutes < 60.0 && seconds < 60.0 && absolute <= limit).then_some(sign * absolute)
}

fn find(table: &str, zone: &str) -> Option<Location> {
    for line in table.lines().filter(|line| !line.starts_with('#')) {
        let mut fields = line.split_whitespace();
        let (Some(_), Some(coords), Some(name)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if name == zone {
            let split = coords.get(1..)?.find(['+', '-'])? + 1;
            let (lat, lon) = coords.split_at(split);
            if !matches!((lat.len(), lon.len()), (5, 6) | (7, 8)) {
                return None;
            }
            return Some(Location {
                latitude: coordinate(lat, 2)?,
                longitude: coordinate(lon, 3)?,
            });
        }
    }
    None
}

pub fn availability() -> Availability {
    match Location::local() {
        Ok(_) => Availability {
            available: true,
            reason: String::new(),
        },
        Err(reason) => Availability {
            available: false,
            reason,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zone_coordinates() {
        let table = "# Zones\nGB\t+5130-00007\tEurope/London\nCN\t+395512+1162318\tAsia/Shanghai";
        assert_eq!(
            find(table, "Europe/London"),
            Some(Location {
                latitude: 51.5,
                longitude: -7.0 / 60.0
            })
        );
        let location = find(table, "Asia/Shanghai").unwrap();
        assert!((location.latitude - 39.92).abs() < 1e-9);
        assert!((location.longitude - 116.388333333).abs() < 1e-9);
        assert!(find(table, "Unknown").is_none());
        assert!(find("GB +5130-0000700 Europe/London", "Europe/London").is_none());
    }

    #[test]
    fn solar_elevations() {
        let equinox = 1742472420;
        for (latitude, longitude, time, expected) in [
            (51.48, 0.0, equinox, 38.5),
            (0.0, 0.0, equinox, 90.0),
            (39.9, 116.4, 1750479360, 73.5),
        ] {
            let location = Location {
                latitude,
                longitude,
            };
            assert!((location.elevation(time) - expected).abs() < 0.5);
        }
        let greenwich = Location {
            latitude: 51.48,
            longitude: 0.0,
        };
        assert!(greenwich.elevation(equinox - 43200) < -6.0);
        assert!((greenwich.equivalent_lux(equinox - 43200) - 5.0).abs() < 1e-9);
    }
}
