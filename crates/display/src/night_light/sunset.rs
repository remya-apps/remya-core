//! The running hyprsunset and its systemd user unit.
use super::UNIT;
use crate::{Hyprctl, run_bytes};
use std::{
    thread,
    time::{Duration, Instant},
};

/// The running hyprsunset, reached through `hyprctl hyprsunset`.
pub trait Sunset: Send {
    /// The reply to a request; fails when hyprsunset is not reachable.
    fn request(&self, args: &[&str]) -> Result<String, String>;
    /// Starts hyprsunset under its unit, or replaces the running one.
    fn restart(&self) -> Result<(), String>;
}

pub struct RealSunset;

fn systemctl(args: &[&str]) -> Result<(), String> {
    let mut all = vec!["--user"];
    all.extend_from_slice(args);
    run_bytes("systemctl", &all, &[], Duration::from_secs(15)).map(drop)
}

impl Sunset for RealSunset {
    fn request(&self, args: &[&str]) -> Result<String, String> {
        // `hyprctl hyprsunset` ignores `-i`; the instance must come from the environment.
        let instance = Hyprctl::instance()?;
        let mut all = vec!["hyprsunset"];
        all.extend_from_slice(args);
        let reply = run_bytes(
            "hyprctl",
            &all,
            &[("HYPRLAND_INSTANCE_SIGNATURE", instance.as_str())],
            Duration::from_secs(5),
        )?;
        let reply = String::from_utf8_lossy(&reply).trim().to_owned();
        if reply.starts_with("Couldn't") || reply.contains("invalid command") {
            return Err(format!("hyprsunset is not running: {reply}"));
        }
        Ok(reply)
    }

    fn restart(&self) -> Result<(), String> {
        systemctl(&["enable", UNIT])?;
        // Quick successive changes would otherwise hit the unit's start rate limit.
        let _ = systemctl(&["reset-failed", UNIT]);
        systemctl(&["restart", UNIT])?;
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(3) {
            if self.request(&["identity", "get"]).is_ok() {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(50));
        }
        Err(format!(
            "{UNIT} did not start; another hyprsunset may still be running"
        ))
    }
}
