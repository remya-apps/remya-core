#!/usr/bin/env python3
"""Explicitly install the Remya Kiosk login entry alongside existing sessions."""
import os
from pathlib import Path

from install_system_updater import write_atomic

LAUNCHER = Path("/usr/lib/remya-core/remya-kiosk-session")
ENTRY = Path("/usr/share/wayland-sessions/remya-kiosk.desktop")
MARKER = "X-Remya-Source-Install=true"


def main(root):
    if os.geteuid() != 0:
        raise SystemExit("Run with sudo: sudo python tool/install_kiosk_session.py")
    source = root / "target/release/remya-kiosk-session"
    if not source.is_file():
        raise SystemExit("Run cargo build --release -p remya_kiosk first")
    if not Path("/usr/bin/cage").is_file():
        raise SystemExit("Install the Cage package before installing the login session")

    data = source.read_bytes()
    text = (root / "packaging/remya-kiosk.desktop").read_text()
    if ENTRY.is_symlink() or LAUNCHER.is_symlink():
        raise SystemExit("The kiosk login destination contains a symbolic link")
    if ENTRY.exists():
        if not ENTRY.is_file() or MARKER not in ENTRY.read_text().splitlines():
            raise SystemExit(f"Refusing to replace a separately installed entry: {ENTRY}")
    elif LAUNCHER.exists() and (not LAUNCHER.is_file() or LAUNCHER.read_bytes() != data):
        raise SystemExit(f"Refusing to replace an unregistered launcher: {LAUNCHER}")

    write_atomic(LAUNCHER, data, 0o755)
    write_atomic(ENTRY, f"{text.rstrip()}\n{MARKER}\n".encode(), 0o644)
    print(f"Installed {ENTRY}")
    print("Select Remya Kiosk at sign-in with the configured unprivileged account")


if __name__ == "__main__":
    main(Path(__file__).resolve().parents[1])
