# AppImages

Apps > AppImages manages AppImage applications kept in one folder, `$HOME/AppImages`. The folder is fixed so updates, launchers and command links always find the same file. It is not configurable.

## What it does

- **Install** copies a chosen `.AppImage` into the folder as `<Name>.AppImage`, where `Name` comes from the image's desktop entry. The original file stays where it was. Opening an AppImage from a file manager uses the hidden `top.remya.settings.appimage.desktop` handler (`remya install-appimage <path>`). The handler installs the file and opens this page.
- **Launcher integration** writes `$XDG_DATA_HOME/applications/<id>.desktop` and gives the image's icon its own file under `$XDG_DATA_HOME/icons/`. A safe embedded desktop ID is kept when it is free across the XDG application directories and Flatpak exports. Nested desktop files reserve the ID formed by replacing their relative path separators with dashes. An unavailable ID falls back to `appimage-<name>.desktop`, with a numeric suffix when needed. Core refreshes an existing launcher when its visible entry executes the exact image path. If integration fails after copying the image, the image stays in the library and integration can be retried there. The launcher copies standard descriptive keys (`Name`, `GenericName`, `Comment`, `Categories`, `Keywords`, `MimeType`, `StartupWMClass`, `StartupNotify`, `Terminal`, `OnlyShowIn`, `NotShowIn`, `PrefersNonDefaultGPU`, `SingleMainWindow`, their translations) and `X-` extensions from the image. It generates `Exec=env DESKTOPINTEGRATION=1 "<path>"` with the image's file field code.
- **Update sources** are resolved in this order:
  1. a source the user saved;
  2. the image's embedded `.upd_info`;
  3. the launcher's `X-AppImage-UpdateURL`.

  Accepted sources:
  - `https://github.com/<owner>/<repo>`, which uses the latest release's AppImage for this CPU architecture;
  - `gh-releases-zsync|owner|repo|tag|glob`;
  - `zsync|<https URL>`;
  - an https `.zsync` URL.
- **Accepted versions** apply per application to GitHub sources that follow new releases. A source with a fixed tag, such as `continuous`, and a zsync URL have nothing to choose from.
  - *Pre-releases* are skipped by default. A published `latest-pre` or `latest-all` source includes them until the user chooses.
  - A *version pattern* is a regular expression ([Rust syntax](https://docs.rs/regex/latest/regex/#syntax)) searched for in the release tag, for example `^v1\.`. With a pattern or pre-releases, the highest accepted version among the newest 100 releases that carry an AppImage is used. Versions order as in Semantic Versioning; tags that are not versions keep GitHub's newest-first order.
  - Without a pattern, a release older than the installed version is never offered, so a manually installed pre-release stays until a release catches up. A pattern is an explicit choice and may move to an older release.
- **Check** compares the published SHA-256 (GitHub `digest`) or zsync SHA-1 with the installed file. Without a checksum, a size change counts as a new build. Automatic checks and *Check for updates* first read the tag behind `https://github.com/<owner>/<repo>/releases/latest`, which uses no API quota; when it equals the installed version, the application is up to date without an API request. Checking one application always compares the file.
- **GitHub requests** use the REST API, which allows 60 anonymous requests an hour per public IP address. Others behind the same VPN or NAT share that quota. Release data is reused for five minutes, and after a rate-limited reply (403 or 429) no API request is sent until the time in `retry-after` or `x-ratelimit-reset`. The limit is reported once as `github_limited_until` instead of as an error on every application. Only a new release, a version rule or checking a single application needs the API, so an application without a new release is unaffected by the limit. *Use GitHub CLI sign-in* (off by default) sends the same read-only requests through `/usr/bin/gh`, whose account has its own larger quota; the token never reaches remyad. Settings shows it while GitHub limits requests or it is on.
- **Update** uses a zsync delta when the release publishes one, and the whole file otherwise; a failed delta falls back to the whole file. The download is written to `.<id>.part` beside the image. It must be an AppImage and match the published checksum before it is renamed over the installed file, so the path, launchers and command links stay valid. The launcher is then refreshed with the new version.
- **Progress** uses a Material circular indicator around the application icon in both the list and details. Downloading/comparing with a known total displays a determinate fraction; other stages remain indeterminate. Status text and cancellation stay available, with cancellation disabled during the final installation step. Byte counts and download speeds select B, KiB, MiB, GiB or larger units rather than always displaying MiB. Progress is published once a second as `Changed("appimages", state)` while work runs. Each job reports a `status` (`queued`, `checking`, `comparing`, `downloading`, `installing`), `bytes`, `total` and `speed` in bytes per second. Cancel stops the download and removes partial files.
- **Automatic checks** run at most once a day while the resident service is running, with failed attempts spaced an hour apart, or sooner when the GitHub limit resets (at least 15 minutes after the last attempt). A retry repeats only the applications that failed. When **Install updates automatically** is on, available updates are installed as they are found. Checks are on by default; automatic installation is off.
- **Move to Trash** uses the desktop Trash through GIO. It also removes the launcher, hidden URL or folder handlers whose executable is the same image, the app's icon when no other entry uses it, and command links in `~/.local/bin` that point at the image. Application data in the home folder is kept.

Portable home or configuration folders (`.home`, `.config`) are intentionally not provided.

## Safety

Images are never executed to read metadata. The service limits each ELF table read to 1 MiB and `.upd_info` to 4 KiB. It identifies `.upd_info` by its exact section name and reads the SquashFS payload with [`backhand`](https://crates.io/crates/backhand). Payload symlinks resolve lexically inside the image. Only the top-level desktop file (1 MiB limit) and icon (16 MiB limit) are read into memory. DwarFS payloads are reported as unsupported.

Every request uses https through `ureq` with `https_only`, including redirects and zsync block requests. Hand-entered sources must be https. Release assets for another CPU architecture are ignored. `backhand` is built without `lzo`, whose Rust implementation is GPL-2.0.

## Preferences

`appimages.toml`, under the [system configuration root](xdg-layout.md), stores `auto_check`, `auto_update`, `github_cli`, `last_check` (epoch seconds) and the per-app `source`, `updates_disabled`, `prereleases` and `version_pattern` choices. It is written atomically. A malformed file is reported and never overwritten. These are Core-owned update preferences with no external system counterpart to reconcile.

## References and reused work

- [AppImage update information](https://github.com/AppImage/AppImageSpec/blob/master/draft.md#update-information)
- [zsync-rs](https://crates.io/crates/zsync-rs) (MIT)
- [backhand](https://crates.io/crates/backhand) (MIT OR Apache-2.0)

The feature scope follows [AppManager](https://github.com/kem-a/AppManager) at the product level only; AppManager is GPL-3.0, so no code is taken from it. [`appimageupdate`](https://crates.io/crates/appimageupdate) was not used: it renames the installed file away for the whole download, and it derives the output path from the control file. [`appimage-rs`](https://crates.io/crates/appimage-rs) was not used because it always enables backhand's GPL-2.0 `lzo` codec.

## Verification

- Rust unit tests cover:
  - source parsing and https enforcement;
  - installed-application classification requiring a real library image as the launcher executable;
  - architecture and glob asset selection;
  - the checksum-then-size update decision;
  - release filters, version ordering, the downgrade guard and rate-limit handling;
  - ELF `.upd_info` and payload-offset reading, including exact section names and out-of-range tables;
  - payload link confinement;
  - desktop entry rendering that drops image commands and quotes paths;
  - preservation of unused embedded IDs, collision fallback for nested entries and Flatpak exports, and removal based on the parsed executable;
  - preference persistence, damaged-file retention, request validation, automatic-check spacing and icon-removal confinement.
- `../../remya-settings/test/service_controllers_test.dart` covers live progress state and visible rejected writes. `../../remya-settings/test/application_lists_test.dart` covers byte units, progress, indeterminate stages, cancellation, the rate-limit notice and release rules.
- `tests/interface_smoke.py` runs against the installed bundles with isolated XDG roots. It uses a real GridCraft release with 16 MiB zeroed. It installs through `install-appimage`, then checks:
  - the launcher with `desktop-file-validate`;
  - source changes over the CLI and over D-Bus;
  - a real zsync delta update with live progress and `Changed` signals;
  - byte-for-byte readback against the published release;
  - Move to Trash.
