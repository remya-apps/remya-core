use libc::{c_char, c_int, c_void};
use libloading::Library;
use std::ffi::CStr;

type Ptr = *mut c_void;
type ConstPtr = *const c_void;

macro_rules! fido_api {
    ($(fn $name:ident($($arg:ty),*) $(-> $ret:ty)?;)+) => {
        pub(super) struct Fido {
            // Drop the library only after every object borrowing Fido is dropped.
            _library: Library,
            $(pub(super) $name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)+
        }

        impl Fido {
            pub(super) fn load() -> Result<Self, String> {
                // SAFETY: This is the system SONAME and the signatures below match fido.h,
                // fido/credman.h and fido/err.h in the libfido2 v1 ABI.
                unsafe {
                    let library = Library::new("libfido2.so.1")
                        .map_err(|_| "Unavailable:The system library libfido2 is not installed")?;
                    let fido = Self {
                        $($name: *library.get(concat!(stringify!($name), "\0").as_bytes())
                            .map_err(|_| "Unavailable:The installed libfido2 lacks credential management support")?,)+
                        _library: library,
                    };
                    // Credential operations require FIDO2. Never fall back to U2F.
                    (fido.fido_init)(0x02);
                    // libfido2 can enable raw protocol logs through FIDO_DEBUG.
                    (fido.fido_set_log_handler)(discard_log);
                    Ok(fido)
                }
            }
        }
    };
}

fido_api! {
    fn fido_init(c_int);
    fn fido_set_log_handler(unsafe extern "C" fn(*const c_char));
    fn fido_strerr(c_int) -> *const c_char;
    fn fido_dev_info_new(usize) -> Ptr;
    fn fido_dev_info_free(*mut Ptr, usize);
    fn fido_dev_info_manifest(Ptr, usize, *mut usize) -> c_int;
    fn fido_dev_info_ptr(ConstPtr, usize) -> ConstPtr;
    fn fido_dev_info_path(ConstPtr) -> *const c_char;
    fn fido_dev_info_product_string(ConstPtr) -> *const c_char;
    fn fido_dev_new() -> Ptr;
    fn fido_dev_free(*mut Ptr);
    fn fido_dev_open(Ptr, *const c_char) -> c_int;
    fn fido_dev_close(Ptr) -> c_int;
    fn fido_dev_set_timeout(Ptr, c_int) -> c_int;
    fn fido_dev_supports_credman(ConstPtr) -> bool;
    fn fido_dev_has_pin(ConstPtr) -> bool;
    fn fido_credman_rp_new() -> Ptr;
    fn fido_credman_rp_free(*mut Ptr);
    fn fido_credman_get_dev_rp(Ptr, Ptr, *const c_char) -> c_int;
    fn fido_credman_rp_count(ConstPtr) -> usize;
    fn fido_credman_rp_id(ConstPtr, usize) -> *const c_char;
    fn fido_credman_rk_new() -> Ptr;
    fn fido_credman_rk_free(*mut Ptr);
    fn fido_credman_get_dev_rk(Ptr, *const c_char, Ptr, *const c_char) -> c_int;
    fn fido_credman_rk_count(ConstPtr) -> usize;
    fn fido_credman_rk(ConstPtr, usize) -> ConstPtr;
    fn fido_cred_id_len(ConstPtr) -> usize;
    fn fido_cred_id_ptr(ConstPtr) -> *const u8;
    fn fido_cred_user_name(ConstPtr) -> *const c_char;
    fn fido_cred_display_name(ConstPtr) -> *const c_char;
    fn fido_credman_del_dev_rk(Ptr, *const u8, usize, *const c_char) -> c_int;
}

pub(super) const NO_CREDENTIALS: c_int = 0x2e;

unsafe extern "C" fn discard_log(_: *const c_char) {}

impl Fido {
    pub(super) fn check(&self, code: c_int, action: &str) -> Result<(), String> {
        let cause = match code {
            0 => return Ok(()),
            0x31 => "Incorrect security key PIN".to_owned(),
            0x32 => "The security key PIN is blocked".to_owned(),
            0x34 => "The PIN is temporarily blocked. Reconnect the security key".to_owned(),
            0x35 => "Set a PIN on this security key before managing passkeys".to_owned(),
            // SAFETY: libfido2 returns a static NUL-terminated description of this code.
            _ => unsafe { label((self.fido_strerr)(code)) }
                .unwrap_or_else(|| format!("libfido2 error {code}")),
        };
        Err(format!("Unavailable:{action}: {cause}"))
    }
}

/// Bound and sanitize labels read from a live libfido2 object.
pub(super) unsafe fn label(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: Callers pass a string returned by libfido2 from a live object.
    let bytes = unsafe { CStr::from_ptr(ptr) }.to_bytes();
    let text: String = String::from_utf8_lossy(&bytes[..bytes.len().min(128)])
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect();
    (!text.trim().is_empty()).then_some(text)
}

pub(super) struct DeviceInfo<'a> {
    fido: &'a Fido,
    pub(super) ptr: Ptr,
    capacity: usize,
}

impl<'a> DeviceInfo<'a> {
    pub(super) fn new(fido: &'a Fido, capacity: usize) -> Result<Self, String> {
        // SAFETY: This allocates an array whose capacity is tracked for its destructor.
        let ptr = unsafe { (fido.fido_dev_info_new)(capacity) };
        if ptr.is_null() {
            return Err("Unavailable:Cannot allocate the security key inventory".into());
        }
        Ok(Self {
            fido,
            ptr,
            capacity,
        })
    }
}

impl Drop for DeviceInfo<'_> {
    fn drop(&mut self) {
        // SAFETY: This frees the exact allocated device info array, once.
        unsafe { (self.fido.fido_dev_info_free)(&mut self.ptr, self.capacity) };
    }
}

pub(super) struct CredentialInfo<'a> {
    _fido: &'a Fido,
    pub(super) ptr: Ptr,
    free: unsafe extern "C" fn(*mut Ptr),
}

impl<'a> CredentialInfo<'a> {
    pub(super) fn new(
        fido: &'a Fido,
        allocate: unsafe extern "C" fn() -> Ptr,
        free: unsafe extern "C" fn(*mut Ptr),
    ) -> Result<Self, String> {
        // SAFETY: Callers provide the matching allocator and destructor for one object type.
        let ptr = unsafe { allocate() };
        if ptr.is_null() {
            return Err("Unavailable:Cannot allocate the passkey inventory".into());
        }
        Ok(Self {
            _fido: fido,
            ptr,
            free,
        })
    }
}

impl Drop for CredentialInfo<'_> {
    fn drop(&mut self) {
        // SAFETY: This runs the matching libfido2 destructor once.
        unsafe { (self.free)(&mut self.ptr) };
    }
}
