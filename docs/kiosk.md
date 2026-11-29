# Kiosk

Kiosk saves a single-application profile for the current account in
`$XDG_CONFIG_HOME/remya/system/kiosk.json`, defaulting to
`~/.config/remya/system/kiosk.json` (or `config/system/kiosk.json` under the
Core debug root). Opening Settings reads the profile. An explicit edit creates
or updates it atomically. Application choices are graphical entries from
`/usr/share/applications` whose desktop files and executable resolve to
trusted system paths. Core parses the application's Desktop Entry `Exec` as
arguments and starts the chosen application without a shell.

## Preview

Install the Arch Linux `cage` package to enable Preview on an active Wayland
desktop. The preview runs a nested Cage instance in a transient systemd user
scope with a private D-Bus session, Wayland socket and temporary home and XDG
directories. Preview files are discarded when it stops. Start verifies the
nested Wayland socket. Closing the application's window or stopping Preview
returns to the existing desktop. Core stops the scope with its processes on
shutdown. The preview uses the current Linux account and is suitable for
checking session behavior. An application still has that account's filesystem
permissions.

## Login session deployment

Use an existing dedicated account without administrator privileges and choose
a single-purpose application appropriate for the deployment. Sign in to its
ordinary desktop once and save the session name and application under
**Accounts → Kiosk**. The selected application's permanent data belongs to
that account.

For a source install, an administrator can install the optional static display
manager entry after installing the system Cage package:

```sh
cargo build --release -p remya_kiosk
sudo python tool/install_kiosk_session.py
```

The installer places the fixed launcher under `/usr/lib/remya-core/` and the
entry under `/usr/share/wayland-sessions/`. These are the paths system packages
can use for the same files. The installer leaves other sessions and accounts
available. Log out, select **Remya Kiosk** on a display manager that supports
Wayland session entries, and sign in as the dedicated account. The fixed launcher
refuses to run as root, validates the account's saved application again, and
hands the login session to Cage. The launcher leaves the account's normal
desktop, display manager defaults and automatic login policy untouched.

Closing the application ends the Cage session. To recover from a hung kiosk,
use a separate administrator login, identify the affected session with
`loginctl list-sessions`, and terminate that session using
`loginctl terminate-session <id>`. At the login screen, select the ordinary
desktop to correct or remove the profile. To remove a source-installed session
choice, remove its two installed files as an administrator.

## Verification

The backend tests exercise input and desktop ID validation, literal argv,
atomic persistence, corrupt profile preservation and startup without a saved
profile. A nested smoke test uses the systemd user manager and a native GUI
application to verify temporary profile isolation, startup, application exit,
failure before readiness, and scope cleanup on Stop. Run it with a system
desktop application ID on a disposable Wayland desktop:

```sh
REMYA_KIOSK_TEST_APP=org.pulseaudio.pavucontrol.desktop \
  cargo test -p remya_kiosk nested_cage_lifecycle_and_profile_isolation -- --ignored
```

The smoke test passed using the signed Arch Cage 0.3.1 package inside a
disposable headless Cage compositor with PulseAudio Volume Control as the
graphical application. The packaged login entry passes
`desktop-file-validate`. A formal login with a dedicated account needs an
actual display-manager sign-in on the deployment machine.
