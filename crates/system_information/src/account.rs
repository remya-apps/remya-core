//! Read-only OS identity and the Settings-owned avatar; no desktop account writes.
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, imageops::FilterType};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

pub const USERNAME: &str = "your-info.a1aaf352";
pub const AVATAR: &str = "your-info.58484bbb";
pub const IDS: [&str; 2] = [USERNAME, AVATAR];
const MAX_BYTES: u64 = 32 << 20;
const MAX_PIXELS: u64 = 64_000_000;
const AVATAR_SIZE: u32 = 512;

fn invalid(message: &str) -> String {
    format!("InvalidArgument:{message}")
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Crop {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Upload {
    path: PathBuf,
    crop: Crop,
}

pub struct AccountInformation {
    avatar: PathBuf,
}
impl AccountInformation {
    pub fn new(avatar: PathBuf) -> Self {
        Self { avatar }
    }

    pub fn read(&self) -> Result<Value, String> {
        self.read_using(&self.avatar)
    }

    pub fn read_using(&self, avatar_path: &Path) -> Result<Value, String> {
        let username = gio::glib::user_name()
            .into_string()
            .map_err(|_| "Username is not valid UTF-8")?;
        let avatar = match fs::metadata(avatar_path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
            Ok(metadata) => {
                if !metadata.is_file() || metadata.len() > MAX_BYTES {
                    Err("Saved avatar is not a regular image".into())
                } else {
                    let reader = ImageReader::open(avatar_path)
                        .map_err(|e| e.to_string())?
                        .with_guessed_format()
                        .map_err(|e| e.to_string())?;
                    if reader.format() != Some(ImageFormat::Png)
                        || reader.into_dimensions().ok() != Some((AVATAR_SIZE, AVATAR_SIZE))
                    {
                        Err("Saved avatar is not a 512 × 512 PNG".to_string())
                    } else {
                        metadata
                            .modified()
                            .map_err(|e| e.to_string())
                            .and_then(|time| {
                                time.duration_since(std::time::UNIX_EPOCH)
                                    .map_err(|e| e.to_string())
                            })
                            .map(|time| Some(time.as_nanos().to_string()))
                    }
                }
            }
        };
        let (path, revision, error) = match avatar {
            Ok(Some(revision)) => (Some(avatar_path), Some(revision), None),
            Ok(None) => (None, None, None),
            Err(error) => (None, None, Some(error)),
        };
        Ok(
            json!({"api_version": 1, "username": username, "avatar_path": path, "avatar_revision": revision, "error": error}),
        )
    }

    pub fn setting(id: &str, state: Value) -> Value {
        let value = match id {
            USERNAME => &state["username"],
            _ => &state["avatar_path"],
        };
        json!({"id": id, "availability": "available", "value": value, "state": state})
    }

    pub fn set(
        &self,
        id: &str,
        value: &str,
        write: fn(&Path, &[u8]) -> Result<(), String>,
    ) -> Result<Value, String> {
        if id != AVATAR {
            return Err("ReadOnly:Username is a read-only observation".into());
        }
        let upload: Upload = serde_json::from_str(value)
            .map_err(|e| invalid(&format!("Invalid avatar request: {e}")))?;
        let crop = upload.crop;
        if !upload.path.is_absolute()
            || [crop.left, crop.top, crop.right, crop.bottom]
                .iter()
                .any(|n| !n.is_finite() || !(0.0..=1.0).contains(n))
            || crop.left >= crop.right
            || crop.top >= crop.bottom
        {
            return Err(invalid(
                "Choose an absolute image path and a crop rectangle inside the image",
            ));
        }
        let mut file = fs::File::open(&upload.path)
            .map_err(|e| invalid(&format!("Cannot read image: {e}")))?;
        if !file.metadata().map_err(|e| e.to_string())?.is_file() {
            return Err(invalid("Choose a regular image file"));
        }
        let mut bytes = vec![];
        file.by_ref()
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(invalid("Choose an image no larger than 32 MiB"));
        }
        let image = decode_image(&bytes)?;
        let left = (crop.left * f64::from(image.width())).round() as u32;
        let top = (crop.top * f64::from(image.height())).round() as u32;
        let right = (crop.right * f64::from(image.width())).round() as u32;
        let bottom = (crop.bottom * f64::from(image.height())).round() as u32;
        if left >= right || top >= bottom {
            return Err(invalid("The crop rectangle is empty"));
        }
        let avatar = encode_avatar(&image.crop_imm(left, top, right - left, bottom - top))?;
        if self.avatar.is_symlink() {
            return Err("Avatar path is a symbolic link; it was not overwritten".into());
        }
        write(&self.avatar, &avatar)?;
        self.read()
    }
}

fn decode_image(bytes: &[u8]) -> Result<DynamicImage, String> {
    let format = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        ImageFormat::Png
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        ImageFormat::Jpeg
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        ImageFormat::WebP
    } else {
        return Err(invalid("Choose a PNG, JPEG or WebP image"));
    };
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), format)
        .into_decoder()
        .map_err(|e| invalid(&format!("Cannot decode image: {e}")))?;
    let (width, height) = decoder.dimensions();
    if width == 0
        || height == 0
        || width > 16384
        || height > 16384
        || u64::from(width) * u64::from(height) > MAX_PIXELS
    {
        return Err(invalid(
            "Choose an image up to 64 megapixels and 16,384 pixels per side",
        ));
    }
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder)
        .map_err(|e| invalid(&format!("Cannot decode image: {e}")))?;
    if let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    Ok(image)
}

fn encode_avatar(image: &DynamicImage) -> Result<Vec<u8>, String> {
    let resized = image.resize_exact(AVATAR_SIZE, AVATAR_SIZE, FilterType::Triangle);
    let mut out = Vec::new();
    resized
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

pub fn normalize_avatar(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let image = decode_image(bytes)?;
    let size = image.width().min(image.height());
    encode_avatar(&image.crop_imm(
        (image.width() - size) / 2,
        (image.height() - size) / 2,
        size,
        size,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};
    fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
        fs::write(path, bytes).map_err(|e| e.to_string())
    }
    fn encode_rgb_png(img: &RgbImage) -> Vec<u8> {
        let mut out = Vec::new();
        DynamicImage::ImageRgb8(img.clone())
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }
    #[test]
    fn normalizes_a_downloaded_avatar_with_a_center_crop() {
        let mut pixels = RgbImage::from_pixel(6, 2, Rgb([255, 0, 0]));
        for x in 2..4 {
            for y in 0..2 {
                pixels.put_pixel(x, y, Rgb([0, 0, 255]));
            }
        }
        let input = encode_rgb_png(&pixels);
        let png = normalize_avatar(&input).unwrap();
        let output = decode_image(&png).unwrap().to_rgb8();
        assert_eq!(
            (output.width(), output.height()),
            (AVATAR_SIZE, AVATAR_SIZE)
        );
        assert_eq!(output.get_pixel(0, 0).0, [0, 0, 255]);
        assert!(normalize_avatar(b"invalid image").is_err());
    }

    #[test]
    fn crops_and_saves_a_real_avatar_and_retains_it_after_rejected_writes() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source.png");
        let mut pixels = RgbImage::from_pixel(4, 2, Rgb([255, 0, 0]));
        for x in 2..4 {
            for y in 0..2 {
                pixels.put_pixel(x, y, Rgb([0, 0, 255]));
            }
        }
        fs::write(&source, encode_rgb_png(&pixels)).unwrap();
        let source_bytes = fs::read(&source).unwrap();
        let store = AccountInformation::new(root.path().join("avatar.png"));
        let request = json!({"path":source,"crop":{"left":0.5,"top":0,"right":1,"bottom":1}});
        let state = store.set(AVATAR, &request.to_string(), write).unwrap();
        assert!(state["avatar_path"].as_str().is_some());
        let saved = fs::read(&store.avatar).unwrap();
        let output = ImageReader::open(&store.avatar)
            .unwrap()
            .decode()
            .unwrap()
            .to_rgb8();
        assert_eq!((output.width(), output.height()), (512, 512));
        assert_eq!(output.get_pixel(0, 0).0, [0, 0, 255]);
        assert!(
            store
                .set(USERNAME, "other", write)
                .unwrap_err()
                .starts_with("ReadOnly:")
        );
        let mut bad = request.clone();
        bad["crop"]["right"] = json!(2);
        assert!(store.set(AVATAR, &bad.to_string(), write).is_err());
        assert!(
            store
                .set(AVATAR, &request.to_string(), |_, _| Err(
                    "read-only destination".into()
                ))
                .is_err()
        );
        assert_eq!(fs::read(&store.avatar).unwrap(), saved);
        assert_eq!(fs::read(&source).unwrap(), source_bytes);
    }
}
