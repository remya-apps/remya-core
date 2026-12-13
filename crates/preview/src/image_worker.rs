use std::error::Error;
use std::fs::File;
use std::io::{self, BufReader, Cursor, Read, Seek, Write};
use std::os::fd::AsFd;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use base64::{Engine, engine::general_purpose::STANDARD};
use image::{ImageFormat, ImageReader};
use resvg::{tiny_skia, usvg};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::{Pid, PidfdFlags, Resource, Rlimit, pidfd_open, setrlimit};

const MAX_OUTPUT_BYTES: usize = 512 << 10;
pub(super) const SVG_MAX_BYTES: u64 = 10 << 20;
/// Maximum width and height of a thumbnail accepted by the shared reader.
pub const THUMBNAIL_EDGE: u32 = 344;

pub(super) fn supported(format: Option<ImageFormat>) -> bool {
    matches!(
        format,
        Some(
            ImageFormat::Bmp
                | ImageFormat::Gif
                | ImageFormat::Ico
                | ImageFormat::Jpeg
                | ImageFormat::Png
                | ImageFormat::WebP
        )
    )
}

fn valid_dimensions(width: u32, height: u32) -> bool {
    (1..=32768).contains(&width)
        && (1..=32768).contains(&height)
        && u64::from(width) * u64::from(height) <= 40_000_000
}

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
    let result = (|| -> Result<(), Box<dyn Error>> {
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
        let edge = edge.clamp(1, THUMBNAIL_EDGE);
        let (width, height, png) = decode_thumbnail(&mut file, edge)?;
        if png.len() + 8 > MAX_OUTPUT_BYTES {
            return Err("Thumbnail too large".into());
        }
        let mut out = io::stdout().lock();
        out.write_all(&width.to_be_bytes())?;
        out.write_all(&height.to_be_bytes())?;
        out.write_all(&png)?;
        Ok(())
    })();
    std::process::exit(if result.is_ok() { 0 } else { 1 })
}

fn decode_thumbnail(file: &mut File, edge: u32) -> Result<(u32, u32, Vec<u8>), Box<dyn Error>> {
    let input = ImageReader::new(BufReader::new(&mut *file)).with_guessed_format()?;
    if !supported(input.format()) {
        file.rewind()?;
        return render_svg(file, edge);
    }
    let (width, height) = input.into_dimensions()?;
    if !valid_dimensions(width, height) {
        return Err("Image too large".into());
    }
    file.rewind()?;
    let mut image = ImageReader::new(BufReader::new(file))
        .with_guessed_format()?
        .decode()?
        .thumbnail(edge, edge);
    if image.color().bits_per_pixel() > 32 {
        image = image.into_rgba8().into();
    }
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png)?;
    Ok((width, height, png.into_inner()))
}

fn render_svg(file: &mut File, edge: u32) -> Result<(u32, u32, Vec<u8>), Box<dyn Error>> {
    let mut source = String::new();
    file.take(SVG_MAX_BYTES + 1).read_to_string(&mut source)?;
    if source.len() as u64 > SVG_MAX_BYTES {
        return Err("SVG too large".into());
    }

    let document = roxmltree::Document::parse_with_options(
        &source,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            entity_resolver: None,
            ..Default::default()
        },
    )?;
    let mut options = usvg::Options {
        font_family: "sans-serif".into(),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|mime, data, _| match mime {
                "image/gif" => Some(usvg::ImageKind::GIF(data)),
                "image/jpeg" | "image/jpg" => Some(usvg::ImageKind::JPEG(data)),
                "image/png" => Some(usvg::ImageKind::PNG(data)),
                "image/webp" => Some(usvg::ImageKind::WEBP(data)),
                _ => None,
            }),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    if document
        .descendants()
        .any(|node| node.has_tag_name(("http://www.w3.org/2000/svg", "text")))
    {
        load_svg_fonts(options.fontdb_mut());
    }
    let tree = usvg::Tree::from_xmltree(&document, &options)?;
    let size = tree.size();
    let (width, height) = size.to_int_size().dimensions();
    if !valid_dimensions(width, height) {
        return Err("SVG too large".into());
    }
    let scale = edge as f32 / size.width().max(size.height()).max(1.0);
    let thumb_width = ((size.width() * scale).round() as u32).clamp(1, edge);
    let thumb_height = ((size.height() * scale).round() as u32).clamp(1, edge);
    let mut pixmap = tiny_skia::Pixmap::new(thumb_width, thumb_height).ok_or("Invalid SVG size")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok((width, height, pixmap.encode_png()?))
}

fn load_svg_fonts(db: &mut usvg::fontdb::Database) {
    for generic in ["sans-serif", "serif", "monospace"] {
        if let Some(family) = load_svg_font(db, generic) {
            match generic {
                "sans-serif" => db.set_sans_serif_family(family),
                "serif" => db.set_serif_family(family),
                _ => db.set_monospace_family(family),
            }
        }
    }
}

fn load_svg_font(db: &mut usvg::fontdb::Database, generic: &str) -> Option<String> {
    const MAX_FONT_BYTES: u64 = 32 << 20;
    let output = Command::new("fc-match")
        .args(["--format=%{file}\n%{family[0]}", generic])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let (path, name) = std::str::from_utf8(&output.stdout).ok()?.split_once('\n')?;
    let path = Path::new(path);
    if !path.is_absolute() {
        return None;
    }
    if !db
        .faces()
        .any(|face| face.families.iter().any(|(family, _)| family == name))
    {
        let mut data = Vec::new();
        File::open(path)
            .ok()?
            .take(MAX_FONT_BYTES + 1)
            .read_to_end(&mut data)
            .ok()?;
        if data.len() as u64 > MAX_FONT_BYTES {
            return None;
        }
        db.load_font_data(data);
    }
    Some(name.to_owned())
}

pub(super) struct Thumbnail {
    pub width: u32,
    pub height: u32,
    pub png_base64: String,
}

pub(super) fn thumbnail(file: &mut File) -> io::Result<Option<Thumbnail>> {
    file.rewind()?;
    let mut child = Command::new(std::env::current_exe()?)
        .arg("--preview-image")
        .stdin(file.try_clone()?)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let output = match read_output(&mut child, Duration::from_secs(5)) {
        Ok(output) => output,
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
    };
    Ok(parse_output(&output))
}

fn read_output(child: &mut Child, timeout: Duration) -> io::Result<Vec<u8>> {
    let mut stdout = child.stdout.take().expect("piped stdout");
    let deadline = Instant::now() + timeout;
    let mut output = Vec::new();
    let mut buffer = [0; 8192];
    loop {
        wait_ready(&stdout, deadline)?;
        match stdout.read(&mut buffer) {
            Ok(0) => break,
            Ok(len) if output.len() + len <= MAX_OUTPUT_BYTES => {
                output.extend_from_slice(&buffer[..len])
            }
            Ok(_) => return Err(io::ErrorKind::InvalidData.into()),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }

    let process = pidfd_open(Pid::from_child(child), PidfdFlags::empty())?;
    wait_ready(&process, deadline)?;
    if !child.wait()?.success() {
        return Err(io::Error::other("Image worker failed"));
    }
    Ok(output)
}

fn wait_ready(fd: &impl AsFd, deadline: Instant) -> io::Result<()> {
    let mut fds = [PollFd::new(fd, PollFlags::IN)];
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let wait = Timespec {
            tv_sec: remaining.as_secs() as _,
            tv_nsec: remaining.subsec_nanos().into(),
        };
        match poll(&mut fds, Some(&wait)) {
            Ok(0) => return Err(io::ErrorKind::TimedOut.into()),
            Ok(_) => return Ok(()),
            Err(rustix::io::Errno::INTR) => continue,
            Err(e) => return Err(e.into()),
        }
    }
}

fn parse_output(output: &[u8]) -> Option<Thumbnail> {
    let (header, png) = output.split_at_checked(8)?;
    let width = u32::from_be_bytes(header[..4].try_into().ok()?);
    let height = u32::from_be_bytes(header[4..].try_into().ok()?);
    if !valid_dimensions(width, height)
        || !png.starts_with(b"\x89PNG\r\n\x1a\n")
        || !png.ends_with(b"\0\0\0\0IEND\xaeB\x60\x82")
    {
        return None;
    }
    let (thumb_width, thumb_height) = ImageReader::with_format(Cursor::new(png), ImageFormat::Png)
        .into_dimensions()
        .ok()?;
    if thumb_width.max(thumb_height) > THUMBNAIL_EDGE {
        return None;
    }
    Some(Thumbnail {
        width,
        height,
        png_base64: STANDARD.encode(png),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::DynamicImage;

    #[test]
    fn worker_output_rejects_corrupt_protocol() {
        let mut output = Cursor::new(Vec::new());
        output.write_all(&1024u32.to_be_bytes()).unwrap();
        output.write_all(&1024u32.to_be_bytes()).unwrap();
        DynamicImage::new_rgb8(32, 32)
            .write_to(&mut output, ImageFormat::Png)
            .unwrap();
        let mut bytes = output.into_inner();
        assert_eq!(parse_output(&bytes).unwrap().width, 1024);
        assert!(parse_output(&bytes[..bytes.len() - 1]).is_none());
        bytes[..4].copy_from_slice(&0u32.to_be_bytes());
        assert!(parse_output(&bytes).is_none());
    }

    #[test]
    fn worker_output_collection_is_bounded() {
        let mut child = Command::new("head")
            .args(["-c", &(MAX_OUTPUT_BYTES + 1).to_string(), "/dev/zero"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = read_output(&mut child, Duration::from_secs(5));
        let _ = child.kill();
        child.wait().unwrap();
        assert_eq!(output.unwrap_err().kind(), io::ErrorKind::InvalidData);

        let mut child = Command::new("sh")
            .args(["-c", "exec 1>&-; exec sleep 5"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = read_output(&mut child, Duration::from_millis(100));
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(output.unwrap_err().kind(), io::ErrorKind::TimedOut);
    }
}
