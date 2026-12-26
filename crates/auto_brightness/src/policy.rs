use std::{collections::BTreeMap, time::Duration};

use serde::Serialize;

use crate::{
    Source,
    curve::{Curve, DEFAULT, KNOTS},
    store::{Config, INTERVALS},
};

const RISE_HOLD: Duration = Duration::from_secs(2); // Respond promptly to brighter surroundings.
const FALL_HOLD: Duration = Duration::from_secs(5); // Ignore brief shadows.
const LIGHT_STEP: f64 = 0.1823215567939546; // ln(1.2), to ignore small light fluctuations.
const CAMERA_STEP: f64 = 0.6; // Camera readings are noisier.
const CONFIRM_DELAY: Duration = Duration::from_secs(5); // Confirm a camera reading independently.
const DDC_STEP: u32 = 10; // Avoid excessive monitor commands.
const DDC_INTERVAL: Duration = Duration::from_secs(60); // Limit slow DDC transactions.
const RAMP_UP: f64 = 50.0; // Restore visibility promptly.
const RAMP_DOWN: f64 = 10.0; // Darken gradually.
const RAMP_TICK: Duration = Duration::from_millis(50); // Keep backlight transitions smooth.
const LEARN_AFTER: Duration = Duration::from_secs(600); // Learn sustained preferences.
const DIM_FACTOR: f64 = 0.7; // The battery saver's dimming.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Backlight,
    Ddc,
}

#[derive(Clone, Debug)]
pub struct Display {
    pub output: String,
    pub identity: String,
    pub backend: Backend,
    pub percent: u32,
    pub on: bool,
    pub dim: bool,
    pub fullscreen: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Write { output: String, percent: u32 },
    ResetGamma { output: String },
    Sample,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OutputState {
    pub output: String,
    pub enabled: bool,
    pub held: bool,
    pub error: Option<String>,
}

struct Hold {
    value: f64,
    anchor: f64,
    learn: bool,
    made_in_fullscreen: bool,
    gamma: bool,
    elapsed: Duration,
    updated: Duration,
}

struct Output {
    display: Display,
    /// Read back from the device; coarse backlights round what was requested.
    last: u32,
    requested: u32,
    position: f64,
    target: Option<u32>,
    step_at: Duration,
    ddc_at: Option<Duration>,
    outstanding: bool,
    error: Option<String>,
    hold: Option<Hold>,
    reset_gamma: bool,
}

impl Output {
    fn new(display: Display, now: Duration) -> Self {
        Self {
            last: display.percent,
            requested: display.percent,
            position: f64::from(display.percent),
            display,
            target: None,
            step_at: now,
            ddc_at: None,
            outstanding: false,
            error: None,
            hold: None,
            reset_gamma: false,
        }
    }

    fn enabled(&self, config: &Config) -> bool {
        !config
            .displays
            .get(&self.display.identity)
            .is_some_and(|config| config.disabled)
    }

    fn base(&self, percent: u32) -> f64 {
        (f64::from(percent) / self.dim_factor()).min(100.0)
    }

    fn dim_factor(&self) -> f64 {
        if self.display.dim { DIM_FACTOR } else { 1.0 }
    }

    fn effective(&self, base: f64) -> u32 {
        if base == 0.0 {
            0
        } else {
            (base * self.dim_factor()).round().clamp(1.0, 100.0) as u32
        }
    }

    fn clear_hold(&mut self) {
        self.reset_gamma |= self.hold.take().is_some_and(|hold| hold.gamma);
    }

    fn stop(&mut self) {
        self.target = None;
        self.start_from_last();
    }

    fn start_from_last(&mut self) {
        self.requested = self.last;
        self.position = f64::from(self.last);
    }

    fn target(&mut self, now: Duration, base: f64) {
        if self.target.is_none_or(|target| target == self.requested) {
            self.step_at = now;
            self.start_from_last();
        }
        self.target = Some(self.effective(base));
    }

    fn account_hold(&mut self, now: Duration, enabled: bool) {
        if let Some(hold) = &mut self.hold {
            if self.display.on && enabled {
                hold.elapsed += now.saturating_sub(hold.updated);
            }
            hold.updated = now;
        }
    }

    fn ready(&self, enabled: bool) -> bool {
        enabled && self.display.on && self.error.is_none() && !self.outstanding
    }

    fn write_deadline(&self) -> Option<Duration> {
        let target = self.target?;
        match self.display.backend {
            Backend::Backlight if target != self.requested => Some(self.step_at + RAMP_TICK),
            Backend::Ddc if target.abs_diff(self.last) >= DDC_STEP => {
                Some(self.ddc_at.map_or(Duration::ZERO, |at| at + DDC_INTERVAL))
            }
            _ => None,
        }
    }

    fn write(&mut self, now: Duration) -> Option<u32> {
        if self.write_deadline()? > now {
            return None;
        }
        let target = self.target?;
        let percent = match self.display.backend {
            Backend::Backlight => {
                let elapsed = now
                    .saturating_sub(self.step_at)
                    .min(Duration::from_millis(100));
                self.step_at = now;
                let target = f64::from(target);
                self.position = if target > self.position {
                    (self.position + RAMP_UP * elapsed.as_secs_f64()).min(target)
                } else {
                    (self.position - RAMP_DOWN * elapsed.as_secs_f64()).max(target)
                };
                self.position.round() as u32
            }
            Backend::Ddc => {
                self.ddc_at = Some(now);
                self.position = f64::from(target);
                target
            }
        };
        if percent == self.requested {
            return None;
        }
        self.requested = percent;
        self.outstanding = true;
        Some(percent)
    }
}

struct Candidate {
    lux: f64,
    rising: bool,
    due: Option<Duration>,
}

pub struct Controller {
    config: Config,
    source: Source,
    outputs: BTreeMap<String, Output>,
    level: Option<f64>,
    candidate: Option<Candidate>,
    dirty: bool,
    now: Duration,
}

impl Controller {
    pub fn new(config: Config, source: Source) -> Self {
        Self {
            config,
            source,
            outputs: BTreeMap::new(),
            level: None,
            candidate: None,
            dirty: false,
            now: Duration::ZERO,
        }
    }

    fn refresh(&mut self, name: &str) {
        let Some(level) = self.level else { return };
        let output = self.outputs.get_mut(name).unwrap();
        let config = self
            .config
            .displays
            .entry(output.display.identity.clone())
            .or_default();
        if config.disabled {
            return;
        }
        if let Some(curve) = config.curves.get(&self.source) {
            let base = output
                .hold
                .as_ref()
                .map_or_else(|| curve.percent(level), |hold| hold.value);
            output.target(self.now, base);
        } else if level < KNOTS[0] {
            // Below the curve, the current brightness says nothing about the light it suits.
            config
                .curves
                .insert(self.source, Curve::anchored(level, DEFAULT[0]));
            self.dirty = true;
            output.target(self.now, DEFAULT[0]);
        } else {
            config.curves.insert(
                self.source,
                Curve::anchored(level, output.base(output.last)),
            );
            self.dirty = true;
            output.stop();
        }
    }

    pub fn displays(&mut self, now: Duration, displays: Vec<Display>) {
        self.now = now;
        let mut old = std::mem::take(&mut self.outputs);
        for display in displays {
            let name = display.output.clone();
            let (output, refresh) = if let Some(mut output) = old.remove(&name)
                && output.display.identity == display.identity
            {
                output.account_hold(now, output.enabled(&self.config));
                let ended = !display.fullscreen
                    && output
                        .hold
                        .as_ref()
                        .is_some_and(|hold| hold.made_in_fullscreen);
                if ended {
                    output.clear_hold();
                }
                let refresh = ended || output.display.dim != display.dim;
                if output.display.on != display.on || output.display.backend != display.backend {
                    output.step_at = now;
                    output.start_from_last();
                }
                output.display = display;
                (output, refresh)
            } else {
                (Output::new(display, now), true)
            };
            self.outputs.insert(name.clone(), output);
            if refresh {
                self.refresh(&name);
            }
        }
    }

    pub fn set_enabled(&mut self, name: &str, enabled: bool) {
        let Some(output) = self.outputs.get_mut(name) else {
            return;
        };
        let config = self
            .config
            .displays
            .entry(output.display.identity.clone())
            .or_default();
        if config.disabled == enabled {
            config.disabled = !enabled;
            self.dirty = true;
        } else if !enabled {
            return;
        }
        output.account_hold(self.now, !enabled);
        output.stop();
        if enabled {
            output.clear_hold();
            output.error = None;
            self.refresh(name);
        }
    }

    pub fn reading(&mut self, now: Duration, lux: f64) {
        self.now = now;
        if !lux.is_finite() || lux < 0.0 {
            return;
        }
        let Some(level) = self.level else {
            self.accept(lux);
            return;
        };
        let delta = lux.ln_1p() - level.ln_1p();
        let step = if self.source == Source::Camera {
            CAMERA_STEP
        } else {
            LIGHT_STEP
        };
        if delta.abs() <= step {
            self.candidate = None;
            return;
        }
        let rising = delta > 0.0;
        if self.source == Source::Daylight {
            self.accept(lux);
        } else if let Some(candidate) = &mut self.candidate
            && candidate.rising == rising
        {
            candidate.lux = lux;
            if self.source == Source::Camera || candidate.due.is_some_and(|due| now >= due) {
                self.accept(lux);
            }
        } else {
            let delay = match self.source {
                Source::Camera => CONFIRM_DELAY,
                _ if rising => RISE_HOLD,
                _ => FALL_HOLD,
            };
            self.candidate = Some(Candidate {
                lux,
                rising,
                due: Some(now + delay),
            });
        }
    }

    fn accept(&mut self, lux: f64) {
        self.level = Some(lux);
        self.candidate = None;
        let upper = if self.source == Source::Sensor {
            1.6
        } else {
            2.5
        };
        for name in self.outputs.keys().cloned().collect::<Vec<_>>() {
            let output = self.outputs.get_mut(&name).unwrap();
            if let Some(hold) = &output.hold {
                let ratio = (1.0 + lux) / (1.0 + hold.anchor);
                if (0.4..=upper).contains(&ratio) {
                    continue;
                }
                output.clear_hold();
            }
            self.refresh(&name);
        }
    }

    pub fn manual(&mut self, now: Duration, name: &str, percent: u32, learn: bool) {
        self.now = now;
        let Some(output) = self.outputs.get_mut(name) else {
            return;
        };
        let enabled = output.enabled(&self.config);
        output.last = percent;
        output.stop();
        let Some(level) = self.level.filter(|_| enabled) else {
            return;
        };
        let value = output.base(percent);
        if learn
            && self
                .config
                .displays
                .get(&output.display.identity)
                .and_then(|config| config.curves.get(&self.source))
                .is_some_and(|curve| output.effective(curve.percent(level)).abs_diff(percent) <= 1)
        {
            output.clear_hold();
            return;
        }
        let gamma = output.hold.as_ref().is_some_and(|hold| hold.gamma);
        output.hold = Some(Hold {
            value,
            anchor: level,
            learn: learn && !output.display.dim && !output.display.fullscreen && !gamma,
            made_in_fullscreen: output.display.fullscreen,
            gamma,
            elapsed: Duration::ZERO,
            updated: now,
        });
    }

    pub fn gamma(&mut self, now: Duration, name: &str, percent: u32) {
        self.now = now;
        let Some(output) = self.outputs.get_mut(name) else {
            return;
        };
        if percent >= 100 {
            output.reset_gamma = false;
            if let Some(hold) = &mut output.hold {
                hold.gamma = false;
            }
            return;
        }
        let Some(level) = self.level.filter(|_| output.enabled(&self.config)) else {
            return;
        };
        output.stop();
        let value = output.base(output.last);
        let hold = output.hold.get_or_insert(Hold {
            value,
            anchor: level,
            learn: false,
            made_in_fullscreen: output.display.fullscreen,
            gamma: true,
            elapsed: Duration::ZERO,
            updated: now,
        });
        hold.learn = false;
        hold.gamma = true;
        output.reset_gamma = false;
    }

    pub fn observed(&mut self, now: Duration, name: &str, percent: u32) -> bool {
        self.now = now;
        if self
            .outputs
            .get(name)
            .is_some_and(|output| output.last.abs_diff(percent) > 1)
        {
            self.manual(now, name, percent, true);
            return self.outputs[name].hold.is_some();
        }
        false
    }

    pub fn poll(&mut self, now: Duration) -> Vec<Action> {
        self.now = now;
        let mut actions = Vec::new();
        for output in self.outputs.values_mut() {
            output.account_hold(now, output.enabled(&self.config));
            if let Some(hold) = &mut output.hold
                && hold.learn
                && hold.elapsed >= LEARN_AFTER
            {
                hold.learn = false;
                if let Some(curve) = self
                    .config
                    .displays
                    .get_mut(&output.display.identity)
                    .and_then(|config| config.curves.get_mut(&self.source))
                {
                    self.dirty |= curve.learn(hold.anchor, hold.value);
                }
            }
        }
        if let Some(candidate) = &mut self.candidate
            && candidate.due.is_some_and(|due| now >= due)
        {
            if self.source == Source::Camera {
                candidate.due = None;
                actions.push(Action::Sample);
            } else {
                let lux = candidate.lux;
                self.accept(lux);
            }
        }
        for (name, output) in &mut self.outputs {
            if !output.ready(output.enabled(&self.config)) {
                continue;
            }
            if std::mem::take(&mut output.reset_gamma) {
                actions.push(Action::ResetGamma {
                    output: name.clone(),
                });
            }
            if let Some(percent) = output.write(now) {
                actions.push(Action::Write {
                    output: name.clone(),
                    percent,
                });
            }
        }
        actions
    }

    pub fn written(&mut self, now: Duration, name: &str, result: Result<u32, String>) {
        self.now = now;
        let Some(output) = self.outputs.get_mut(name) else {
            return;
        };
        output.outstanding = false;
        match result {
            Ok(percent) => output.last = percent,
            Err(error) => {
                output.error = Some(error);
                output.stop();
            }
        }
    }

    pub fn next_deadline(&self, now: Duration) -> Option<Duration> {
        let mut deadline = self.candidate.as_ref().and_then(|candidate| candidate.due);
        for output in self.outputs.values() {
            let enabled = output.enabled(&self.config);
            let learn = output
                .hold
                .as_ref()
                .filter(|hold| hold.learn && enabled && output.display.on)
                .map(|hold| hold.updated + LEARN_AFTER.saturating_sub(hold.elapsed));
            let write = if !output.ready(enabled) {
                None
            } else if output.reset_gamma {
                Some(now)
            } else {
                output.write_deadline()
            };
            deadline = deadline.into_iter().chain(learn).chain(write).min();
        }
        deadline.map(|deadline| deadline.max(now))
    }

    pub fn set_source(&mut self, source: Source) {
        self.source = source;
        self.level = None;
        self.candidate = None;
        for output in self.outputs.values_mut() {
            output.clear_hold();
            output.stop();
        }
    }

    pub fn configure_source(&mut self, source: Source) {
        if self.config.source != Some(source) {
            self.config.source = Some(source);
            self.dirty = true;
        }
    }

    pub fn set_auto_enabled(&mut self, enabled: bool) {
        if self.config.enabled != enabled {
            self.config.enabled = enabled;
            self.dirty = true;
            if !enabled {
                self.set_source(self.source);
            }
        }
    }

    pub fn set_display_enabled(&mut self, identity: &str, enabled: bool) {
        let config = self.config.displays.entry(identity.to_owned()).or_default();
        if config.disabled == enabled {
            config.disabled = !enabled;
            self.dirty = true;
        }
    }

    pub fn has_holds(&self) -> bool {
        self.outputs.values().any(|output| output.hold.is_some())
    }

    pub fn cancel_candidate(&mut self) {
        self.candidate = None;
    }

    pub fn brightness(&self, name: &str) -> Option<(u32, u32)> {
        let output = self.outputs.get(name)?;
        let base = output
            .hold
            .as_ref()
            .map(|hold| hold.value)
            .or_else(|| {
                let curve = self
                    .config
                    .displays
                    .get(&output.display.identity)?
                    .curves
                    .get(&self.source)?;
                Some(curve.percent(self.level?))
            })
            .unwrap_or_else(|| output.base(output.last));
        Some((base.round() as u32, output.last))
    }

    pub fn reset(&mut self) {
        for config in self.config.displays.values_mut() {
            config.curves.clear();
        }
        for output in self.outputs.values_mut() {
            output.clear_hold();
            output.error = None;
            output.stop();
        }
        self.dirty = true;
        for name in self.outputs.keys().cloned().collect::<Vec<_>>() {
            self.refresh(&name);
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn level(&self) -> Option<f64> {
        self.level
    }

    pub fn outputs(&self) -> Vec<OutputState> {
        self.outputs
            .iter()
            .map(|(name, output)| OutputState {
                output: name.clone(),
                enabled: output.enabled(&self.config),
                held: output.hold.is_some(),
                error: output.error.clone(),
            })
            .collect()
    }

    pub fn set_interval(&mut self, interval: u32) {
        if INTERVALS.contains(&interval) && self.config.interval != interval {
            self.config.interval = interval;
            self.dirty = true;
        }
    }
}

#[cfg(test)]
mod tests;
