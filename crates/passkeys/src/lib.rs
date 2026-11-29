//! Read and manage discoverable credentials on USB FIDO2 authenticators.
mod ffi;
mod pin;

pub use pin::Pin;

use ffi::{CredentialInfo, DeviceInfo, Fido, NO_CREDENTIALS, label};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    ffi::{CStr, c_void},
    fs,
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::Path,
    slice,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

const DEVICE_CAPACITY: usize = 16;
const MAX_CREDENTIALS: usize = 1_024;
const MAX_ID_BYTES: usize = 1_024;
const MAX_RP_BYTES: usize = 253;
const COMMAND_MILLIS: i32 = 3_000;
static OPERATION: Mutex<()> = Mutex::new(());

#[derive(Serialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub supported: bool,
    pub reason: Option<String>,
}

#[derive(Serialize)]
pub struct Credential {
    pub id: String,
    pub rp_id: String,
    pub user_name: Option<String>,
    pub display_name: Option<String>,
}

struct ConnectedDevice {
    path: Box<CStr>,
    id: String,
    name: String,
}

struct ListedCredential {
    raw_id: Vec<u8>,
    summary: Credential,
}

fn operation() -> Result<MutexGuard<'static, ()>, String> {
    OPERATION
        .try_lock()
        .map_err(|_| "Unavailable:Another security key operation is in progress".into())
}

fn id(data: impl AsRef<[u8]>) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut result = String::with_capacity(64);
    for byte in Sha256::digest(data) {
        result.push(char::from(HEX[usize::from(byte >> 4)]));
        result.push(char::from(HEX[usize::from(byte & 15)]));
    }
    result
}

fn valid_id(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// Include the kernel node's generation so reconnecting a key invalidates the old selection.
fn identity(path: &CStr) -> Option<String> {
    let text = path.to_str().ok()?;
    let suffix = text.strip_prefix("/dev/hidraw")?;
    if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let meta = fs::symlink_metadata(text).ok()?;
    if !meta.file_type().is_char_device() {
        return None;
    }
    let node = Path::new(text).file_name()?;
    let uevent = fs::read_to_string(
        Path::new("/sys/class/hidraw")
            .join(node)
            .join("device/uevent"),
    )
    .ok()?;
    if !uevent.lines().any(|line| line.starts_with("HID_ID=0003:")) {
        return None;
    }
    Some(id(format!(
        "{text}:{}:{}:{}:{}:{}",
        meta.dev(),
        meta.ino(),
        meta.rdev(),
        meta.ctime(),
        meta.ctime_nsec()
    )))
}

fn connected(fido: &Fido) -> Result<Vec<ConnectedDevice>, String> {
    let devices = DeviceInfo::new(fido, DEVICE_CAPACITY)?;
    let mut count = 0;
    // SAFETY: The array has DEVICE_CAPACITY entries and count is writable.
    fido.check(
        unsafe { (fido.fido_dev_info_manifest)(devices.ptr, DEVICE_CAPACITY, &mut count) },
        "Cannot find security keys",
    )?;
    if count > DEVICE_CAPACITY {
        return Err("Unavailable:Security key inventory exceeded its capacity".into());
    }

    let mut result = Vec::with_capacity(count);
    for index in 0..count {
        // SAFETY: libfido2 reports the number of populated entries in the allocated array.
        let info = unsafe { (fido.fido_dev_info_ptr)(devices.ptr, index) };
        if info.is_null() {
            continue;
        }
        // SAFETY: Non-null paths in the array are NUL-terminated for its lifetime.
        let path = unsafe { (fido.fido_dev_info_path)(info) };
        if path.is_null() {
            continue;
        }
        let path = unsafe { CStr::from_ptr(path) };
        let Some(id) = identity(path) else {
            continue;
        };
        // SAFETY: This obtains a nullable string from the same live device info entry.
        let name = unsafe { label((fido.fido_dev_info_product_string)(info)) }
            .unwrap_or_else(|| "USB security key".into());
        result.push(ConnectedDevice {
            path: path.into(),
            id,
            name,
        });
    }
    Ok(result)
}

struct Key<'a> {
    fido: &'a Fido,
    ptr: *mut c_void,
    open: bool,
}

impl<'a> Key<'a> {
    fn open(fido: &'a Fido, device: &ConnectedDevice) -> Result<Self, String> {
        // SAFETY: The returned handle is released by Key::drop.
        let ptr = unsafe { (fido.fido_dev_new)() };
        if ptr.is_null() {
            return Err("Unavailable:Cannot allocate a security key handle".into());
        }
        let mut key = Self {
            fido,
            ptr,
            open: false,
        };
        if identity(&device.path).as_deref() != Some(&device.id) {
            return Err("Unavailable:The selected security key disconnected".into());
        }
        // SAFETY: The handle and borrowed C string remain valid for these synchronous calls.
        unsafe {
            key.timeout(1_000)?;
            fido.check(
                (fido.fido_dev_open)(ptr, device.path.as_ptr()),
                "Cannot open this security key. Check that it is connected and accessible",
            )?;
            key.open = true;
            if identity(&device.path).as_deref() != Some(&device.id) {
                return Err(
                    "Unavailable:The selected security key changed. Refresh the device list".into(),
                );
            }
            if !(fido.fido_dev_supports_credman)(ptr) {
                return Err(
                    "Unavailable:This security key does not support FIDO2 credential management"
                        .into(),
                );
            }
            if !(fido.fido_dev_has_pin)(ptr) {
                return Err(
                    "Unavailable:Set a PIN on this security key before managing passkeys".into(),
                );
            }
        }
        Ok(key)
    }

    fn timeout(&self, ms: i32) -> Result<(), String> {
        // SAFETY: The handle remains valid for the setter.
        self.fido.check(
            unsafe { (self.fido.fido_dev_set_timeout)(self.ptr, ms) },
            "Cannot set key timeout",
        )
    }

    fn credentials(&self, pin: &Pin) -> Result<Vec<ListedCredential>, String> {
        let f = self.fido;
        let sites = CredentialInfo::new(f, f.fido_credman_rp_new, f.fido_credman_rp_free)?;
        let deadline = Instant::now() + Duration::from_secs(12);
        self.timeout(COMMAND_MILLIS)?;
        // SAFETY: The key and RP object are live, and the PIN is NUL-terminated.
        let outcome = unsafe { (f.fido_credman_get_dev_rp)(self.ptr, sites.ptr, pin.as_ptr()) };
        if outcome == NO_CREDENTIALS {
            return Ok(Vec::new());
        }
        f.check(outcome, "Cannot load sites from the security key")?;
        // SAFETY: sites is the populated RP result.
        let count = unsafe { (f.fido_credman_rp_count)(sites.ptr) };
        if count > MAX_CREDENTIALS {
            return Err("Unavailable:The security key has too many sites to list safely".into());
        }

        let mut result = Vec::new();
        for index in 0..count {
            let remaining = deadline
                .saturating_duration_since(Instant::now())
                .as_millis();
            if remaining == 0 {
                return Err("Unavailable:Reading passkeys from the security key timed out".into());
            }
            self.timeout(remaining.min(COMMAND_MILLIS as u128) as i32)?;
            // SAFETY: The site index is in bounds for the live result.
            let site = unsafe { (f.fido_credman_rp_id)(sites.ptr, index) };
            if site.is_null() {
                return Err("Unavailable:The security key returned a missing site ID".into());
            }
            // SAFETY: This pointer is a NUL-terminated RP ID borrowed from sites.
            let rp_id = unsafe { CStr::from_ptr(site) }
                .to_str()
                .map_err(|_| "Unavailable:The security key returned an invalid site ID")?;
            if rp_id.is_empty()
                || rp_id.len() > MAX_RP_BYTES
                || !rp_id.bytes().all(|byte| byte.is_ascii_graphic())
            {
                return Err("Unavailable:The security key returned an invalid site ID".into());
            }
            let keys = CredentialInfo::new(f, f.fido_credman_rk_new, f.fido_credman_rk_free)?;
            // SAFETY: The key, NUL-terminated site and PIN, and result object all remain live.
            let outcome =
                unsafe { (f.fido_credman_get_dev_rk)(self.ptr, site, keys.ptr, pin.as_ptr()) };
            if outcome == NO_CREDENTIALS {
                continue;
            }
            f.check(outcome, "Cannot load passkeys from the security key")?;
            // SAFETY: keys is the populated credential result.
            let size = unsafe { (f.fido_credman_rk_count)(keys.ptr) };
            if size > MAX_CREDENTIALS - result.len() {
                return Err(
                    "Unavailable:The security key has too many passkeys to list safely".into(),
                );
            }
            for entry in 0..size {
                // SAFETY: The credential index is in bounds for the live result.
                let credential = unsafe { (f.fido_credman_rk)(keys.ptr, entry) };
                if credential.is_null() {
                    return Err("Unavailable:The security key returned a missing passkey".into());
                }
                // SAFETY: libfido2 owns the ID buffer for the live credential and reports its length.
                let (ptr, length) = unsafe {
                    (
                        (f.fido_cred_id_ptr)(credential),
                        (f.fido_cred_id_len)(credential),
                    )
                };
                if ptr.is_null() || length == 0 || length > MAX_ID_BYTES {
                    return Err(
                        "Unavailable:The security key returned an invalid passkey ID".into(),
                    );
                }
                let raw_id = unsafe { slice::from_raw_parts(ptr, length) }.to_vec();
                // SAFETY: Both names are nullable NUL-terminated strings borrowed from keys.
                let (user_name, display_name) = unsafe {
                    (
                        label((f.fido_cred_user_name)(credential)),
                        label((f.fido_cred_display_name)(credential)),
                    )
                };
                result.push(ListedCredential {
                    summary: Credential {
                        id: id(&raw_id),
                        rp_id: rp_id.to_owned(),
                        user_name,
                        display_name,
                    },
                    raw_id,
                });
            }
        }
        result.sort_by(|a, b| {
            a.summary
                .rp_id
                .cmp(&b.summary.rp_id)
                .then_with(|| a.summary.user_name.cmp(&b.summary.user_name))
                .then_with(|| a.summary.id.cmp(&b.summary.id))
        });
        Ok(result)
    }
}

impl Drop for Key<'_> {
    fn drop(&mut self) {
        // SAFETY: Close opened handles before freeing, once per allocation.
        unsafe {
            if self.open {
                (self.fido.fido_dev_close)(self.ptr);
            }
            (self.fido.fido_dev_free)(&mut self.ptr);
        }
    }
}

pub fn devices() -> Result<Vec<Device>, String> {
    let _operation = operation()?;
    let fido = Fido::load()?;
    Ok(connected(&fido)?
        .into_iter()
        .map(|item| {
            let reason = Key::open(&fido, &item)
                .err()
                .map(|err| err.trim_start_matches("Unavailable:").into());
            Device {
                id: item.id,
                name: item.name,
                supported: reason.is_none(),
                reason,
            }
        })
        .collect())
}

fn open_selected<'a>(fido: &'a Fido, device: &str) -> Result<Key<'a>, String> {
    if !valid_id(device) {
        return Err("InvalidArgument:Invalid security key ID".into());
    }
    let item = connected(fido)?
        .into_iter()
        .find(|item| item.id == device)
        .ok_or("Unavailable:The selected security key disconnected. Refresh the device list")?;
    Key::open(fido, &item)
}

pub fn list(device: &str, pin: &Pin) -> Result<Vec<Credential>, String> {
    let _operation = operation()?;
    let fido = Fido::load()?;
    let key = open_selected(&fido, device)?;
    Ok(key
        .credentials(pin)?
        .into_iter()
        .map(|c| c.summary)
        .collect())
}

fn select(credentials: &[ListedCredential], id: &str) -> Result<usize, String> {
    let mut matches = credentials
        .iter()
        .enumerate()
        .filter(|(_, c)| c.summary.id == id);
    match (matches.next(), matches.next()) {
        (Some((index, _)), None) => Ok(index),
        (None, _) => Err("Unavailable:The passkey no longer exists on this security key".into()),
        _ => Err("Unavailable:The passkey ID is ambiguous on this security key".into()),
    }
}

pub fn delete(device: &str, credential: &str, pin: &Pin) -> Result<Vec<Credential>, String> {
    if !valid_id(credential) {
        return Err("InvalidArgument:Invalid passkey ID".into());
    }
    let _operation = operation()?;
    let fido = Fido::load()?;
    let key = open_selected(&fido, device)?;
    let credentials = key.credentials(pin)?;
    let credential = &credentials[select(&credentials, credential)?];
    key.timeout(COMMAND_MILLIS)?;
    // SAFETY: The device remains open and the credential ID and PIN buffers remain valid.
    let result = unsafe {
        (fido.fido_credman_del_dev_rk)(
            key.ptr,
            credential.raw_id.as_ptr(),
            credential.raw_id.len(),
            pin.as_ptr(),
        )
    };
    fido.check(result, "Cannot delete the selected passkey")?;
    let after = key.credentials(pin).map_err(|error| {
        format!(
            "Unavailable:The key accepted the deletion, but verification failed: {}",
            error.trim_start_matches("Unavailable:")
        )
    })?;
    if after.iter().any(|c| c.summary.id == credential.summary.id) {
        return Err("Unavailable:The selected passkey still appears on the security key".into());
    }
    Ok(after.into_iter().map(|c| c.summary).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_selection_requires_one_current_credential() {
        fn listed(raw_id: &[u8]) -> ListedCredential {
            ListedCredential {
                raw_id: raw_id.to_vec(),
                summary: Credential {
                    id: id(raw_id),
                    rp_id: "example.test".into(),
                    user_name: None,
                    display_name: None,
                },
            }
        }

        let chosen = id(b"chosen");
        assert_eq!(
            select(&[listed(b"other"), listed(b"chosen")], &chosen),
            Ok(1)
        );
        assert!(select(&[listed(b"other")], &chosen).is_err());
        assert!(select(&[listed(b"chosen"), listed(b"chosen")], &chosen).is_err());
    }
}
