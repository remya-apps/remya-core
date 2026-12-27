# XDG layout and Core installation

Only absolute XDG roots are used. Missing or relative values fall back to absolute
`HOME`: `.config`, `.cache`, `.local/share`, and `.local/state` respectively.

| Owned files | Release root | `--debug-root <repo>` root |
| --- | --- | --- |
| System feature snapshots | `$XDG_CONFIG_HOME/remya/system/` | `<repo>/config/system/` |
| Application preferences | `$XDG_CONFIG_HOME/remya/<config>/settings.toml` | `<repo>/config/<config>/settings.toml` |
| Shared Remya preferences | `$XDG_CONFIG_HOME/remya/shared/` | `<repo>/config/shared/` |
| Cache | `$XDG_CACHE_HOME/remya/core/` | `<repo>/config/cache/` |
| Data | `$XDG_DATA_HOME/remya/core/` | `<repo>/config/data/` |
| State | `$XDG_STATE_HOME/remya/core/` | `<repo>/config/state/` |

System filenames remain `display.toml`, `auto-brightness.toml`, `night-light.toml`, `input.toml`,
`desktop.toml`, `appearance.toml` (desktop light/dark snapshot), `themes.toml`, `text-size.toml`, `language.toml`, `hostname.toml`,
`default-apps.toml`, `startup.toml`, `network.toml`, `background.toml`, `power.json`,
`power.runtime.json`, `cameras.toml`, `date-time.toml`, `cleanup.toml`, `kiosk.json`,
`appimages.toml`, `updates.json`, and the user-selected `avatar.png`.
Shared files are `theme.toml` (version and `[theme]`, see
`config/shared/theme.example.toml`), `formats.toml` (version and `[formats]`, time and
date formats for Remya apps, created on first write), `interface.toml` (version and
`[interface]`, language of Remya apps, created on first write), `typography.toml` (version and
`[typography]`, font lists for Remya apps, created on first write), `code-theme.toml`
(version and `[code-theme]`, light and dark code theme choices, created on first
write; One Light and One Dark Pro are bundled defaults), `accent.toml` (wallpaper accent), and `ai.toml`
(custom AI endpoints, no application-specific preference table).

The [portable theme backup](public-api.md#theme-backup) is a user-selected
JSON export of the effective Material theme. Restore writes the configured
shared `theme.toml` atomically.

`google-oauth-client.json` is the optional Google Desktop OAuth client
configuration in the shared root. Install it from the Google Cloud console
with mode `0600`. Refresh tokens and granted account metadata live in the
user's Secret Service keyring, together with the Google avatar sync preference.
See [Google account](google-account.md).

Cache contains `models-dev.json`, `background-previews/`, and any synced
profile photo as `google-avatar-<account hash>.png`. The private
`google-calendar/` subdirectory contains account-scoped Calendar snapshots
with synchronization tokens. Google OAuth credentials and refresh tokens
are kept separately. Imported wallpapers
live in data `backgrounds/`. Downloaded code themes live in data `code-themes/`
as `<curated id>.<tmTheme|json>` or `url-<first 16 hex digits of SHA-256(url)>.<tmTheme|json>`;
the directory is created on the first download. Battery history is state `power.sqlite3`, with SQLite
WAL/SHM files beside it. Generated debug files are ignored by Git.
Automatic brightness stores its opt-in, source selection, sampling interval and
per-display learned curves in the system root's `auto-brightness.toml`.
The first successful Set creates this file. A camera measurement temporarily
writes `auto-brightness-camera.json` in the state root to recover the camera's
controls after an interrupted measurement. The file is removed after restoration.
See [automatic brightness](auto-brightness.md).
Camera preview frames are process-local memory owned by the Settings GUI; the
optional Core camera preview library writes no configuration, data or cache.

Hyprland paths remain under `$XDG_CONFIG_HOME/hypr`, including
`remya-settings/*.lua`, `monitors.lua`, `hyprsunset.conf`, `hypridle.conf`, and
`hyprpaper.conf`. The touchscreen display preference shares `input.toml` and
`remya-settings/input.lua` with mouse, touchpad and shortcut preferences.
Debug roots do not redirect host integration files. Custom AI
keys still use Secret Service with the unchanged `top.remya.settings` application attribute value;
CodexBar retains its own configuration and credential storage.
Search and indexing uses LocalSearch's per-user GSettings configuration and
keeps no Remya snapshot. Use an isolated GSettings backend for write tests.

## Application registrations

App-owned schemas are installed in `$XDG_DATA_HOME/remya/apps/<id>.json` or
`<XDG_DATA_DIRS entry>/remya/apps/<id>.json`. Absolute data roots are searched in
XDG order; relative entries are ignored and the first filename wins, including
invalid registrations. Desktop actions use the same roots at
`applications/<desktop-id>.desktop`. Debug roots redirect app preference storage
only; registrations and desktop files still use the XDG data roots. Set temporary
XDG variables to isolate discovery during tests.

Registration ids/configs are validated before any path is constructed. Missing
keys use registered defaults; reads and discovery never create settings files.
Added, changed and removed registrations apply to the next application request
without `Reload` or a Core restart. Removed apps leave their preference files
untouched and become unavailable. See [app preferences](app-preferences.md#application-owned-preferences).

## Managed on demand

A system feature is managed iff its saved configuration exists. Refreshing an
unmanaged feature only observes the system and updates its in-memory snapshot;
it writes no snapshot and reports no conflict. `remya manage <feature>` /
`Manage(s feature)` atomically saves the current complete snapshot. Successful
Set or Resolve starts management too. For managed features, validated external changes update the corresponding
values in the existing Remya snapshot atomically. Refresh never applies them
back to the desktop. Unresolved differences and detection or persistence errors
remain visible. See [reconciliation](public-api.md#initialization-conflicts-and-scheduling). Live-state exclusions are unchanged. The
Remya-owned shared theme may initialize on first read.

## Backlight controller opt-in

For a built-in panel verified to remain visible at raw brightness 1, set
`REMYA_BACKLIGHT_RAW_ONE` in the `top.remya.core.service` environment to the
absolute canonical sysfs path of that controller. Obtain the path with
`readlink -f /sys/class/backlight/<controller>`. For a persistent opt-in,
use `systemctl --user edit top.remya.core.service` and set
`Environment="REMYA_BACKLIGHT_RAW_ONE=/sys/devices/…/<controller>"` in the
`[Service]` section, then restart the unit. Clear the opt-in and restart if
the panel is replaced or its minimum is unsuitable. Changing the policy
does not change the current hardware level.

When first testing a lower raw level, arrange an independent timed restore
to the previous visible level. The opt-in matches only that canonical
controller path and applies only to kernel backlights. Core uses the
conservative 1% raw floor for other controllers.

## Build and install

```sh
cargo build --release -p remya_service -p remya_updates
(cd packages/remya_client && fvm dart pub get)
(cd tool && fvm dart pub get)
fvm dart compile exe tool/remya_cli.dart -o target/release/remya
python tool/install.py
```

The installer stages only `remyad`, `remya-core-update`, and `remya` from
`target/release/`, then swaps `$XDG_DATA_HOME/remya/remya_core/` by rename.
It creates `~/.local/bin/remya`, refusing unrelated files or symlinks. It asks a
running installed Core to Quit before replacement; a refused Quit (a system
update is running) aborts the update. Clients may re-activate the old daemon
meanwhile; the swap by rename and the final unit restart still replace it.

D-Bus activation uses `$XDG_DATA_HOME/dbus-1/services/top.remya.Core1.service`
from `packaging/top.remya.Core1.service`, with the installed daemon substituted
for `@REMYAD@` and `SystemdService=top.remya.core.service`. The user unit at
`$XDG_DATA_HOME/systemd/user/top.remya.core.service` uses `Type=dbus`,
`BusName=top.remya.Core1`, and `WantedBy=graphical-session.target`; the installer
reloads systemd, enables and restarts it. It installs no Settings GUI files and
never modifies the old `remya_settings` install.

For Settings operations that require administrator authorization, the system
package supplies a root-owned `/usr/lib/remya-core/remyad`. For a source
installation, run `sudo python tool/install.py --privileged-helper` after
building the release daemon and when updating it. This installs
`/usr/local/libexec/remya-core-privileged`. Settings uses the existing polkit
prompt when it opens. Read-only clients need only the per-user installation.

The optional root updater is installed separately with
`sudo python tool/install_system_updater.py`, using `target/release/remya-core-update`
as its source. Normal Core installation does not request root privileges.

The optional [Kiosk sign-in session](kiosk.md#login-session-deployment) has a
separate administrator installer for the launcher and display-manager entry.

## Moving existing configuration

There is no automatic migration and no old-path fallback. Stop Core before moving
files. The commands below use the default HOME locations; substitute your absolute
XDG roots if customized. Run only the `mv` lines whose source exists, and check for
existing destination files before moving.

```sh
mkdir -p ~/.config/remya/system ~/.config/remya/shared
mkdir -p ~/.cache/remya/core ~/.local/state/remya/core ~/.local/share/remya/core
mv ~/.config/remya/settings/display.toml ~/.config/remya/system/display.toml
mv ~/.config/remya/settings/night-light.toml ~/.config/remya/system/night-light.toml
mv ~/.config/remya/settings/input.toml ~/.config/remya/system/input.toml
mv ~/.config/remya/settings/desktop.toml ~/.config/remya/system/desktop.toml
mv ~/.config/remya/settings/themes.toml ~/.config/remya/system/themes.toml
mv ~/.config/remya/settings/text-size.toml ~/.config/remya/system/text-size.toml
mv ~/.config/remya/settings/language.toml ~/.config/remya/system/language.toml
mv ~/.config/remya/settings/hostname.toml ~/.config/remya/system/hostname.toml
mv ~/.config/remya/settings/default-apps.toml ~/.config/remya/system/default-apps.toml
mv ~/.config/remya/settings/startup.toml ~/.config/remya/system/startup.toml
mv ~/.config/remya/settings/network.toml ~/.config/remya/system/network.toml
mv ~/.config/remya/settings/background.toml ~/.config/remya/system/background.toml
mv ~/.config/remya/settings/power.json ~/.config/remya/system/power.json
mv ~/.config/remya/settings/power.runtime.json ~/.config/remya/system/power.runtime.json
mv ~/.config/remya/settings/cameras.toml ~/.config/remya/system/cameras.toml
mv ~/.config/remya/settings/date-time.toml ~/.config/remya/system/date-time.toml
mv ~/.config/remya/settings/cleanup.toml ~/.config/remya/system/cleanup.toml
mv ~/.config/remya/settings/appimages.toml ~/.config/remya/system/appimages.toml
mv ~/.config/remya/settings/updates.json ~/.config/remya/system/updates.json
mv ~/.config/remya/settings/avatar.png ~/.config/remya/system/avatar.png
mv ~/.config/remya/settings/config.toml ~/.config/remya/shared/theme.toml
mv ~/.config/remya/settings/accent.toml ~/.config/remya/shared/accent.toml
mv ~/.config/remya/settings/remya-ai.toml ~/.config/remya/shared/ai.toml
mv ~/.cache/remya/settings/models-dev.json ~/.cache/remya/core/models-dev.json
mv ~/.cache/remya/settings/background-previews ~/.cache/remya/core/background-previews
mv ~/.local/state/remya/settings/power.sqlite3* ~/.local/state/remya/core/
mv ~/.local/share/remya/settings/backgrounds ~/.local/share/remya/core/backgrounds
```

Before restarting, remove the `[bar]` table from the moved `ai.toml`; that table is
no longer accepted. Theme content is unchanged. App-specific Bar/Launcher files
are read only through an installed app-preferences registration.
