use std::fs::File;
use std::io::{self, BufReader, Cursor, Seek, Write};
use std::os::fd::AsFd;
use std::time::Duration;

use image::{ImageFormat, ImageReader};
use rustix::process::{Resource, Rlimit, setrlimit};

/// Runs in a dedicated child process and exits after decoding an image from
/// standard input, which must be a seekable regular file.
/// On success, standard output contains the original width and height as two
/// big-endian `u32` values, followed by a PNG thumbnail bounded by `edge`.
/// CPU, memory, wall-clock time, and pixel limits protect the caller from
/// excessive resource use while decoding.
pub fn image_worker(edge: u32) -> ! {
    // A stalled decoder or read must not hold the caller indefinitely.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(4));
        std::process::exit(1)
    });
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        for (resource, limit) in [(Resource::Cpu, 2), (Resource::As, 256 << 20)] {
            setrlimit(
                resource,
                Rlimit {
                    current: Some(limit),
                    maximum: Some(limit),
                },
            )?;
        }
        let mut file = File::from(io::stdin().as_fd().try_clone_to_owned()?);
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() > 512 << 20 {
            return Err("Image too large".into());
        }
        let input = ImageReader::new(BufReader::new(&file)).with_guessed_format()?;
        if !matches!(
            input.format(),
            Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
        ) {
            return Err("Unsupported format".into());
        }
        let (width, height) = input.into_dimensions()?;
        if u64::from(width) * u64::from(height) > 40_000_000 || width > 32768 || height > 32768 {
            return Err("Image too large".into());
        }
        file.rewind()?;
        let image = ImageReader::new(BufReader::new(file))
            .with_guessed_format()?
            .decode()?
            .thumbnail(edge, edge);
        let mut png = Cursor::new(Vec::new());
        image.write_to(&mut png, ImageFormat::Png)?;
        let mut out = io::stdout().lock();
        out.write_all(&width.to_be_bytes())?;
        out.write_all(&height.to_be_bytes())?;
        out.write_all(png.get_ref())?;
        Ok(())
    })();
    std::process::exit(if result.is_ok() { 0 } else { 1 })
}
