//! Writing, applying and verifying a background change, with rollback.
use super::{BackgroundManager, Saved, validate};
use crate::{
    hyprpaper::{HyprpaperConfig, Image, WILDCARD},
    media,
    system::Desktop,
    video::{self, Video},
};
use remya_display::atomic_write;
use std::{fs, thread, time::Duration};

/// hyprpaper's IPC treats Fill as Cover, and it reads splash options only at start.
fn needs_restart(previous: &Saved, next: &Saved) -> bool {
    previous.splash != next.splash
        || next
            .images
            .iter()
            .any(|image| image.fit == "fill" && !previous.images.contains(image))
}

impl<D: Desktop> BackgroundManager<D> {
    /// The image each connected output should show.
    fn targets(&self, images: &[Image]) -> Vec<(String, Image)> {
        self.monitors
            .iter()
            .filter_map(|monitor| {
                images
                    .iter()
                    .find(|i| &i.monitor == monitor)
                    .or(images.iter().find(|i| i.monitor == WILDCARD))
                    .map(|image| (monitor.clone(), image.clone()))
            })
            .collect()
    }

    /// A wildcard request does not replace a running wildcard entry in hyprpaper, so
    /// outputs are addressed by name. Unchanged ones keep what they are showing, which
    /// matters for Fill: a repeated request would turn it into Cover.
    fn apply_images(&mut self, from: &[Image], to: &[Image]) -> Result<(), String> {
        let before = self.targets(from);
        let changed = self
            .targets(to)
            .into_iter()
            .filter(|target| !before.contains(target))
            .collect::<Vec<_>>();
        for (monitor, image) in &changed {
            self.desktop.apply_image(monitor, &image.path, &image.fit)?;
        }
        self.wait_for_images(&changed)
    }

    /// Each output decodes its image asynchronously before reporting it, and a new
    /// hyprpaper needs a moment before it answers at all.
    fn wait_for_images(&mut self, targets: &[(String, Image)]) -> Result<(), String> {
        if targets.is_empty() {
            return Ok(());
        }
        let mut last = "hyprpaper did not report the new image".to_owned();
        for attempt in 0..48 {
            match self.desktop.active_images() {
                Ok(active)
                    if targets
                        .iter()
                        .all(|(monitor, image)| active.get(monitor) == Some(&image.path)) =>
                {
                    self.active = active;
                    return Ok(());
                }
                Ok(_) => {}
                Err(error) => last = error,
            }
            if attempt < 47 {
                thread::sleep(Duration::from_millis(250));
            }
        }
        Err(last)
    }

    fn restart_hyprpaper(&mut self, images: &[Image]) -> Result<(), String> {
        self.desktop.restart_hyprpaper(&self.paths.hyprpaper)?;
        let targets = self.targets(images);
        self.wait_for_images(&targets)
    }

    fn write_unit(&self, video: &Video) -> Result<(), String> {
        atomic_write(&self.unit_path(), video::render_unit(video).as_bytes())?;
        self.desktop.reload_units()
    }

    fn stop_players(&self) -> Result<(), String> {
        for (pid, _) in self.desktop.other_players() {
            self.desktop.stop_process(pid);
        }
        Ok(())
    }

    fn apply_kind(&mut self, previous: &Saved, next: &Saved) -> Result<(), String> {
        if next.kind == "video" {
            let video = next.video.as_ref().ok_or("Choose a video first")?;
            if previous.kind != "video" || previous.video.as_ref() != Some(video) {
                self.stop_players()?;
                self.write_unit(video)?;
                self.desktop.start_unit()?;
            } else if !self.desktop.unit_active() {
                self.desktop.start_unit()?;
            }
            return Ok(());
        }
        if self.desktop.unit_enabled()? || self.desktop.unit_active() {
            self.desktop.stop_unit()?;
        }
        self.stop_players()?;
        if !self.desktop.other_players().is_empty() {
            return Err("Another mpvpaper process did not stop".into());
        }
        Ok(())
    }

    fn render_hyprpaper(&self, next: &Saved) -> String {
        HyprpaperConfig {
            images: next.images.clone(),
            splash: next.splash.clone(),
            comments: self.comments.clone(),
        }
        .render()
    }

    /// The first rewrite of a user's file keeps its original bytes alongside it.
    fn write_hyprpaper(&self, next: &Saved) -> Result<(), String> {
        let path = &self.paths.hyprpaper;
        if path.exists() {
            let backup = path.with_extension("conf.remya-backup");
            if !backup.exists() {
                fs::copy(path, &backup).map_err(|e| format!("{}: {e}", backup.display()))?;
            }
        }
        atomic_write(path, self.render_hyprpaper(next).as_bytes())
    }

    /// Applies `next`, verifies it, and only then saves it. Failure restores what
    /// was changed and keeps the last valid saved configuration.
    pub(super) fn commit(&mut self, previous: Saved, next: Saved) -> Result<(), String> {
        validate(&next)?;
        let before = fs::read(&self.paths.hyprpaper).ok();
        let file_changed = previous.images != next.images || previous.splash != next.splash;
        let images_changed = previous.images != next.images;
        let required = needs_restart(&previous, &next);
        // A video hides hyprpaper, so nothing blanks when it restarts underneath one.
        let leaving_video = previous.kind == "video" && next.kind == "image";
        let restart = next.kind == "image" && (required || (leaving_video && self.restart_pending));
        let mut kind_attempted = false;
        let result = (|| {
            if file_changed {
                self.write_hyprpaper(&next)?;
            }
            if restart {
                self.restart_hyprpaper(&next.images)?;
            } else if images_changed {
                self.apply_images(&previous.images, &next.images)?;
            }
            kind_attempted = true;
            self.apply_kind(&previous, &next)?;
            self.persist(&next)
        })();
        if let Err(error) = result {
            let mut message = error;
            if file_changed {
                let restored = match &before {
                    Some(bytes) => atomic_write(&self.paths.hyprpaper, bytes),
                    None => fs::remove_file(&self.paths.hyprpaper).map_err(|e| e.to_string()),
                };
                if let Err(failure) = restored {
                    message = format!("{message}; hyprpaper.conf was not restored: {failure}");
                    self.restore_failed = true;
                }
            }
            let reverted = if restart {
                self.restart_hyprpaper(&previous.images)
            } else if images_changed {
                self.apply_images(&next.images, &previous.images)
            } else {
                Ok(())
            };
            if let Err(failure) = reverted {
                message = format!("{message}; the previous image was not restored: {failure}");
                self.restore_failed = true;
            }
            if kind_attempted
                && (previous.kind != next.kind
                    || (previous.kind == "video" && previous.video != next.video))
                && let Err(failure) = self.apply_kind(&next, &previous)
            {
                message = format!("{message}; the previous background was not restored: {failure}");
                self.restore_failed = true;
            }
            let _ = self.refresh_snapshot(false);
            self.operation_error = Some(message.clone());
            return Err(message);
        }
        self.restart_pending = next.kind == "video" && (required || self.restart_pending);
        self.saved = Some(next);
        self.restore_failed = false;
        self.operation_error = None;
        let refreshed = self.refresh();
        self.collect_copies();
        refreshed
    }

    fn collect_copies(&self) {
        let keep = self.referenced_paths();
        media::collect_garbage(&self.paths.media, &keep);
    }
}
