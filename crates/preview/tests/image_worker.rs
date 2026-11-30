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

    let mut input = Cursor::new(Vec::new());
    DynamicImage::new_rgb8(128, 64)
        .write_to(&mut input, ImageFormat::Png)
        .unwrap();
    let success = run_worker(input.get_ref());
    assert!(success.status.success(), "{success:?}");
    // Libtest writes its own header to stdout before entering the worker.
    let png_start = success
        .stdout
        .windows(PNG_SIGNATURE.len())
        .position(|bytes| bytes == PNG_SIGNATURE)
        .unwrap();
    let (harness, dimensions) = success.stdout[..png_start].split_at(png_start - 8);
    assert_eq!(u32::from_be_bytes(dimensions[..4].try_into().unwrap()), 128);
    assert_eq!(u32::from_be_bytes(dimensions[4..].try_into().unwrap()), 64);
    let thumbnail =
        image::load_from_memory_with_format(&success.stdout[png_start..], ImageFormat::Png)
            .unwrap();
    assert_eq!((thumbnail.width(), thumbnail.height()), (EDGE, EDGE / 2));

    let failure = run_worker(b"invalid image");
    assert_eq!(failure.status.code(), Some(1));
    assert_eq!(failure.stdout, harness);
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
