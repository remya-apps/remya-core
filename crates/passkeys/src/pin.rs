use std::{
    fs::File,
    io::{ErrorKind, Read},
    os::{
        fd::{AsRawFd, OwnedFd},
        unix::fs::FileTypeExt,
    },
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

/// An ephemeral UTF-8 PIN with room for the terminating NUL libfido2 requires.
pub struct Pin(Zeroizing<Box<[u8]>>);

impl Pin {
    /// Read a PIN from a private pipe with a bounded size and deadline.
    /// The writer must close the write endpoint after the PIN.
    pub fn read(fd: OwnedFd) -> Result<Self, String> {
        let mut file = File::from(fd);
        let raw = file.as_raw_fd();
        if !file.metadata().is_ok_and(|m| m.file_type().is_fifo())
            || !std::fs::read_link(format!("/proc/self/fd/{raw}"))
                .is_ok_and(|path| path.as_os_str().as_encoded_bytes().starts_with(b"pipe:["))
        {
            return Err("InvalidArgument:Use an anonymous pipe for the PIN".into());
        }

        // Make the transferred endpoint nonblocking even if another holder drains it.
        // SAFETY: The owned descriptor remains open throughout both calls.
        let flags = unsafe { libc::fcntl(raw, libc::F_GETFL) };
        if flags < 0 || unsafe { libc::fcntl(raw, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
            return Err("InvalidArgument:Cannot read the PIN descriptor".into());
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut pin = Zeroizing::new(vec![0_u8; 64].into_boxed_slice());
        let mut count = 0;
        loop {
            if count == pin.len() {
                return Err("InvalidArgument:The PIN must be at most 63 UTF-8 bytes".into());
            }
            let ms = deadline
                .saturating_duration_since(Instant::now())
                .as_millis() as i32;
            let mut poll = libc::pollfd {
                fd: raw,
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: poll points to one initialized descriptor that file still owns.
            if ms == 0 || unsafe { libc::poll(&mut poll, 1, ms) } != 1 {
                return Err("InvalidArgument:Timed out reading the PIN".into());
            }
            match file.read(&mut pin[count..]) {
                Ok(0) => break,
                Ok(size) => count += size,
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
                Err(_) => return Err("InvalidArgument:Cannot read the PIN descriptor".into()),
            }
        }
        let valid = std::str::from_utf8(&pin[..count])
            .is_ok_and(|s| s.chars().count() >= 4 && !s.contains('\0'));
        if !valid {
            return Err(
                "InvalidArgument:The PIN must contain at least four UTF-8 characters".into(),
            );
        }
        Ok(Self(pin))
    }

    pub(crate) fn as_ptr(&self) -> *const libc::c_char {
        self.0.as_ptr().cast()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Write, pipe};

    fn pin(input: &[u8]) -> Result<Pin, String> {
        let (read, mut write) = pipe().unwrap();
        write.write_all(input).unwrap();
        drop(write);
        Pin::read(read.into())
    }

    #[test]
    fn private_pin_stream_is_bounded_and_requires_utf8_without_nul() {
        assert!(pin("秘密12".as_bytes()).is_ok());
        for invalid in [b"123".as_slice(), b"1234\0", &[b'a'; 64], b"123\xff"] {
            assert!(pin(invalid).is_err());
        }
        assert!(Pin::read(File::open("/dev/null").unwrap().into()).is_err());
    }
}
