use remya_auto_brightness::source::{camera, daylight, sensor};
use std::time::Instant;

fn main() {
    for (name, availability) in [
        ("Sensor", sensor::availability()),
        ("Daylight", daylight::availability()),
        ("Camera", camera::availability()),
    ] {
        println!("{name}: {availability:?}");
    }
    if std::env::args().nth(1).as_deref() == Some("camera") {
        let recovery = tempfile::tempdir().expect("Cannot create recovery directory");
        let path = recovery.keep().join("camera.json");
        let start = Instant::now();
        println!(
            "Camera result: {:?}, duration: {:?}",
            camera::measure(&path),
            start.elapsed()
        );
        if !path.exists() {
            let _ = std::fs::remove_dir(path.parent().unwrap());
        } else {
            eprintln!("Camera recovery record: {}", path.display());
        }
    }
}
