use std::fs;
use std::io::{Cursor, Seek, Write};
use std::process::{Command, Output, Stdio};

use base64::{Engine, engine::general_purpose::STANDARD};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};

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
    let raster = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        128,
        64,
        image::Rgb([9, 40, 91]),
    ));
    for format in [
        ImageFormat::Bmp,
        ImageFormat::Gif,
        ImageFormat::Ico,
        ImageFormat::Jpeg,
        ImageFormat::Png,
        ImageFormat::WebP,
    ] {
        let image = if format == ImageFormat::Ico {
            DynamicImage::ImageRgba8(raster.to_rgba8())
        } else {
            raster.clone()
        };
        let thumbnail = preview(&encode(&image, format), &failure.stdout, (128, 64));
        assert_eq!((thumbnail.width(), thumbnail.height()), (EDGE, EDGE / 2));
        if format != ImageFormat::Jpeg {
            assert_eq!(*thumbnail.get_pixel(10, 10), Rgba([9, 40, 91, 255]));
        }
    }

    let tmp = tempfile::tempdir().unwrap();
    let external_image = tmp.path().join("image.png");
    let embedded = encode(&raster, ImageFormat::Png);
    fs::write(&external_image, &embedded).unwrap();
    let svg = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
        <!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">
        <svg xmlns="http://www.w3.org/2000/svg" width="128" height="64">
            <rect width="32" height="64" fill="red"/>
            <image x="32" width="32" height="64" href="data:image/png;base64,{}"/>
            <image x="64" width="64" height="64" href="{}"/>
        </svg>"#,
        STANDARD.encode(embedded),
        external_image.display(),
    );
    let thumb = preview(svg.as_bytes(), &failure.stdout, (128, 64));
    assert_eq!(thumb.dimensions(), (EDGE, EDGE / 2));
    assert_eq!(*thumb.get_pixel(4, 8), Rgba([255, 0, 0, 255]));
    assert_eq!(*thumb.get_pixel(12, 8), Rgba([9, 40, 91, 255]));
    assert_eq!(*thumb.get_pixel(24, 8), Rgba([0, 0, 0, 0]));

    let external_xml = tmp.path().join("external.xml");
    fs::write(
        &external_xml,
        r#"<rect width="128" height="64" fill="red"/>"#,
    )
    .unwrap();
    let external_entity = format!(
        r#"<!DOCTYPE svg [<!ENTITY external SYSTEM "file://{}">]>
        <svg xmlns="http://www.w3.org/2000/svg" width="128" height="64">&external;</svg>"#,
        external_xml.display()
    );
    for input in [
        r#"<svg xmlns="http://www.w3.org/2000/svg"><rect></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="80000" height="50000"/>"#,
        &external_entity,
    ] {
        let malformed = run_worker(input.as_bytes());
        assert_eq!(malformed.status.code(), Some(1), "{input}");
        assert_eq!(malformed.stdout, failure.stdout, "{input}");
    }
}

fn encode(image: &DynamicImage, format: ImageFormat) -> Vec<u8> {
    let mut buffer = Cursor::new(Vec::new());
    image.write_to(&mut buffer, format).unwrap();
    buffer.into_inner()
}

fn preview(input: &[u8], harness_output: &[u8], expected: (u32, u32)) -> RgbaImage {
    let success = run_worker(input);
    assert!(success.status.success(), "{success:?}");
    // Libtest writes its own header to stdout before entering the worker.
    let worker_output = success.stdout.strip_prefix(harness_output).unwrap();
    let (dimensions, png) = worker_output.split_at(8);
    assert_eq!(
        u32::from_be_bytes(dimensions[..4].try_into().unwrap()),
        expected.0
    );
    assert_eq!(
        u32::from_be_bytes(dimensions[4..].try_into().unwrap()),
        expected.1
    );
    assert!(png.starts_with(PNG_SIGNATURE));
    image::load_from_memory_with_format(png, ImageFormat::Png)
        .unwrap()
        .into_rgba8()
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
