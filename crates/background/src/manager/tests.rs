use super::requests::target_request;
use super::*;
use crate::accent;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Fake {
    active: BTreeMap<String, String>,
    enabled: bool,
    running: bool,
    players: Vec<(u32, Vec<String>)>,
    fail_apply: bool,
    fail_unit: bool,
    fail_restart: bool,
    restarts: usize,
    fail_sample: bool,
    applied: Vec<String>,
    pixels: Vec<u8>,
}
#[derive(Clone, Default)]
struct FakeDesktop(Arc<Mutex<Fake>>);
impl Desktop for FakeDesktop {
    fn monitors(&self) -> Result<Vec<String>, String> {
        Ok(vec!["DP-1".into(), "DP-2".into()])
    }
    fn apply_image(&self, monitor: &str, path: &str, fit: &str) -> Result<(), String> {
        let mut fake = self.0.lock().unwrap();
        if fake.fail_apply {
            return Err("hyprpaper is not running".into());
        }
        fake.applied.push(format!("{monitor},{path},{fit}"));
        fake.active.insert(monitor.into(), path.into());
        Ok(())
    }
    fn active_images(&self) -> Result<BTreeMap<String, String>, String> {
        Ok(self.0.lock().unwrap().active.clone())
    }
    fn layers(&self) -> Result<Value, String> {
        Ok(json!({}))
    }
    fn reload_units(&self) -> Result<(), String> {
        Ok(())
    }
    fn unit_enabled(&self) -> Result<bool, String> {
        Ok(self.0.lock().unwrap().enabled)
    }
    fn unit_active(&self) -> bool {
        self.0.lock().unwrap().running
    }
    fn start_unit(&self) -> Result<(), String> {
        let mut fake = self.0.lock().unwrap();
        if fake.fail_unit {
            return Err("mpvpaper did not keep running".into());
        }
        fake.enabled = true;
        fake.running = true;
        Ok(())
    }
    fn stop_unit(&self) -> Result<(), String> {
        let mut fake = self.0.lock().unwrap();
        fake.enabled = false;
        fake.running = false;
        Ok(())
    }
    fn other_players(&self) -> Vec<(u32, Vec<String>)> {
        self.0.lock().unwrap().players.clone()
    }
    fn stop_process(&self, pid: u32) {
        self.0.lock().unwrap().players.retain(|(p, _)| *p != pid);
    }
    fn restart_hyprpaper(&self, config: &Path) -> Result<(), String> {
        let mut fake = self.0.lock().unwrap();
        fake.restarts += 1;
        // Rolling back after a failure must still be able to restore the old file.
        if fake.fail_restart {
            fake.fail_restart = false;
            return Err("hyprpaper did not stop".into());
        }
        let text = fs::read_to_string(config).unwrap_or_default();
        let images = hyprpaper::parse(&text, None).unwrap().images;
        fake.active.clear();
        for monitor in ["DP-1", "DP-2"] {
            if let Some(image) = images
                .iter()
                .find(|i| i.monitor == monitor)
                .or(images.iter().find(|i| i.monitor == WILDCARD))
            {
                fake.active.insert(monitor.into(), image.path.clone());
            }
        }
        Ok(())
    }
    fn mime_type(&self, path: &Path) -> Result<String, String> {
        Ok(match path.extension().and_then(|e| e.to_str()) {
            Some("png") => "image/png",
            Some("mp4") => "video/mp4",
            _ => "text/plain",
        }
        .into())
    }
    fn sample_pixels(&self, _: &str) -> Result<Vec<u8>, String> {
        let fake = self.0.lock().unwrap();
        if fake.fail_sample {
            return Err("ffmpeg failed".into());
        }
        Ok(fake.pixels.clone())
    }
    fn write_preview(&self, _: &str, output: &Path) -> Result<(), String> {
        fs::write(output, b"png").map_err(|e| e.to_string())
    }
}

struct Setup {
    root: tempfile::TempDir,
    fake: FakeDesktop,
    manager: BackgroundManager<FakeDesktop>,
}

fn setup(conf: Option<&str>) -> Setup {
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name);
    if let Some(conf) = conf {
        fs::write(path("hyprpaper.conf"), conf).unwrap();
    }
    fs::create_dir(path("units")).unwrap();
    let fake = FakeDesktop::default();
    fake.0.lock().unwrap().pixels = [30, 90, 220, 255].repeat(32);
    let manager = BackgroundManager::new(
        fake.clone(),
        Paths {
            config: path("background.toml"),
            accent: path("accent.toml"),
            media: path("backgrounds"),
            cache: path("previews"),
            hyprpaper: path("hyprpaper.conf"),
            units: path("units"),
            home: None,
        },
    );
    Setup {
        root,
        fake,
        manager,
    }
}

fn source(setup: &Setup, name: &str) -> String {
    let file = setup.root.path().join(name);
    fs::write(&file, name.as_bytes()).unwrap();
    file.to_str().unwrap().to_owned()
}

fn file(setup: &Setup, name: &str) -> String {
    fs::read_to_string(setup.root.path().join(name)).unwrap()
}

const WALLPAPER: &str =
    "wallpaper {\n    monitor = *\n    path = /old.png\n    fit_mode = tile\n}\n";

#[test]
fn first_use_records_the_system_and_applies_nothing() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.refresh().unwrap();
    let state = s.manager.state();
    assert_eq!(state["saved"]["images"][0]["path"], "/old.png");
    assert_eq!(state["conflict"], false);
    assert!(s.fake.0.lock().unwrap().applied.is_empty());
    assert_eq!(file(&s, "hyprpaper.conf"), WALLPAPER);
    assert!(!s.root.path().join("background.toml").exists());
    s.manager.manage().unwrap();
    assert!(file(&s, "background.toml").contains("/old.png"));
}

#[test]
fn detection_failure_leaves_configuration_uninitialized() {
    let mut s = setup(Some("source = x\n"));
    assert!(s.manager.refresh().is_err());
    let state = s.manager.state();
    assert_eq!(state["initialized"], false);
    assert!(state["write_blocked"].as_str().unwrap().contains("source"));
    assert!(!s.root.path().join("background.toml").exists());
    assert_eq!(file(&s, "hyprpaper.conf"), "source = x\n");
}

#[test]
fn a_selected_image_is_copied_and_only_the_copy_is_referenced() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.refresh().unwrap();
    let picked = source(&s, "picked.png");
    s.manager.set(FILE, &picked).unwrap();
    fs::remove_file(&picked).unwrap();
    let conf = file(&s, "hyprpaper.conf");
    let saved = file(&s, "background.toml");
    let copy = s.manager.state()["saved"]["images"][0]["path"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(copy.contains("/backgrounds/") && copy.ends_with("-picked.png"));
    assert!(Path::new(&copy).exists());
    assert!(!conf.contains(&picked) && !saved.contains(&picked));
    assert!(conf.contains(&copy));
    assert_eq!(s.fake.0.lock().unwrap().active["DP-1"], copy);
    assert_eq!(s.fake.0.lock().unwrap().active["DP-2"], copy);
    // The inherited fit survives and the original file is kept as a backup.
    assert!(conf.contains("fit_mode = tile"));
    assert_eq!(file(&s, "hyprpaper.conf.remya-backup"), WALLPAPER);
    assert_eq!(s.manager.state()["conflict"], false);
}

#[test]
fn per_display_images_coexist_and_all_displays_replaces_them() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.refresh().unwrap();
    let one = source(&s, "one.png");
    let request = json!({"path": one, "display": "DP-2"}).to_string();
    s.manager.set(FILE, &request).unwrap();
    let state = s.manager.state();
    assert_eq!(state["saved"]["images"].as_array().unwrap().len(), 2);
    // Only the chosen display is addressed; the other keeps what it shows.
    assert!(
        s.fake
            .0
            .lock()
            .unwrap()
            .applied
            .iter()
            .all(|a| a.starts_with("DP-2,"))
    );
    s.manager
        .set(FIT, &json!({"fit":"contain","display":"DP-2"}).to_string())
        .unwrap();
    assert_eq!(s.manager.state()["saved"]["images"][1]["fit"], "contain");
    let all = source(&s, "all.png");
    s.manager.set(FILE, &all).unwrap();
    assert_eq!(
        s.manager.state()["saved"]["images"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(
        s.manager
            .set(FILE, &json!({"path": all, "display":"HDMI-9"}).to_string())
            .is_err()
    );
}

#[test]
fn video_runs_in_the_managed_unit_and_image_is_restored_when_switching_back() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.refresh().unwrap();
    assert!(
        s.manager
            .set(KIND, "video")
            .unwrap_err()
            .starts_with("InvalidArgument")
    );
    let clip = source(&s, "clip.mp4");
    s.manager.set(FILE, &clip).unwrap();
    let unit = file(&s, &format!("units/{UNIT}"));
    assert!(unit.contains("-clip.mp4") && !unit.contains(&clip));
    assert_eq!(s.manager.state()["saved"]["kind"], "video");
    assert!(s.fake.0.lock().unwrap().running);
    assert_eq!(file(&s, "hyprpaper.conf"), WALLPAPER);
    assert!(s.manager.set(FIT, "tile").unwrap_err().contains("cover"));
    s.manager.set(FIT, "fill").unwrap();
    assert!(file(&s, &format!("units/{UNIT}")).contains("keepaspect=no"));
    s.manager.set(PAUSE, "pause").unwrap();
    assert!(file(&s, &format!("units/{UNIT}")).contains("--auto-pause"));
    s.manager.set(KIND, "image").unwrap();
    assert!(!s.fake.0.lock().unwrap().enabled);
    // The video stays remembered and switching back needs no new selection.
    assert_eq!(s.manager.state()["conflict"], false);
    s.manager.set(KIND, "video").unwrap();
    assert!(s.fake.0.lock().unwrap().running);
}

#[test]
fn choosing_an_image_stops_other_mpvpaper_processes() {
    let mut s = setup(Some(WALLPAPER));
    s.fake.0.lock().unwrap().players =
        vec![(7, ["mpvpaper", "DP-1", "/v.mp4"].map(String::from).to_vec())];
    s.manager.refresh().unwrap();
    let state = s.manager.state();
    assert_eq!(state["saved"]["kind"], "video");
    assert!(
        state["warnings"][0]
            .as_str()
            .unwrap()
            .contains("Another program")
    );
    s.manager.set(KIND, "image").unwrap();
    assert!(s.fake.0.lock().unwrap().players.is_empty());
}

#[test]
fn failed_application_restores_files_and_retains_the_saved_configuration() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.refresh().unwrap();
    s.manager.manage().unwrap();
    let saved = file(&s, "background.toml");
    s.fake.0.lock().unwrap().fail_apply = true;
    let picked = source(&s, "picked.png");
    assert!(
        s.manager
            .set(FILE, &picked)
            .unwrap_err()
            .contains("not running")
    );
    assert_eq!(file(&s, "hyprpaper.conf"), WALLPAPER);
    assert_eq!(file(&s, "background.toml"), saved);
    assert!(s.manager.error().unwrap().contains("not running"));
    s.fake.0.lock().unwrap().fail_apply = false;

    s.fake.0.lock().unwrap().fail_unit = true;
    let clip = source(&s, "clip.mp4");
    assert!(s.manager.set(FILE, &clip).is_err());
    assert_eq!(file(&s, "background.toml"), saved);
    assert_eq!(s.manager.state()["saved"]["kind"], "image");
}

#[test]
fn external_wallpaper_changes_update_only_saved_preferences() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.manage().unwrap();
    let conf = s.root.path().join("hyprpaper.conf");
    let edited = WALLPAPER.replace("/old.png", "/edited.png");
    fs::write(&conf, &edited).unwrap();
    s.manager.refresh().unwrap();
    assert_eq!(s.manager.state()["conflict"], false);
    assert_eq!(
        s.manager.state()["saved"]["images"][0]["path"],
        "/edited.png"
    );
    assert!(file(&s, "background.toml").contains("/edited.png"));
    assert_eq!(file(&s, "hyprpaper.conf"), edited);
    let fake = s.fake.0.lock().unwrap();
    assert!(fake.applied.is_empty());
    assert_eq!(fake.restarts, 0);
}

#[test]
fn unobserved_video_and_disconnected_image_preferences_are_preserved() {
    let text =
        format!("{WALLPAPER}wallpaper {{\n    monitor = DP-3\n    path = /last-display.png\n}}\n");
    let mut s = setup(Some(&text));
    s.manager.manage().unwrap();
    let mut saved = s.manager.saved.clone().unwrap();
    saved.video = Some(Video {
        path: "/remembered.mp4".into(),
        fit: "fill".into(),
        pause: "pause".into(),
    });
    s.manager.persist(&saved).unwrap();
    let edited = WALLPAPER.replace("/old.png", "/edited.png");
    fs::write(s.root.path().join("hyprpaper.conf"), &edited).unwrap();
    s.fake.0.lock().unwrap().players = vec![
        (7, ["mpvpaper", "DP-1", "/v.mp4"].map(String::from).to_vec()),
        (8, ["mpvpaper", "DP-2", "/w.mp4"].map(String::from).to_vec()),
    ];
    s.manager.refresh().unwrap();
    let saved: Saved = toml::from_str(&file(&s, "background.toml")).unwrap();
    assert_eq!(saved.kind, "image");
    assert_eq!(saved.video.unwrap().path, "/remembered.mp4");
    assert_eq!(saved.images[0].path, "/edited.png");
    assert_eq!(saved.images[1].path, "/last-display.png");
}

#[test]
fn changed_managed_video_unit_updates_saved_video_without_restarting() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.manage().unwrap();
    let video = Video {
        path: "/picked.mp4".into(),
        fit: "fill".into(),
        pause: "pause".into(),
    };
    let unit = video::render_unit(&video);
    fs::write(s.manager.unit_path(), &unit).unwrap();
    s.fake.0.lock().unwrap().enabled = true;

    s.manager.refresh().unwrap();
    let saved: Saved = toml::from_str(&file(&s, "background.toml")).unwrap();
    assert_eq!(saved.kind, "video");
    assert_eq!(saved.video, Some(video));
    assert_eq!(s.manager.state()["conflict"], false);
    assert!(!s.fake.0.lock().unwrap().running);
    assert_eq!(fs::read_to_string(s.manager.unit_path()).unwrap(), unit);
    assert_eq!(file(&s, "hyprpaper.conf"), WALLPAPER);
}

#[test]
fn replaced_copies_are_removed_but_a_remembered_video_stays() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.refresh().unwrap();
    s.manager.set(FILE, &source(&s, "clip.mp4")).unwrap();
    s.manager.set(FILE, &source(&s, "one.png")).unwrap();
    let first = s.manager.state()["saved"]["images"][0]["path"]
        .as_str()
        .unwrap()
        .to_owned();
    s.manager.set(FILE, &source(&s, "two.png")).unwrap();
    assert!(!Path::new(&first).exists());
    let names = fs::read_dir(s.root.path().join("backgrounds"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names.iter().any(|n| n.ends_with("-clip.mp4")));
}

#[test]
fn splash_is_validated_and_written_without_touching_images() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.refresh().unwrap();
    s.manager.set(SPLASH, "false").unwrap();
    s.manager.set(SPLASH_OFFSET, "40").unwrap();
    s.manager.set(SPLASH_OPACITY, "0.25").unwrap();
    let conf = file(&s, "hyprpaper.conf");
    assert!(conf.contains("splash = false") && conf.contains("splash_offset = 40"));
    assert!(conf.contains("/old.png"));
    assert!(s.fake.0.lock().unwrap().applied.is_empty());
    assert_eq!(s.fake.0.lock().unwrap().restarts, 3);
    for (id, bad) in [(SPLASH, "x"), (SPLASH_OFFSET, "-1"), (SPLASH_OPACITY, "2")] {
        assert!(
            s.manager
                .set(id, bad)
                .unwrap_err()
                .starts_with("InvalidArgument")
        );
    }
    assert!(s.manager.set(DISPLAY, "DP-1").is_err());
}

#[test]
fn only_changes_ipc_cannot_apply_restart_hyprpaper() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.refresh().unwrap();
    let restarts = |s: &Setup| s.fake.0.lock().unwrap().restarts;
    s.manager.set(FILE, &source(&s, "one.png")).unwrap();
    s.manager.set(FIT, "contain").unwrap();
    assert_eq!(restarts(&s), 0);
    assert_eq!(s.fake.0.lock().unwrap().applied.len(), 4);

    s.manager.set(FIT, "fill").unwrap();
    assert_eq!(restarts(&s), 1);
    assert_eq!(s.fake.0.lock().unwrap().applied.len(), 4);
    s.manager.set(SPLASH, "false").unwrap();
    assert_eq!(restarts(&s), 2);

    // Changing one display leaves the other's Fill alone; IPC would make it Cover.
    s.manager
        .set(FIT, &json!({"fit":"cover","display":"DP-2"}).to_string())
        .unwrap();
    assert_eq!(restarts(&s), 2);
    let applied = s.fake.0.lock().unwrap().applied.clone();
    assert!(applied.last().unwrap().starts_with("DP-2,"));
    assert_eq!(applied.len(), 5);
}

#[test]
fn a_restart_waits_while_a_video_covers_hyprpaper() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.refresh().unwrap();
    s.manager.set(FILE, &source(&s, "clip.mp4")).unwrap();
    s.manager.set(SPLASH, "false").unwrap();
    assert_eq!(s.fake.0.lock().unwrap().restarts, 0);
    assert!(file(&s, "hyprpaper.conf").contains("splash = false"));
    s.manager.set(KIND, "image").unwrap();
    assert_eq!(s.fake.0.lock().unwrap().restarts, 1);
    s.manager.set(KIND, "video").unwrap();
    s.manager.set(KIND, "image").unwrap();
    assert_eq!(s.fake.0.lock().unwrap().restarts, 1);
}

#[test]
fn a_failed_restart_restores_the_file_and_the_running_wallpaper() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.refresh().unwrap();
    s.manager.manage().unwrap();
    let saved = file(&s, "background.toml");
    s.fake.0.lock().unwrap().fail_restart = true;
    assert!(
        s.manager
            .set(SPLASH, "false")
            .unwrap_err()
            .contains("did not stop")
    );
    assert_eq!(file(&s, "hyprpaper.conf"), WALLPAPER);
    assert_eq!(file(&s, "background.toml"), saved);
    assert_eq!(s.fake.0.lock().unwrap().restarts, 2);
    assert_eq!(s.fake.0.lock().unwrap().active["DP-1"], "/old.png");
    assert!(s.manager.error().unwrap().contains("did not stop"));
}

#[test]
fn accent_follows_the_background_and_keeps_its_color_on_failure() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.refresh().unwrap();
    assert_eq!(s.manager.accent_state()["color"], accent::DEFAULT_COLOR);
    assert!(!s.root.path().join("accent.toml").exists());

    s.manager.set_accent(ACCENT_COLOR, "#a1b2c3").unwrap();
    assert_eq!(s.manager.accent_state()["color"], "#A1B2C3");
    assert!(s.manager.set_accent(ACCENT_COLOR, "red").is_err());

    s.manager.set_accent(ACCENT_SOURCE, "background").unwrap();
    let sampled = s.manager.accent_state()["color"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(sampled, "#A1B2C3");

    s.fake.0.lock().unwrap().pixels = [220, 60, 30, 255].repeat(32);
    s.manager.set(FILE, &source(&s, "red.png")).unwrap();
    let resampled = s.manager.accent_state()["color"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(resampled, sampled);

    s.fake.0.lock().unwrap().fail_sample = true;
    s.manager.set(FILE, &source(&s, "other.png")).unwrap();
    let state = s.manager.accent_state();
    assert_eq!(state["color"], resampled.as_str());
    assert!(state["error"].as_str().unwrap().contains("ffmpeg"));
    assert!(s.manager.set_accent(ACCENT_SOURCE, "other").is_err());
}

#[test]
fn unsupported_files_are_rejected_before_anything_changes() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.refresh().unwrap();
    let note = source(&s, "note.txt");
    assert!(
        s.manager
            .set(FILE, &note)
            .unwrap_err()
            .contains("Unsupported")
    );
    assert!(s.manager.set(FILE, "relative.png").is_err());
    assert!(s.manager.set(FILE, "/does/not/exist.png").is_err());
    assert!(!s.root.path().join("backgrounds").exists());
}

#[test]
fn requests_accept_bare_values_and_strict_objects() {
    let one = |d: &str| vec![d.to_owned()];
    assert_eq!(
        target_request("/a", "path").unwrap(),
        ("/a".into(), one("*"))
    );
    assert_eq!(
        target_request(r#"{"path":"/a","display":"DP-1"}"#, "path").unwrap(),
        ("/a".into(), one("DP-1"))
    );
    assert_eq!(
        target_request(r#"{"path":"/a","display":["DP-1","DP-2"]}"#, "path")
            .unwrap()
            .1,
        ["DP-1", "DP-2"]
    );
    for bad in [
        r#"{"path":"/a","other":1}"#,
        r#"{"display":"DP-1"}"#,
        r#"{"path":"/a","display":[]}"#,
        r#"{"path":"/a","display":["*","DP-1"]}"#,
        r#"{"path":"/a","display":[1]}"#,
        r#"{"path":"/a","display":1}"#,
    ] {
        assert!(target_request(bad, "path").is_err(), "{bad}");
    }
}

#[test]
fn a_group_of_displays_changes_together() {
    let mut s = setup(Some(WALLPAPER));
    s.manager.refresh().unwrap();
    let group = json!(["DP-1", "DP-2"]);
    let one = source(&s, "one.png");
    s.manager
        .set(FILE, &json!({"path": one, "display": group}).to_string())
        .unwrap();
    let state = s.manager.state();
    let images = state["saved"]["images"].as_array().unwrap();
    assert_eq!(images.len(), 3);
    assert_eq!(images[1]["path"], images[2]["path"]);
    // Each display keeps the fit it was already using.
    assert_eq!(images[1]["fit"], "tile");
    s.manager
        .set(FIT, &json!({"fit":"contain","display":group}).to_string())
        .unwrap();
    let state = s.manager.state();
    let images = state["saved"]["images"].as_array().unwrap();
    assert_eq!(images[0]["fit"], "tile");
    assert_eq!(images[1]["fit"], "contain");
    assert_eq!(images[2]["fit"], "contain");
    let bad = json!({"fit":"cover","display":["DP-1","HDMI-9"]}).to_string();
    assert!(
        s.manager
            .set(FIT, &bad)
            .unwrap_err()
            .contains("Unknown display")
    );
}
