use super::Availability;
use serde::{Deserialize, Serialize};
use std::{
    fmt, fs, io, mem,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use v4l::{
    Control, Device, Format, FourCC,
    buffer::{Flags as BufferFlags, Type},
    capability::{Capabilities, Flags as CapabilityFlags},
    control::{Description, Flags as ControlFlags, Value},
    io::{
        mmap::Stream,
        traits::{CaptureStream, Stream as _},
    },
    v4l_sys::{v4l2_query_ext_ctrl, v4l2_querymenu},
    v4l2,
    video::Capture,
};

const AUTO: u32 = 0x009a0901;
const EXPOSURE: u32 = 0x009a0902;
const PRIVACY: u32 = 0x009a0910;
const GAIN: u32 = 0x00980913;
const YUYV: FourCC = FourCC { repr: *b"YUYV" };
// Cameras are uncalibrated. About 0.1 per 100 us was measured in an ordinary lit room;
// the per-display curve is anchored to the first reading.
const EQUIVALENT_LUX: f64 = 1500.0;
const BRIGHTEST: f64 = crate::curve::KNOTS[7];
const TIMEOUT: Duration = Duration::from_secs(3);
const SETTLE_ROUNDS: usize = 4; // Automatic exposure needs about two seconds in the dark.
// Automatic exposure reaches a mid tone in a lit room. One dark room read 44, and a
// covered lens showed noise about 18 levels wide.
const DARK_MEAN: f64 = 64.0;
const SCENE_SPREAD: usize = 32;

#[derive(Debug)]
pub enum MeasureError {
    Busy,
    /// The camera reports a closed shutter without streaming.
    Private,
    /// Only streaming, which turns on the camera light, showed that nothing is visible.
    NoImage,
    Failed(String),
}

impl fmt::Display for MeasureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Busy => "The camera is in use",
            Self::Private => "The camera's privacy switch is on",
            Self::NoImage => "The camera is covered. Checks again when the screens turn on",
            Self::Failed(message) => message,
        })
    }
}

impl From<io::Error> for MeasureError {
    fn from(error: io::Error) -> Self {
        if error.raw_os_error() == Some(16) {
            Self::Busy
        } else {
            Self::Failed(error.to_string())
        }
    }
}

struct Camera {
    device: Device,
    capabilities: Capabilities,
    exposure: Description,
    gain: Option<Description>,
}

fn paths() -> Vec<PathBuf> {
    let mut devices: Vec<_> = fs::read_dir("/sys/class/video4linux")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let index = name.to_str()?.strip_prefix("video")?.parse::<u32>().ok()?;
            Some((index, Path::new("/dev").join(name)))
        })
        .collect();
    devices.sort_by_key(|(index, _)| *index);
    devices.into_iter().map(|(_, path)| path).collect()
}

// Device::query_controls panics on control types it does not know, such as the
// region of interest rectangle of current UVC drivers.
fn writable(device: &Device, id: u32) -> Option<Description> {
    // SAFETY: the kernel fills the zeroed struct that matches this request.
    let query = unsafe {
        let mut query = v4l2_query_ext_ctrl {
            id,
            ..mem::zeroed()
        };
        v4l2::ioctl(
            device.handle().fd(),
            v4l2::vidioc::VIDIOC_QUERY_EXT_CTRL,
            (&raw mut query).cast(),
        )
        .ok()?;
        query
    };
    let control = Description::from(query);
    (!control
        .flags
        .intersects(ControlFlags::DISABLED | ControlFlags::READ_ONLY))
    .then_some(control)
}

fn has_manual_exposure(device: &Device) -> bool {
    // SAFETY: as above; the kernel only writes into `menu`.
    unsafe {
        let mut menu = v4l2_querymenu {
            id: AUTO,
            index: 1,
            ..mem::zeroed()
        };
        v4l2::ioctl(
            device.handle().fd(),
            v4l2::vidioc::VIDIOC_QUERYMENU,
            (&raw mut menu).cast(),
        )
        .is_ok()
    }
}

fn inspect(path: &Path, identity: Option<&Recovery>) -> io::Result<Option<Camera>> {
    let device = Device::with_path(path)?;
    let capabilities = device.query_caps()?;
    if identity.is_some_and(|record| {
        record.card != capabilities.card || record.bus_info != capabilities.bus
    }) || !capabilities
        .capabilities
        .contains(CapabilityFlags::VIDEO_CAPTURE | CapabilityFlags::STREAMING)
        || !device
            .enum_formats()?
            .iter()
            .any(|format| format.fourcc == YUYV)
    {
        return Ok(None);
    }
    if writable(&device, AUTO).is_none() || !has_manual_exposure(&device) {
        return Ok(None);
    }
    let Some(exposure) = writable(&device, EXPOSURE) else {
        return Ok(None);
    };
    let gain = writable(&device, GAIN);
    Ok(Some(Camera {
        device,
        capabilities,
        exposure,
        gain,
    }))
}

fn find_camera(identity: Option<&Recovery>) -> Result<Camera, MeasureError> {
    let mut denied = false;
    for path in paths() {
        match catch_unwind(AssertUnwindSafe(|| inspect(&path, identity))) {
            Ok(Ok(Some(camera))) => return Ok(camera),
            Ok(Err(error)) if error.kind() == io::ErrorKind::PermissionDenied => denied = true,
            _ => {}
        }
    }
    Err(MeasureError::Failed(
        if denied {
            "No permission to use the camera"
        } else {
            "No camera with manual exposure found"
        }
        .into(),
    ))
}

pub fn availability() -> Availability {
    match find_camera(None) {
        Ok(_) => Availability {
            available: true,
            reason: String::new(),
        },
        Err(error) => Availability {
            available: false,
            reason: error.to_string(),
        },
    }
}

fn set(device: &Device, id: u32, value: i64) -> io::Result<()> {
    device.set_control(Control {
        id,
        value: Value::Integer(value),
    })
}

fn saved(device: &Device, id: u32) -> Result<(u32, i64), MeasureError> {
    match device.control(id)?.value {
        Value::Integer(value) => Ok((id, value)),
        _ => Err(MeasureError::Failed("Cannot read camera control".into())),
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Recovery {
    card: String,
    bus_info: String,
    controls: Vec<(u32, i64)>,
}

impl Recovery {
    fn restore(&self, device: &Device) -> bool {
        let mut success = true;
        for &(id, value) in &self.controls {
            success &= retry_set(device, id, value);
        }
        success
    }

    fn valid(&self) -> bool {
        matches!(
            self.controls.as_slice(),
            [(EXPOSURE, _), (AUTO, _)] | [(EXPOSURE, _), (GAIN, _), (AUTO, _)]
        )
    }
}

fn retry_set(device: &Device, id: u32, value: i64) -> bool {
    set(device, id, value)
        .or_else(|_| set(device, id, value))
        .is_ok()
}

struct RestoreControls<'a> {
    device: &'a Device,
    path: &'a Path,
    record: Recovery,
    armed: bool,
}

impl<'a> RestoreControls<'a> {
    fn save(camera: &'a Camera, path: &'a Path) -> Result<Self, MeasureError> {
        let device = &camera.device;
        let mut controls = vec![saved(device, EXPOSURE)?];
        if camera.gain.is_some() {
            controls.push(saved(device, GAIN)?);
        }
        controls.push(saved(device, AUTO)?);
        let record = Recovery {
            card: camera.capabilities.card.clone(),
            bus_info: camera.capabilities.bus.clone(),
            controls,
        };
        let bytes = serde_json::to_vec(&record).map_err(|e| MeasureError::Failed(e.to_string()))?;
        remya_display::atomic_write(path, &bytes).map_err(MeasureError::Failed)?;
        Ok(Self {
            device,
            path,
            record,
            armed: false,
        })
    }
}

impl Drop for RestoreControls<'_> {
    fn drop(&mut self) {
        if !self.armed || self.record.restore(self.device) {
            let _ = fs::remove_file(self.path);
        }
    }
}

struct RestoreFormat<'a>(&'a Device, Format);

impl Drop for RestoreFormat<'_> {
    fn drop(&mut self) {
        let _ = self.0.set_format(&self.1);
    }
}

pub fn recover(recovery: &Path) {
    let record = fs::read(recovery)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Recovery>(&bytes).ok());
    let Some(record) = record.filter(Recovery::valid) else {
        let _ = fs::remove_file(recovery);
        return;
    };
    // A camera that is gone lost the changed controls with its power.
    let restored = find_camera(Some(&record)).map_or(true, |camera| {
        // Exposure time may be inactive under automatic exposure.
        retry_set(&camera.device, AUTO, 1) & record.restore(&camera.device)
    });
    if restored {
        let _ = fs::remove_file(recovery);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair {
    long: i64,
    short: i64,
}

fn pair(minimum: i64, step: i64, limit: i64) -> Option<Pair> {
    if minimum < 0 || step < 1 || limit < minimum {
        return None;
    }
    let round = |value: i64| minimum + (value.max(minimum) - minimum) / step * step;
    let long = round(limit);
    let short = round(long / 4);
    (long > short && long >= 2 * short).then_some(Pair { long, short })
}

fn smaller_pair(current: Pair, minimum: i64, step: i64, saturated: f64) -> Option<Pair> {
    if saturated > 0.1 {
        pair(minimum, step, current.short)
    } else {
        None
    }
}

type Histogram = [u64; 256];

struct Image {
    mean: f64,
    darkest: usize,
    percentile: usize,
    saturated: f64,
}

fn statistics(histogram: &Histogram) -> Image {
    let count = histogram.iter().sum::<u64>() as f64;
    let level = |share: f64| {
        let mut cumulative = 0;
        histogram
            .iter()
            .position(|n| {
                cumulative += n;
                cumulative as f64 >= count * share
            })
            .unwrap_or(255)
    };
    Image {
        mean: histogram
            .iter()
            .enumerate()
            .map(|(v, n)| v as f64 * *n as f64)
            .sum::<f64>()
            / count,
        darkest: level(0.01),
        percentile: level(0.99),
        saturated: histogram[235..].iter().sum::<u64>() as f64 / count,
    }
}

fn slope(pair: Pair, short: &Image, long: &Image) -> Result<f64, MeasureError> {
    // Too bright even for the shortest exposure.
    if short.saturated > 0.5 {
        return Ok(BRIGHTEST);
    }
    let difference = long.mean - short.mean;
    if difference < 0.5 && long.percentile <= short.percentile {
        return Err(MeasureError::NoImage);
    }
    Ok((difference / (pair.long - pair.short) as f64).max(0.0) * EQUIVALENT_LUX)
}

fn private(device: &Device) -> bool {
    device
        .control(PRIVACY)
        .is_ok_and(|control| control.value == Value::Boolean(true))
}

fn shows_scene(image: &Image) -> bool {
    image.percentile - image.darkest >= SCENE_SPREAD
}

enum Look {
    Dark,
    Scene,
    Nothing,
}

// Some firmware takes the dark image of a short manual exposure for a closed shutter and
// keeps sending a placeholder afterwards, so look at the room before touching controls.
// In deep darkness only the first frames after opening precede the placeholder.
fn look(device: &Device, stream: &mut Stream<'_>, expected: usize) -> Result<Look, MeasureError> {
    if saved(device, AUTO)?.1 == 1 {
        return Ok(Look::Nothing);
    }
    let mut scene = shows_scene(&image(stream, 0, expected)?);
    for _ in 0..SETTLE_ROUNDS {
        let image = image(stream, 6, expected)?;
        if private(device) {
            break;
        }
        scene |= shows_scene(&image);
        if image.mean >= DARK_MEAN {
            return Ok(if scene { Look::Scene } else { Look::Nothing });
        }
    }
    Ok(if scene { Look::Dark } else { Look::Nothing })
}

fn image(stream: &mut Stream<'_>, skip: usize, expected: usize) -> Result<Image, MeasureError> {
    for _ in 0..skip {
        stream.next()?;
    }
    let mut histogram = [0; 256];
    let mut frames = 0;
    let start = Instant::now();
    while frames < 2 && start.elapsed() < TIMEOUT {
        let (buffer, meta) = stream.next()?;
        if meta.flags.contains(BufferFlags::ERROR) {
            continue;
        }
        let Some(bytes) = buffer
            .get(..meta.bytesused as usize)
            .filter(|bytes| bytes.len() >= expected)
        else {
            continue;
        };
        for value in bytes.iter().step_by(2) {
            histogram[*value as usize] += 1;
        }
        frames += 1;
    }
    if frames != 2 {
        return Err(MeasureError::Failed("Cannot read camera frames".into()));
    }
    Ok(statistics(&histogram))
}

fn reading(camera: &Camera, stream: &mut Stream<'_>, expected: usize) -> Result<f64, MeasureError> {
    let device = &camera.device;
    set(device, AUTO, 1)?;
    if let Some(gain) = &camera.gain {
        set(device, GAIN, gain.default)?;
    }
    let minimum = camera.exposure.minimum;
    let step = i64::try_from(camera.exposure.step).unwrap_or(0);
    let mut pair = pair(minimum, step, camera.exposure.maximum.min(320))
        .ok_or_else(|| MeasureError::Failed("The camera exposure range is too small".into()))?;
    loop {
        set(device, EXPOSURE, pair.short)?;
        let short = image(stream, 6, expected)?;
        set(device, EXPOSURE, pair.long)?;
        let long = image(stream, 6, expected)?;
        if private(device) {
            return Err(MeasureError::NoImage);
        }
        if let Some(next) = smaller_pair(pair, minimum, step, long.saturated) {
            pair = next;
        } else {
            return slope(pair, &short, &long);
        }
    }
}

fn panic_error() -> MeasureError {
    MeasureError::Failed("The camera driver failed".into())
}

fn measure_inner(recovery: &Path) -> Result<f64, MeasureError> {
    if recovery.try_exists()? {
        recover(recovery);
    }
    if recovery.try_exists()? {
        return Err(MeasureError::Failed(
            "Camera control recovery is pending".into(),
        ));
    }
    let camera = find_camera(None)?;
    let device = &camera.device;
    if private(device) {
        return Err(MeasureError::Private);
    }
    let original = device.format()?;
    let mut wanted = original;
    (wanted.width, wanted.height, wanted.fourcc) = (640, 480, YUYV);
    let format = device.set_format(&wanted)?;
    let _format = RestoreFormat(device, original);
    if format.fourcc != YUYV {
        return Err(MeasureError::Failed(
            "The camera does not provide YUYV frames".into(),
        ));
    }
    let expected = format.stride.max(format.width * 2) as usize * format.height as usize;
    let mut stream = Stream::with_buffers(device, Type::VideoCapture, 3)?;
    stream.set_timeout(TIMEOUT);
    let mut restore = None;
    let result = catch_unwind(AssertUnwindSafe(|| {
        let guard = restore.insert(RestoreControls::save(&camera, recovery)?);
        let look = look(device, &mut stream, expected)?;
        if matches!(look, Look::Dark) {
            return Ok(0.0);
        }
        guard.armed = true;
        match reading(&camera, &mut stream, expected) {
            // The room is visible, but too dim for the fixed exposures.
            Err(MeasureError::NoImage) if matches!(look, Look::Scene) => Ok(0.0),
            result => result,
        }
    }))
    .map_err(|_| panic_error())
    .and_then(|result| result);
    // v4l calls STREAMOFF again in Drop and can panic on driver errors.
    let stopped = stream.stop();
    let dropped = catch_unwind(AssertUnwindSafe(|| drop(stream)));
    drop(restore);
    let value = result?;
    stopped?;
    dropped.map_err(|_| panic_error())?;
    Ok(value)
}

pub fn measure(recovery: &Path) -> Result<f64, MeasureError> {
    catch_unwind(AssertUnwindSafe(|| measure_inner(recovery))).map_err(|_| panic_error())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uniform(level: usize) -> Image {
        let mut histogram = [0; 256];
        histogram[level] = 100;
        statistics(&histogram)
    }

    #[test]
    fn slope_cancels_offset_and_detects_no_image() {
        let pair = Pair {
            long: 320,
            short: 80,
        };
        for offset in [0, 30, 100] {
            let lux = slope(pair, &uniform(offset + 8), &uniform(offset + 32)).unwrap();
            assert!((lux - 150.0).abs() < 1e-9);
        }
        assert!(matches!(
            slope(pair, &uniform(16), &uniform(16)),
            Err(MeasureError::NoImage)
        ));
    }

    #[test]
    fn scene_differs_from_covered_lens() {
        let image = |low: usize, high: usize| {
            let mut histogram = [0; 256];
            histogram[low] = 80;
            histogram[high] = 20;
            statistics(&histogram)
        };
        assert!(shows_scene(&image(28, 67)));
        assert!(!shows_scene(&image(28, 46)));
    }

    #[test]
    fn saturation_steps_down() {
        let first = pair(1, 1, 320).unwrap();
        assert_eq!(
            first,
            Pair {
                long: 320,
                short: 80
            }
        );
        assert!(smaller_pair(first, 1, 1, 0.1).is_none());
        let second = smaller_pair(first, 1, 1, uniform(235).saturated).unwrap();
        assert_eq!(
            second,
            Pair {
                long: 80,
                short: 20
            }
        );
        let third = smaller_pair(second, 1, 1, 0.5).unwrap();
        assert_eq!(third, Pair { long: 20, short: 5 });
        assert!(smaller_pair(third, 3, 1, 0.9).is_none());
        // A camera with a minimum of 39 can still halve the exposure.
        assert_eq!(
            smaller_pair(first, 39, 1, 0.5),
            Some(Pair {
                long: 80,
                short: 39
            })
        );
        assert_eq!(
            slope(first, &uniform(255), &uniform(255)).unwrap(),
            BRIGHTEST
        );
        assert_eq!(
            pair(3, 5, 320),
            Some(Pair {
                long: 318,
                short: 78
            })
        );
        assert!(pair(200, 1, 320).is_none());
    }

    #[test]
    fn recovery_round_trip() {
        let record = Recovery {
            card: "Camera".into(),
            bus_info: "usb-1".into(),
            controls: vec![(EXPOSURE, 78), (GAIN, 20), (AUTO, 3)],
        };
        let bytes = serde_json::to_vec(&record).unwrap();
        let decoded: Recovery = serde_json::from_slice(&bytes).unwrap();
        assert!(decoded.valid());
        assert_eq!(decoded, record);
    }
}
