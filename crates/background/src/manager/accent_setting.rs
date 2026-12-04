//! The accent color preference, sampled from the current background.
use super::{ACCENT_COLOR, ACCENT_SOURCE, BackgroundManager, Saved, invalid};
use crate::{
    accent::{self, Accent},
    system::Desktop,
};
use remya_display::atomic_write;
use serde_json::{Value, json};

impl<D: Desktop> BackgroundManager<D> {
    pub fn accent_state(&self) -> Value {
        json!({
            "source": self.accent.source,
            "color": self.accent.color,
            "sampled_from": self.accent.sampled_from,
            "error": self.accent_error,
        })
    }

    pub fn accent_value(&self, id: &str) -> Value {
        if id == ACCENT_SOURCE {
            json!(self.accent.source)
        } else {
            json!(self.accent.color)
        }
    }

    fn save_accent(&mut self, next: Accent) -> Result<(), String> {
        let text = toml::to_string(&next).map_err(|e| e.to_string())?;
        atomic_write(&self.paths.accent, text.as_bytes())?;
        self.accent = next;
        Ok(())
    }

    fn sample(&self, path: &str) -> Result<String, String> {
        accent::seed_from_pixels(&self.desktop.sample_pixels(path)?)
    }

    /// Reloads the preference and follows the background. A failed sample keeps the
    /// last color and stays visible; it never blocks the background itself.
    pub fn refresh_accent(&mut self) {
        let result = (|| {
            self.accent = accent::load(&self.paths.accent)?;
            if self.accent.source != "background" {
                return Ok(());
            }
            let Some(path) = self
                .saved
                .as_ref()
                .and_then(Saved::current_path)
                .map(str::to_owned)
            else {
                return Ok(());
            };
            if self.accent.sampled_from.as_deref() == Some(path.as_str()) {
                return Ok(());
            }
            let color = self.sample(&path)?;
            self.save_accent(Accent {
                color,
                sampled_from: Some(path),
                ..self.accent.clone()
            })
        })();
        self.accent_error = result.err();
    }

    pub fn set_accent(&mut self, id: &str, value: &str) -> Result<Value, String> {
        let current = accent::load(&self.paths.accent)?;
        let next = if id == ACCENT_COLOR {
            Accent {
                source: "custom".into(),
                color: accent::normalize_color(value)
                    .ok_or_else(|| invalid("Use a #RRGGBB color"))?,
                sampled_from: None,
                ..current
            }
        } else if value == "custom" {
            Accent {
                source: "custom".into(),
                sampled_from: None,
                ..current
            }
        } else if value == "background" {
            let path = self
                .saved
                .as_ref()
                .and_then(Saved::current_path)
                .ok_or_else(|| invalid("Choose a background first"))?
                .to_owned();
            Accent {
                source: "background".into(),
                color: self.sample(&path)?,
                sampled_from: Some(path),
                ..current
            }
        } else {
            return Err(invalid("Use background or custom"));
        };
        self.save_accent(next)?;
        self.accent_error = None;
        Ok(self.accent_state())
    }
}
