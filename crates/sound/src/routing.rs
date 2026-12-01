use super::{Backend, Direction, Sound, invalid};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RouteAvailability {
    Available,
    Unavailable,
    Unknown,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RouteChoice {
    pub name: String,
    pub description: String,
    pub availability: RouteAvailability,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Card {
    pub name: String,
    pub description: String,
    pub active_profile: Option<String>,
    pub profiles: Vec<RouteChoice>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileChange {
    card: String,
    profile: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PortChange {
    direction: Direction,
    name: String,
    port: String,
}

fn validate_choice(choices: &[RouteChoice], name: &str, kind: &str) -> Result<(), String> {
    if choices
        .iter()
        .any(|choice| choice.name == name && choice.availability != RouteAvailability::Unavailable)
    {
        Ok(())
    } else {
        Err(invalid(&format!(
            "This audio {kind} is unavailable for the selected device"
        )))
    }
}

impl<B: Backend> Sound<B> {
    pub(super) fn write_profile(&mut self, text: &str) -> Result<(), String> {
        let change: ProfileChange =
            serde_json::from_str(text).map_err(|e| invalid(&e.to_string()))?;
        let card = self
            .actual
            .as_ref()
            .and_then(|state| state.cards.iter().find(|card| card.name == change.card))
            .ok_or_else(|| invalid("Audio card is no longer available"))?;
        validate_choice(&card.profiles, &change.profile, "profile")?;
        self.backend.set_profile(&change.card, &change.profile)?;
        self.refresh()?;
        if self.actual.as_ref().is_some_and(|state| {
            state.cards.iter().any(|card| {
                card.name == change.card && card.active_profile.as_deref() == Some(&change.profile)
            })
        }) {
            Ok(())
        } else {
            Err("Audio profile readback did not match the requested change".into())
        }
    }

    pub(super) fn write_port(&mut self, text: &str) -> Result<(), String> {
        let change: PortChange = serde_json::from_str(text).map_err(|e| invalid(&e.to_string()))?;
        let device = self
            .actual
            .as_ref()
            .and_then(|state| {
                state.devices.iter().find(|device| {
                    device.name == change.name && device.direction == change.direction
                })
            })
            .ok_or_else(|| invalid("Audio device is no longer available"))?;
        validate_choice(&device.ports, &change.port, "port")?;
        self.backend
            .set_port(change.direction, &change.name, &change.port)?;
        self.refresh()?;
        if self.actual.as_ref().is_some_and(|state| {
            state.devices.iter().any(|device| {
                device.name == change.name
                    && device.direction == change.direction
                    && device.active_port.as_deref() == Some(&change.port)
            })
        }) {
            Ok(())
        } else {
            Err("Audio port readback did not match the requested change".into())
        }
    }
}
