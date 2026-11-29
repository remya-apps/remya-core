# USB security key passkeys

Remya Core uses the system's BSD-licensed libfido2 to manage discoverable
credentials on connected USB FIDO2 authenticators. The key must support
credential management, have a PIN, and be accessible to the desktop user through
the usual hidraw device permissions. A missing libfido2, an inaccessible key,
and an unsupported key are reported through the feature's availability and
device status. If libfido2 cannot discover an unreadable device, inventory may
be empty.

Core passes the PIN to libfido2 only during the requested operation. The client
writes the PIN to a closed, anonymous pipe carried as a Unix FD. Core zeroizes
its PIN buffer and disables libfido2 protocol logging. It serializes key
operations and does not store PINs, credentials or device selections. The
public device ID identifies the current device node generation. Users must
rescan and select the key again after reconnecting it. Credential IDs in API
replies are hashes of authenticator credential identifiers.

Deletion opens the selected key, enumerates its current credentials, and
requires an exact, unambiguous match before writing. It then reads the same key
back and reports verification failures separately. The operation deletes the
copy on the selected security key. A site can still hold its corresponding
registration and other authenticators can hold their own passkeys.

Rust tests cover PIN transport and selection of a unique current credential.
An isolated libfido2 fixture exercised USB device discovery, incorrect PIN
handling, listing, single-credential deletion, readback, and stale selection.
Physical verification requires a disposable test credential on a real FIDO2
security key. See [libfido2 credential management](https://developers.yubico.com/libfido2/Manuals/fido_credman_get_dev_rk.html).
