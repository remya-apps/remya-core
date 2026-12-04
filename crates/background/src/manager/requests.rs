//! Setting requests: validation and translation into the next configuration.
use super::{
    BackgroundManager, DISPLAY, FILE, FIT, KIND, PAUSE, SPLASH, SPLASH_OFFSET, SPLASH_OPACITY,
    invalid,
};
use crate::{
    hyprpaper::{FITS, Image, WILDCARD},
    media,
    system::Desktop,
    video::{self, Video},
};
use serde_json::Value;
use std::path::Path;

impl<D: Desktop> BackgroundManager<D> {
    fn import(&self, source: &Path) -> Result<(String, String), String> {
        if !source.is_absolute() {
            return Err(invalid("Use an absolute file path"));
        }
        if !source.is_file() {
            return Err(invalid("The background file does not exist"));
        }
        let mime = self.desktop.mime_type(source)?;
        let kind = match mime.split('/').next() {
            Some("image") => "image",
            Some("video") => "video",
            _ => return Err(invalid(&format!("Unsupported file type {mime}"))),
        };
        let copy = media::import(source, &self.paths.media)?;
        Ok((kind.to_owned(), copy.to_string_lossy().into_owned()))
    }

    fn set_file(&mut self, request: &str) -> Result<(), String> {
        let (source, displays) = target_request(request, "path")?;
        let previous = self.ready()?;
        self.check_displays(&displays)?;
        let (kind, copy) = self.import(Path::new(&source))?;
        let all = displays[0] == WILDCARD;
        let mut next = previous.clone();
        next.kind = kind.clone();
        if kind == "video" {
            if !all {
                return Err(invalid("A video plays on all displays"));
            }
            let current = previous.video.as_ref();
            next.video = Some(Video {
                path: copy,
                fit: current.map_or("cover".into(), |v| v.fit.clone()),
                pause: current.map_or("keep".into(), |v| v.pause.clone()),
            });
        } else {
            let fit_of = |display: &str| {
                let images = &previous.images;
                images
                    .iter()
                    .find(|i| i.monitor == display)
                    .or(images.iter().find(|i| i.monitor == WILDCARD))
                    .or(images.first())
                    .map_or("cover".to_owned(), |i| i.fit.clone())
            };
            let chosen = displays
                .iter()
                .map(|display| Image {
                    monitor: display.clone(),
                    path: copy.clone(),
                    fit: fit_of(display),
                })
                .collect::<Vec<_>>();
            if all {
                next.images.clear();
            }
            next.images.retain(|i| !displays.contains(&i.monitor));
            next.images.extend(chosen);
        }
        self.commit(previous, next)
    }

    fn set_fit(&mut self, request: &str) -> Result<(), String> {
        let (fit, displays) = target_request(request, "fit")?;
        let previous = self.ready()?;
        self.check_displays(&displays)?;
        let mut next = previous.clone();
        if previous.kind == "video" {
            if !video::FITS.contains(&fit.as_str()) {
                return Err(invalid("A video can use cover, contain or fill"));
            }
            next.video.as_mut().ok_or("Choose a video first")?.fit = fit;
            return self.commit(previous, next);
        }
        if !FITS.contains(&fit.as_str()) {
            return Err(invalid("Use cover, contain, tile or fill"));
        }
        if displays[0] == WILDCARD {
            next.images.iter_mut().for_each(|i| i.fit.clone_from(&fit));
            return self.commit(previous, next);
        }
        for display in displays {
            if let Some(image) = next.images.iter_mut().find(|i| i.monitor == display) {
                image.fit.clone_from(&fit);
            } else if let Some(base) = next.images.iter().find(|i| i.monitor == WILDCARD).cloned() {
                next.images.push(Image {
                    monitor: display,
                    path: base.path,
                    fit: fit.clone(),
                });
            } else {
                return Err(invalid("Choose an image for this display first"));
            }
        }
        self.commit(previous, next)
    }

    fn check_displays(&self, displays: &[String]) -> Result<(), String> {
        if displays
            .iter()
            .any(|d| d != WILDCARD && !self.monitors.contains(d))
        {
            return Err(invalid("Unknown display"));
        }
        Ok(())
    }

    pub fn set(&mut self, id: &str, value: &str) -> Result<Value, String> {
        self.refresh()?;
        match id {
            KIND => {
                let previous = self.ready()?;
                if !["image", "video"].contains(&value) {
                    return Err(invalid("Use image or video"));
                }
                if value == "video" && previous.video.is_none() {
                    return Err(invalid("Choose a video file first"));
                }
                if value == "image" && previous.images.is_empty() {
                    return Err(invalid("Choose an image file first"));
                }
                let mut next = previous.clone();
                next.kind = value.into();
                self.commit(previous, next)?;
            }
            FILE => self.set_file(value)?,
            FIT => self.set_fit(value)?,
            PAUSE => {
                let previous = self.ready()?;
                if !video::PAUSES.contains(&value) {
                    return Err(invalid("Use keep, pause or stop"));
                }
                let mut next = previous.clone();
                next.video
                    .as_mut()
                    .ok_or_else(|| invalid("Choose a video file first"))?
                    .pause = value.into();
                self.commit(previous, next)?;
            }
            SPLASH | SPLASH_OFFSET | SPLASH_OPACITY => {
                let previous = self.ready()?;
                let mut next = previous.clone();
                match id {
                    SPLASH => {
                        next.splash.enabled =
                            value.parse().map_err(|_| invalid("Use true or false"))?;
                    }
                    SPLASH_OFFSET => {
                        next.splash.offset = value
                            .parse()
                            .ok()
                            .filter(|o| (0..=10_000).contains(o))
                            .ok_or_else(|| invalid("Use 0 to 10000"))?;
                    }
                    _ => {
                        next.splash.opacity = value
                            .parse()
                            .ok()
                            .filter(|o| (0.0..=1.0).contains(o))
                            .ok_or_else(|| invalid("Use 0 to 1"))?;
                    }
                }
                self.commit(previous, next)?;
            }
            DISPLAY => {
                return Err(invalid(
                    "Display is chosen with each change; pass it with the file or fit",
                ));
            }
            _ => return Err(invalid("Unknown setting")),
        }
        Ok(self.state())
    }
}

/// `{"<field>":"…","display":"…" or ["…","…"]}`, or a bare value meaning all displays.
pub(super) fn target_request(request: &str, field: &str) -> Result<(String, Vec<String>), String> {
    let everywhere = || vec![WILDCARD.to_owned()];
    if !request.starts_with('{') {
        return Ok((request.to_owned(), everywhere()));
    }
    let value: Value =
        serde_json::from_str(request).map_err(|_| invalid("Expected a JSON object"))?;
    let object = value
        .as_object()
        .ok_or_else(|| invalid("Expected a JSON object"))?;
    if object.keys().any(|k| k != field && k != "display") {
        return Err(invalid("Unknown field"));
    }
    let main = object
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(&format!("Missing {field}")))?;
    let displays = match object.get("display") {
        None => everywhere(),
        Some(Value::String(display)) => vec![display.clone()],
        Some(Value::Array(list)) => list
            .iter()
            .map(|d| d.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| invalid("Invalid display"))?,
        Some(_) => return Err(invalid("Invalid display")),
    };
    let wildcard = displays.iter().any(|d| d == WILDCARD);
    if displays.is_empty() || (wildcard && displays.len() > 1) {
        return Err(invalid("Invalid display"));
    }
    Ok((main.to_owned(), displays))
}
