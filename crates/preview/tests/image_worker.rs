use std::io::{Cursor, Seek, Write};
use std::process::{Command, Output, Stdio};

use image::{DynamicImage, ImageFormat};

const EDGE: u32 = 32;
const CHILD: &str = "REMYA_PREVIEW_WORKER_TEST";
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

#[test]
fn image_worker_protocol() {
    if std::env::var(CHILD).as_deref() == Ok("1") {
        remya_preview::image_worker(EDGE);
    }

    let failure = run_worker(b"invalid image");
    assert_eq!(failure.status.code(), Some(1));
    for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
        let mut input = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(128, 64)
            .write_to(&mut input, format)
            .unwrap();
        let success = run_worker(input.get_ref());
        assert!(success.status.success(), "{format:?}: {success:?}");
        // Libtest writes its own header to stdout before entering the worker.
        let worker_output = success
            .stdout
            .strip_prefix(failure.stdout.as_slice())
            .unwrap();
        let (dimensions, png) = worker_output.split_at(8);
        assert_eq!(u32::from_be_bytes(dimensions[..4].try_into().unwrap()), 128);
        assert_eq!(u32::from_be_bytes(dimensions[4..].try_into().unwrap()), 64);
        assert!(png.starts_with(PNG_SIGNATURE));
        let thumbnail = image::load_from_memory_with_format(png, ImageFormat::Png).unwrap();
        assert_eq!((thumbnail.width(), thumbnail.height()), (EDGE, EDGE / 2));
    }
}

fn run_worker(input: &[u8]) -> Output {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(input).unwrap();
    file.rewind().unwrap();
    Command::new(std::env::current_exe().unwrap())
        .args([
            "image_worker_protocol",
            "--exact",
            "--nocapture",
            "--format=terse",
        ])
        .env(CHILD, "1")
        .stdin(Stdio::from(file))
        .output()
        .unwrap()
}
