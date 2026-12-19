use super::{Engine, percent};
use remya_auto_brightness::policy::{Backend, Display};
use remya_display::{Compositor, Hyprctl, Monitor};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn internal(output: &str) -> bool {
    ["eDP-", "LVDS-", "DSI-"]
        .iter()
        .any(|prefix| output.starts_with(prefix))
}

fn fullscreen_outputs() -> Option<BTreeSet<String>> {
    let read = |command, args: &[&str]| -> Option<Vec<Value>> {
        Hyprctl::request_socket(command, args)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
    };
    let full: BTreeSet<_> = read("j/clients", &["clients", "-j"])?
        .iter()
        .filter(|client| {
            client["mapped"] == true && client["fullscreen"].as_i64().is_some_and(|mode| mode >= 2)
        })
        .filter_map(|client| client["workspace"]["id"].as_i64())
        .collect();
    Some(
        read("j/monitors all", &["monitors", "all", "-j"])?
            .iter()
            .filter(|monitor| {
                monitor["activeWorkspace"]["id"]
                    .as_i64()
                    .is_some_and(|id| full.contains(&id))
            })
            .filter_map(|monitor| monitor["name"].as_str().map(str::to_owned))
            .collect(),
    )
}

pub(super) struct Connected {
    pub(super) identity: String,
    eligible: bool,
    pub(super) disabled: bool,
    pub(super) backend: Option<Backend>,
    percent: u32,
    pub(super) error: Option<String>,
    on: bool,
    dim: bool,
    fullscreen: bool,
}

impl Connected {
    fn display(&self, output: &str, paused: bool) -> Option<Display> {
        Some(Display {
            output: output.to_owned(),
            identity: self.identity.clone(),
            backend: self.backend?,
            percent: self.percent,
            on: self.on && !paused,
            dim: self.dim,
            fullscreen: self.fullscreen,
        })
    }
}

impl Engine {
    pub(super) fn refresh_displays(&mut self) {
        let old = self.managed_brightness();
        let (mut monitors, dim, mut refreshed) = {
            let mut state = self.state.lock().unwrap();
            let refreshed = state.display.refresh().is_ok();
            (
                state.display.outputs().to_vec(),
                state.power.dimming(),
                refreshed,
            )
        };
        if !refreshed && let Ok(live) = Hyprctl.monitors() {
            monitors = live;
            refreshed = true;
        }
        if refreshed && !monitors.is_empty() {
            self.screen = Some(
                monitors
                    .iter()
                    .any(|monitor| !monitor.disabled && monitor.dpms_status),
            );
        }
        let fullscreen = if self.enabled() {
            fullscreen_outputs()
        } else {
            None
        };
        let mut previous = std::mem::take(&mut self.connected);
        for monitor in &monitors {
            let duplicated = monitors
                .iter()
                .filter(|other| other.description == monitor.description)
                .count()
                > 1;
            let identity = if duplicated {
                format!("{} ({})", monitor.description, monitor.name)
            } else {
                monitor.description.clone()
            };
            let eligible = !monitor.disabled && monitor.mirror_of == "none";
            let prior = previous
                .remove(&monitor.name)
                .filter(|prior| prior.identity == identity && prior.eligible == eligible);
            let mut connected = if let Some(prior) =
                prior.filter(|prior| prior.backend.is_some() || prior.on || !monitor.dpms_status)
            {
                prior
            } else {
                self.connect(monitor, identity, eligible)
            };
            connected.on = refreshed && monitor.dpms_status;
            connected.disabled = monitor.disabled;
            connected.dim = dim && internal(&monitor.name);
            if let Some(fullscreen) = &fullscreen {
                connected.fullscreen = fullscreen.contains(&monitor.name);
            }
            self.connected.insert(monitor.name.clone(), connected);
        }
        self.update_pause();
        self.update_controller_displays();
        self.sync_management(&old);
    }

    fn connect(&self, monitor: &Monitor, identity: String, eligible: bool) -> Connected {
        // Enabling connects every display again; until then leave DDC/CI alone.
        let value = if !self.enabled() {
            Ok(Value::Null)
        } else if eligible && monitor.dpms_status {
            self.state
                .lock()
                .unwrap()
                .display
                .output_brightness(&monitor.name)
        } else {
            Err(if monitor.disabled {
                "The display is disabled"
            } else if !eligible {
                "The display is mirroring another display"
            } else {
                "The display is off"
            }
            .into())
        };
        let (backend, percent, error) = match value {
            Ok(value) => {
                let backend = match value["backend"].as_str() {
                    Some("backlight") => Some(Backend::Backlight),
                    Some("ddc") => Some(Backend::Ddc),
                    _ => None,
                };
                match (backend, percent(&value)) {
                    (Some(backend), Some(percent)) => (Some(backend), percent, None),
                    _ => (None, 0, value["reason"].as_str().map(str::to_owned)),
                }
            }
            Err(error) => (None, 0, Some(error)),
        };
        Connected {
            identity,
            eligible,
            disabled: monitor.disabled,
            backend,
            percent,
            error,
            on: monitor.dpms_status,
            dim: false,
            fullscreen: false,
        }
    }

    pub(super) fn update_controller_displays(&mut self) {
        let displays = self
            .connected
            .iter()
            .filter_map(|(name, connected)| {
                connected.display(name, !self.enabled() || self.paused.is_some())
            })
            .collect();
        self.controller.displays(self.now(), displays);
    }

    pub(super) fn refresh_fullscreen(&mut self) {
        if let Some(fullscreen) = fullscreen_outputs() {
            for (name, connected) in &mut self.connected {
                connected.fullscreen = fullscreen.contains(name);
            }
            self.update_controller_displays();
        }
    }

    pub(super) fn managed_brightness(&self) -> BTreeMap<String, (u32, u32)> {
        self.managed
            .iter()
            .filter_map(|name| {
                self.controller
                    .brightness(name)
                    .map(|brightness| (name.clone(), brightness))
            })
            .collect()
    }

    pub(super) fn sync_management(&mut self, old: &BTreeMap<String, (u32, u32)>) {
        let enabled = self.enabled();
        let desired = self
            .controller
            .outputs()
            .into_iter()
            .filter(|output| enabled && output.enabled)
            .map(|output| output.output)
            .collect::<BTreeSet<_>>();
        if desired == self.managed {
            return;
        }
        let mut state = self.state.lock().unwrap();
        for output in self.managed.difference(&desired) {
            let (mut base, actual) = old.get(output).copied().unwrap_or_default();
            if !internal(output) {
                base = actual;
            }
            if let Err(error) = state.power.manage_brightness(output, false, base, actual) {
                eprintln!("Automatic brightness power handoff: {error}");
            }
        }
        for output in desired.difference(&self.managed) {
            if let Err(error) = state.power.manage_brightness(output, true, 0, 0) {
                eprintln!("Automatic brightness power handoff: {error}");
            }
        }
        self.managed = desired;
    }
}
