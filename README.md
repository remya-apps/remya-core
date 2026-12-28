# Remya Core

**English** | [简体中文](docs/README.zh-CN.md) | [繁體中文](docs/README.zh-TW.md) | [Русский](docs/README.ru.md) | [Deutsch](docs/README.de.md) | [Español](docs/README.es.md) | [日本語](docs/README.ja.md)

Shared backend for the Remya applications on Hyprland/Linux: [Bar](https://github.com/remya-apps/remya-bar), [Launcher](https://github.com/remya-apps/remya-launcher), [Screen Capture](https://github.com/remya-apps/remya-screen-capture) and [Settings](https://github.com/remya-apps/remya-settings). Each application depends only on Remya Core, so any one of them can be installed on its own.

> [!CAUTION]
> This is a beta release. Interfaces can change between releases.

## Contents

- `remyad`: the resident Rust daemon on the session bus as `top.remya.Core1`, started by the `top.remya.core.service` user unit or by D-Bus activation.
- `remya`: a CLI with full parity to the D-Bus API.
- `remya-core-update`: the root updater that runs one fixed `pacman -Syu` through pkexec.
- `packages/remya_client`: the pure-Dart client.
- `packages/remya_ui`: shared Flutter themes, settings controls and file previews.
- [`packages/remya_file_icons`](packages/remya_file_icons) provides Material Icon Theme artwork, file matching and theme-aware Flutter tiles.

## Settings tiers

| Tier   | Owner                                                     | Location                                     |
| ------ | --------------------------------------------------------- | -------------------------------------------- |
| System | feature crates in `crates/`                               | `$XDG_CONFIG_HOME/remya/system/`             |
| Shared | theme, fonts, language, formats, accent, AI providers      | `$XDG_CONFIG_HOME/remya/shared/`             |
| App    | each app's registration in `remya/apps/<id>.json`         | `$XDG_CONFIG_HOME/remya/<app>/settings.toml` |

Remya apps share one interface language. They follow the system language by default, or you can choose from 20 languages without changing the system locale. See [Interface language](docs/public-api.md#interface-language).

[Keyboard shortcuts](docs/input.md) can run when you press or release a key. You can bind the left or right Super key on its own to trigger an action on release.

A system feature becomes managed after an explicit Manage call (including when its page opens in Settings), a successful Set, or a successful Resolve. Installing Bar alone leaves system settings unmanaged.

When a managed preference changes outside Remya, Core updates its saved copy on refresh if it can verify the new value. This does not write back to the system. Core preserves pending confirmations and failed writes. See [XDG layout](docs/xdg-layout.md), [public API](docs/public-api.md) and [app preferences](docs/app-preferences.md).

[Automatic brightness](https://github.com/remya-apps/remya-core/blob/v0.7.0/docs/auto-brightness.md) adjusts each supported display independently. It is off by default. Core uses an ambient light sensor or a daylight estimate and only uses a camera if you select one. Camera readings can run every 1 to 120 minutes. Core pauses scheduled readings when it detects a covered camera.

## Installation

Core provides the `top.remya.Core1` session D-Bus API and the
`top.remya.core.service` user unit. On Arch Linux, install Core before the
other Remya applications.

### Arch Linux (AUR)

Choose `remya-core` to build from source or `remya-core-bin` for the prebuilt
x86_64 package. For example:

```bash
paru -S remya-core-bin
```

The AUR packages include the Settings authorization helper, the system updater
and the updater's polkit rule.
See [System updates](docs/updates.md#system-setup) for details.

### NixOS (x86_64)

To install Core on its own, add the release as a flake input. Include
`inputs.remya-core.nixosModules.default` in your NixOS module list and rebuild.

```nix
inputs.remya-core.url = "tarball+https://github.com/remya-apps/remya-core/releases/download/v0.7.0/remya-core-0.7.0-nix-x86_64.tar.gz";
```

The module installs the CLI, user service and D-Bus activation. Each Remya
app’s NixOS module already includes its matching Core package. Use NixOS for
system updates.

### Arch Linux (manual release archive)

Download the Linux x86_64 archive and `SHA256SUMS` from [Core 0.7.0](https://github.com/remya-apps/remya-core/releases/tag/v0.7.0) into an empty directory.

```bash
sha256sum -c SHA256SUMS --ignore-missing
tar --zstd -xf ./remya_core-0.7.0-linux-x86_64.tar.zst
cd ./remya_core-0.7.0-linux-x86_64
sudo python tool/install.py --privileged-helper
python tool/install.py
```

The administrator command installs the helper Settings uses for authorized
system changes. Run it again when upgrading Core. The user installer adds the
`remya` command, D-Bus activation and a user service that starts with the
graphical session. The optional Arch updater setup script is available in the Core source tree. See [System updates](https://github.com/remya-apps/remya-core/blob/v0.7.0/docs/updates.md#system-setup) and
[build, installation and migration instructions](docs/xdg-layout.md).

## Development

Build, checks and the NixOS shell: [Development](https://apps.remya.top/docs/core/development).

The reload-memory check, and the shared measurement used by Bar, Launcher and Screen Capture: [Benchmark](https://apps.remya.top/docs/core/benchmark).

## License

[PolyForm Noncommercial License 1.0.0](LICENSE).
