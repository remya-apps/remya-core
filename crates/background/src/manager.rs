//! Owns background and accent state: first-use initialization from the system,
//! conflict detection, verified application, rollback, and copy cleanup.
use crate::{
    accent::Accent,
    hyprpaper::{self, FITS, Image, Splash, WILDCARD},
    media,
    system::{Desktop, layer_warnings},
    video::{self, UNIT, Video},
};
use remya_display::atomic_write;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, hash_map::DefaultHasher},
    fs,
    hash::{Hash, Hasher},
    path::PathBuf,
    time::UNIX_EPOCH,
};

mod accent_setting;
mod apply;
mod requests;

pub const KIND: &str = "background.99b01ada";
pub const DISPLAY: &str = "background.display";
pub const FILE: &str = "background.9e58290b";
pub const FIT: &str = "background.56c289eb";
pub const PAUSE: &str = "background.video-pause";
pub const SPLASH: &str = "background.splash";
pub const SPLASH_OFFSET: &str = "background.splash-offset";
pub const SPLASH_OPACITY: &str = "background.splash-opacity";
pub const ACCENT_SOURCE: &str = "themes.8983f367";
pub const ACCENT_COLOR: &str = "themes.6f67371e";
const IDS: [&str; 8] = [
    KIND,
    DISPLAY,
    FILE,
    FIT,
    PAUSE,
    SPLASH,
    SPLASH_OFFSET,
    SPLASH_OPACITY,
];
pub fn is_background_setting(id: &str) -> bool {
    IDS.contains(&id)
}
pub fn is_accent_setting(id: &str) -> bool {
    id == ACCENT_SOURCE || id == ACCENT_COLOR
}

fn invalid(message: &str) -> String {
    format!("InvalidArgument:{message}")
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub version: u8,
    pub kind: String,
    #[serde(default)]
    pub images: Vec<Image>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<Video>,
    pub splash: Splash,
}

impl Saved {
    /// A remembered video is not a difference while an image is showing.
    fn stable(&self) -> (String, &Vec<Image>, Option<&Video>, &Splash) {
        let video = (self.kind == "video")
            .then_some(self.video.as_ref())
            .flatten();
        (self.kind.clone(), &self.images, video, &self.splash)
    }
    /// The file the accent is sampled from.
    fn current_path(&self) -> Option<&str> {
        if self.kind == "video" {
            return self.video.as_ref().map(|v| v.path.as_str());
        }
        self.images
            .iter()
            .find(|i| i.monitor == WILDCARD)
            .or(self.images.first())
            .map(|i| i.path.as_str())
    }
}

pub struct Paths {
    pub config: PathBuf,
    pub accent: PathBuf,
    pub media: PathBuf,
    pub cache: PathBuf,
    pub hyprpaper: PathBuf,
    pub units: PathBuf,
    pub home: Option<PathBuf>,
}

pub struct BackgroundManager<D: Desktop> {
    desktop: D,
    paths: Paths,
    saved: Option<Saved>,
    observed: Option<Saved>,
    comments: Vec<String>,
    write_blocked: Option<String>,
    monitors: Vec<String>,
    active: BTreeMap<String, String>,
    warnings: Vec<String>,
    previews: BTreeMap<String, String>,
    read_error: Option<String>,
    operation_error: Option<String>,
    accent: Accent,
    accent_error: Option<String>,
    /// hyprpaper's file changed while a video covered it; applied on returning to image.
    restart_pending: bool,
}
impl<D: Desktop> BackgroundManager<D> {
    pub fn new(desktop: D, paths: Paths) -> Self {
        Self {
            desktop,
            paths,
            saved: None,
            observed: None,
            comments: Vec::new(),
            write_blocked: None,
            monitors: Vec::new(),
            active: BTreeMap::new(),
            warnings: Vec::new(),
            previews: BTreeMap::new(),
            read_error: None,
            operation_error: None,
            accent: Accent::default(),
            accent_error: None,
            restart_pending: false,
        }
    }

    fn unit_path(&self) -> PathBuf {
        self.paths.units.join(UNIT)
    }

    /// Current system values. A hyprpaper file this reader rejects blocks writes.
    fn observe(&mut self) -> Result<Saved, String> {
        let text = match fs::read_to_string(&self.paths.hyprpaper) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("{}: {e}", self.paths.hyprpaper.display())),
        };
        let parsed = hyprpaper::parse(&text, self.paths.home.as_deref()).map_err(|e| {
            let reason = format!("{}: {e}", self.paths.hyprpaper.display());
            self.write_blocked = Some(reason.clone());
            reason
        })?;
        self.write_blocked = None;
        self.comments = parsed.comments;
        let managed = if self.desktop.unit_enabled() {
            let unit = fs::read_to_string(self.unit_path()).map_err(|e| e.to_string())?;
            Some(video::parse_unit(&unit)?)
        } else {
            None
        };
        let other = self
            .desktop
            .other_players()
            .iter()
            .find_map(|(_, args)| video::parse_command_line(args));
        let active = managed.or(other);
        let remembered = self.saved.as_ref().and_then(|s| s.video.clone());
        Ok(Saved {
            version: 1,
            kind: if active.is_some() { "video" } else { "image" }.into(),
            images: parsed.images,
            video: active.or(remembered),
            splash: parsed.splash,
        })
    }

    pub fn refresh(&mut self) -> Result<(), String> {
        let result = self.refresh_inner();
        self.read_error = result.as_ref().err().cloned();
        result
    }

    fn refresh_inner(&mut self) -> Result<(), String> {
        let loaded: Option<Saved> = match fs::read_to_string(&self.paths.config) {
            Ok(text) => Some(
                toml::from_str(&text)
                    .map_err(|e| format!("Invalid background configuration: {e}"))?,
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.to_string()),
        };
        if let Some(saved) = &loaded {
            validate(saved)?;
            self.saved = loaded.clone();
        }
        self.saved = loaded.clone();
        let observed = self.observe()?;
        if loaded.is_none() {
            // Until managed, the snapshot follows the live desktop.
            self.saved = Some(observed.clone());
        }
        self.monitors = self.desktop.monitors()?;
        self.active = self.desktop.active_images().unwrap_or_default();
        self.warnings = self.collect_warnings(&observed);
        self.observed = Some(observed);
        self.refresh_previews();
        self.refresh_accent();
        Ok(())
    }

    /// Start managing only after a successful live read.
    pub fn manage(&mut self) -> Result<(), String> {
        self.refresh()?;
        if !self.paths.config.try_exists().map_err(|e| e.to_string())? {
            self.persist(self.saved.as_ref().ok_or("Background cannot be detected")?)?;
        }
        Ok(())
    }

    fn collect_warnings(&self, observed: &Saved) -> Vec<String> {
        let mut warnings = self
            .desktop
            .layers()
            .map(|layers| layer_warnings(&layers))
            .unwrap_or_default();
        if observed.kind == "video" && !self.desktop.unit_active() {
            warnings.push(if self.desktop.unit_enabled() {
                "The video background is enabled but mpvpaper is not running.".to_owned()
            } else {
                "Another program started this video background; it can replace it again.".to_owned()
            });
        }
        warnings
    }

    fn persist(&self, saved: &Saved) -> Result<(), String> {
        let text = toml::to_string(saved).map_err(|e| e.to_string())?;
        atomic_write(&self.paths.config, text.as_bytes())
    }

    fn preview_path(&self, path: &str) -> Option<PathBuf> {
        let metadata = fs::metadata(path).ok()?;
        let modified = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        let mut hash = DefaultHasher::new();
        (path, modified.as_secs(), metadata.len()).hash(&mut hash);
        Some(self.paths.cache.join(format!("{:016x}.png", hash.finish())))
    }

    fn referenced_paths(&self) -> Vec<&str> {
        [self.saved.as_ref(), self.observed.as_ref()]
            .into_iter()
            .flatten()
            .flat_map(|s| {
                s.images
                    .iter()
                    .map(|i| i.path.as_str())
                    .chain(s.video.iter().map(|v| v.path.as_str()))
            })
            .collect()
    }

    /// Previews are conveniences: a missing frame never fails the feature.
    fn refresh_previews(&mut self) {
        let paths = self
            .referenced_paths()
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let mut previews = BTreeMap::new();
        for path in paths {
            let Some(preview) = self.preview_path(&path) else {
                continue;
            };
            if !preview.exists() {
                let _ = fs::create_dir_all(&self.paths.cache);
                if self.desktop.write_preview(&path, &preview).is_err() {
                    continue;
                }
            }
            previews.insert(path, preview.to_string_lossy().into_owned());
        }
        media::collect_garbage(
            &self.paths.cache,
            &previews.values().map(String::as_str).collect::<Vec<_>>(),
        );
        self.previews = previews;
    }

    fn ready(&self) -> Result<Saved, String> {
        if let Some(reason) = &self.write_blocked {
            return Err(format!(
                "hyprpaper.conf is read-only for Settings: {reason}"
            ));
        }
        let saved = self
            .saved
            .clone()
            .ok_or("Background configuration is not initialized")?;
        if self.has_conflict() {
            return Err("Conflict:Resolve the background configuration difference first".into());
        }
        Ok(saved)
    }

    fn has_conflict(&self) -> bool {
        match (&self.saved, &self.observed) {
            (Some(saved), Some(observed)) => saved.stable() != observed.stable(),
            _ => false,
        }
    }

    /// Adopt the system's values, or apply the saved ones with readback.
    pub fn resolve(&mut self, source: &str) -> Result<(), String> {
        self.refresh()?;
        let observed = self
            .observed
            .clone()
            .ok_or("Background configuration cannot be detected")?;
        let saved = self
            .saved
            .clone()
            .ok_or("Background configuration is not initialized")?;
        match source {
            "system" => {
                self.persist(&observed)?;
                self.saved = Some(observed);
                self.operation_error = None;
                self.refresh()
            }
            "settings" => {
                if let Some(reason) = &self.write_blocked {
                    return Err(format!(
                        "hyprpaper.conf is read-only for Settings: {reason}"
                    ));
                }
                self.commit(observed, saved)
            }
            _ => Err(invalid("Unknown resolution")),
        }
    }

    /// Reads for hot paths and error reporting; `operation_error` stays until a retry.
    pub fn error(&self) -> Option<&str> {
        self.operation_error
            .as_deref()
            .or(self.read_error.as_deref())
    }

    pub fn clear_operation_error(&mut self) {
        self.operation_error = None;
    }

    pub fn state(&self) -> Value {
        json!({
            "initialized": self.saved.is_some(),
            "saved": self.saved,
            "system": self.observed,
            "conflict": self.has_conflict(),
            "write_blocked": self.write_blocked,
            "monitors": self.monitors,
            "active": self.active,
            "warnings": self.warnings,
            "previews": self.previews,
            "names": self.referenced_paths().into_iter()
                .map(|p| (p.to_owned(), json!(media::display_name(p))))
                .collect::<serde_json::Map<_, _>>(),
            "error": self.error(),
        })
    }

    pub fn setting_value(&self, id: &str) -> Value {
        let Some(saved) = &self.saved else {
            return Value::Null;
        };
        let image = saved
            .images
            .iter()
            .find(|i| i.monitor == WILDCARD)
            .or(saved.images.first());
        match id {
            KIND => json!(saved.kind),
            DISPLAY => json!(self.monitors),
            FILE if saved.kind == "video" => json!(saved.video.as_ref().map(|v| &v.path)),
            FILE => json!(image.map(|i| &i.path)),
            FIT if saved.kind == "video" => json!(saved.video.as_ref().map(|v| &v.fit)),
            FIT => json!(image.map(|i| &i.fit)),
            PAUSE => json!(saved.video.as_ref().map(|v| &v.pause)),
            SPLASH => json!(saved.splash.enabled),
            SPLASH_OFFSET => json!(saved.splash.offset),
            SPLASH_OPACITY => json!(saved.splash.opacity),
            _ => Value::Null,
        }
    }
}

fn validate(saved: &Saved) -> Result<(), String> {
    let image_ok = saved.images.iter().all(|i| {
        FITS.contains(&i.fit.as_str()) && i.path.starts_with('/') && !i.path.contains(',')
    });
    let video_ok = saved.video.as_ref().is_none_or(|v| {
        video::FITS.contains(&v.fit.as_str())
            && video::PAUSES.contains(&v.pause.as_str())
            && v.path.starts_with('/')
    });
    if saved.version != 1
        || !["image", "video"].contains(&saved.kind.as_str())
        || !image_ok
        || !video_ok
        || (saved.kind == "video" && saved.video.is_none())
    {
        return Err("Invalid background configuration".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests;
