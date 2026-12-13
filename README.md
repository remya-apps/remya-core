# Remya Core

Shared backend for the Remya applications on Hyprland/Linux: [Bar](https://github.com/remyhuang03/remya-bar), [Launcher](https://github.com/remyhuang03/remya-launcher), [Screen Capture](https://github.com/remyhuang03/remya-screen-capture) and [Settings](https://github.com/remyhuang03/remya-settings). Each application depends only on Remya Core, so any one of them can be installed on its own.

> [!CAUTION]
> This is a beta release. Interfaces can change between releases.

## Contents

- `remyad`: the resident Rust daemon on the session bus as `top.remya.Core1`, started by the `top.remya.core.service` user unit or by D-Bus activation.
- `remya`: a CLI with full parity to the D-Bus API.
- `remya-core-update`: the root updater that runs one fixed `pacman -Syu` through pkexec.
- `packages/remya_client`: the pure-Dart client.
- `packages/remya_ui`: the shared Flutter theme and settings UI components.
- [`packages/remya_file_icons`](packages/remya_file_icons) provides Material Icon Theme artwork, file matching and theme-aware Flutter tiles.

## Settings tiers

| Tier   | Owner                                                     | Location                                     |
| ------ | --------------------------------------------------------- | -------------------------------------------- |
| System | feature crates in `crates/`                               | `$XDG_CONFIG_HOME/remya/system/`             |
| Shared | theme, fonts, time and date formats, accent, AI providers | `$XDG_CONFIG_HOME/remya/shared/`             |
| App    | each app's registration in `remya/apps/<id>.json`         | `$XDG_CONFIG_HOME/remya/<app>/settings.toml` |

A system feature becomes managed after an explicit Manage call (including when its page opens in Settings), a successful Set, or a successful Resolve. Installing Bar alone takes over nothing. See [XDG layout](docs/xdg-layout.md), [public API](docs/public-api.md) and [app preferences](docs/app-preferences.md).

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
inputs.remya-core.url = "tarball+https://github.com/remyhuang03/remya-core/releases/download/v0.4.0/remya-core-0.4.0-nix-x86_64.tar.gz";
```

The module installs the CLI, user service and D-Bus activation. Each Remya
app’s NixOS module already includes its matching Core package. Use NixOS for
system updates.

### Arch Linux (manual release archive)

Download one Linux x86_64 archive and its `SHA256SUMS` into an empty directory.
Use an archive whose installer supports `--privileged-helper` for Settings
authorization. [GitHub Releases](https://github.com/remyhuang03/remya-core/releases)

```bash
sha256sum -c SHA256SUMS
tar --zstd -xf ./remya_core-*-linux-x86_64.tar.zst
cd ./remya_core-*-linux-x86_64
sudo python tool/install.py --privileged-helper
python tool/install.py
```

The administrator command installs the helper Settings uses for authorized
system changes. Run it again when upgrading Core. The user installer adds the
`remya` command, D-Bus activation and a user service that starts with the
graphical session. Enable the optional system updater separately
when installing outside the system package manager. See
[build, installation and migration instructions](docs/xdg-layout.md).

## NixOS development

See [NixOS debugging](docs/nixos-debug.md) for the development shell, a private
D-Bus smoke test, and running Core alongside Remya apps in a Hyprland VM.

## License

[PolyForm Noncommercial License 1.0.0](LICENSE).
