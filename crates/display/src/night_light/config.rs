//! The `hyprsunset.conf` shapes this feature reads and writes.
use super::{DEFAULT_KELVIN, MAX_KELVIN, MIN_KELVIN, Prefs};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Config {
    pub(super) prefs: Prefs,
    pub(super) max_gamma: Option<u32>,
}

/// Normalizes to `HH:MM`; hyprsunset itself accepts sloppier values.
pub(super) fn parse_time(text: &str) -> Option<String> {
    let (hour, minute) = text.split_once(':')?;
    let hour = hour.parse::<u32>().ok().filter(|h| *h < 24)?;
    let minute = minute.parse::<u32>().ok().filter(|m| *m < 60)?;
    Some(format!("{hour:02}:{minute:02}"))
}

pub(super) fn valid_kelvin(kelvin: u32) -> bool {
    (MIN_KELVIN..=MAX_KELVIN).contains(&kelvin)
}

#[derive(Debug, PartialEq)]
struct Profile {
    time: String,
    temperature: u32,
    identity: bool,
}

/// Accepts only the shapes this feature writes, so nothing it cannot express is lost.
pub(super) fn parse(text: &str) -> Result<Config, String> {
    let unsafe_line = |line: &str| format!("Settings cannot safely edit this line: {line}");
    let mut max_gamma = None;
    let mut profiles = Vec::new();
    let mut current: Option<Profile> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "profile {" && current.is_none() {
            current = Some(Profile {
                time: "00:00".into(),
                temperature: DEFAULT_KELVIN,
                identity: false,
            });
            continue;
        }
        if line == "}" {
            profiles.push(current.take().ok_or_else(|| unsafe_line(line))?);
            continue;
        }
        let (key, value) = line.split_once('=').ok_or_else(|| unsafe_line(line))?;
        let (key, value) = (key.trim(), value.trim());
        match (key, current.as_mut()) {
            ("max-gamma", None) => {
                max_gamma = Some(value.parse().map_err(|_| unsafe_line(line))?);
            }
            ("time", Some(profile)) => {
                profile.time = parse_time(value).ok_or_else(|| unsafe_line(line))?;
            }
            ("temperature", Some(profile)) => {
                profile.temperature = value.parse().map_err(|_| unsafe_line(line))?;
            }
            ("identity", Some(profile)) => {
                profile.identity = match value {
                    "true" | "1" | "yes" | "on" => true,
                    "false" | "0" | "no" | "off" => false,
                    _ => return Err(unsafe_line(line)),
                };
            }
            ("gamma", Some(_)) if value.parse::<f32>() == Ok(1.0) => {}
            _ => return Err(unsafe_line(line)),
        }
    }
    if current.is_some() {
        return Err("The hyprsunset configuration has an unterminated profile".into());
    }
    let prefs = match profiles.as_slice() {
        [] => Prefs {
            temperature: DEFAULT_KELVIN,
            enabled: false,
            start: None,
            end: None,
        },
        [only] => Prefs {
            temperature: only.temperature,
            enabled: !only.identity,
            start: None,
            end: None,
        },
        [a, b]
            if a.identity != b.identity && a.temperature == b.temperature && a.time != b.time =>
        {
            let (warm, plain) = if a.identity { (b, a) } else { (a, b) };
            Prefs {
                temperature: warm.temperature,
                enabled: false,
                start: Some(warm.time.clone()),
                end: Some(plain.time.clone()),
            }
        }
        _ => return Err("Settings cannot express these hyprsunset profiles".into()),
    };
    if !valid_kelvin(prefs.temperature) {
        return Err(format!(
            "hyprsunset temperature {} is outside {MIN_KELVIN}-{MAX_KELVIN} K",
            prefs.temperature
        ));
    }
    Ok(Config { prefs, max_gamma })
}

pub(super) fn render(config: &Config) -> String {
    let profile = |time: &str, identity: bool| {
        format!(
            "profile {{\n    time = {time}\n    temperature = {}\n    identity = {identity}\n}}\n",
            config.prefs.temperature
        )
    };
    let mut text = String::from("# Managed by Remy'a Settings. Change Night light in Settings.\n");
    if let Some(gamma) = config.max_gamma {
        text += &format!("max-gamma = {gamma}\n");
    }
    match (&config.prefs.start, &config.prefs.end) {
        (Some(start), Some(end)) => {
            text += &profile(start, false);
            text += &profile(end, true);
        }
        _ => text += &profile("00:00", !config.prefs.enabled),
    }
    text
}
