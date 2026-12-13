#!/usr/bin/env python3
"""End-to-end input check: the real service against a nested Hyprland.

Uses a nested compositor, a private session bus and isolated XDG roots, so the
user's input settings, shortcuts and configuration are never touched.

    python tests/input_smoke.py [path/to/remyad]
"""
from contextlib import ExitStack
import json
import subprocess
import sys
from pathlib import Path

import _smoke

ROOT = _smoke.ROOT
SERVICE = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "target/debug/remyad"
MAIN = 'hl.config({ misc = { disable_hyprland_logo = true, disable_splash_rendering = true } })\n' \
    'hl.config({ input = { repeat_rate = 38 }, cursor = { zoom_factor = 1.25 } })\n' \
    'hl.bind("SUPER + Q", hl.dsp.window.close(), { description = "Window: Close" })\n' \
    'hl.bind("SUPER + J", hl.dsp.exec_cmd("true"))\n'


def main():
    with ExitStack() as stack:
        home, config, hypr, _, env, hyprctl = stack.enter_context(
            _smoke.nested_hyprland("remya-input-smoke-", MAIN)
        )
        def binds():
            return {(b["modmask"], b["key"].lower()) for b in json.loads(hyprctl("-j", "binds"))}

        service = stack.enter_context(
            _smoke.managed_process([str(SERVICE)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
        )

        def call(method, *args, ok=True):
            return _smoke.gdbus_call(method, *args, ok=ok, env=env)

        _smoke.wait_service_ready(env=env, process=service)

        owned = hypr / "remya-settings/input.lua"
        state = call("Get", "input")
        assert state["error"] is None and state["write_blocked"] is None, state
        assert not state["conflict"] and not owned.exists(), "first use changed the system"
        assert (hypr / "hyprland.lua").read_text() == MAIN

        # A nested session has no physical touchscreen. The preference can be
        # read from Hyprland, but can't be written through Core without one.
        touch_output = "touch.mapping-output"
        assert state["touchscreens"] == [] and state["touch_displays"] == []
        assert state["system"][touch_output] == "[[Auto]]"
        assert call("Get", touch_output)["availability"] == "unavailable"
        assert "No touchscreen detected" in call("Set", touch_output, f"'{json.dumps('DP-1')}'", ok=False)
        assert not owned.exists()
        assert hyprctl("eval", 'hl.config({ input = { touchdevice = { output = "DP-1" } } })').strip() == "ok"
        assert call("Get", "input")["system"][touch_output] == "DP-1"
        assert hyprctl("eval", 'hl.config({ input = { touchdevice = { output = "" } } })').strip() == "ok"
        assert call("Get", "input")["system"][touch_output] == ""
        assert hyprctl("eval", 'hl.config({ input = { touchdevice = { output = "[[Auto]]" } } })').strip() == "ok"

        # Options apply live, persist through the managed require and survive a reload.
        call("Set", "mouse.pointer-speed", "0.4")
        call("Set", "touchpad.tap-to-click", "false")
        assert "require(\"remya-settings.input\")" in (hypr / "hyprland.lua").read_text()
        hyprctl("reload")
        _smoke.wait_until(
            lambda: json.loads(hyprctl("-j", "getoption", "input:sensitivity"))["float"] == 0.4,
            "sensitivity after reload",
            timeout=5,
        )
        assert json.loads(hyprctl("-j", "getoption", "input:touchpad:tap-to-click"))["bool"] is False
        assert "InvalidArgument" in call("Set", "mouse.pointer-speed", "4", ok=False)

        # Refresh saves the live option without changing the compositor files.
        before = owned.read_text()
        hyprctl("eval", "hl.config({ input = { sensitivity = -0.2 } })")
        state = call("Get", "input")
        assert not state["conflict"] and state["saved"]["mouse.pointer-speed"] == -0.2, state
        assert owned.read_text() == before
        call("Set", "mouse.natural-scroll", "true")
        # The compositor reloads the existing Lua value after the other write.
        _smoke.wait_until(
            lambda: json.loads(hyprctl("-j", "getoption", "input:sensitivity"))["float"] == 0.4,
            "sensitivity after the unrelated compositor reload",
            timeout=5,
        )
        state = call("Get", "input")
        assert not state["conflict"] and state["saved"]["mouse.pointer-speed"] == 0.4, state

        # Older managed snapshots adopt the compositor's new fields without a conflict.
        call("Manage", "desktop")
        for group, prefix, key, expected in [
            ("input", "accessibility-keyboard.compositor-", "repeat-rate", 38),
            ("desktop", "magnifier.", "zoom-factor", 1.25),
        ]:
            snapshot = config / "remya/system" / f"{group}.toml"
            original = snapshot.read_text()
            lines = original.splitlines(keepends=True)
            snapshot.write_text("".join(line for line in lines if prefix not in line))
            assert snapshot.read_text() != original
            observed = call("Get", group)
            assert not observed["conflict"] and observed["saved"][prefix + key] == expected

        # Session-wide keyboard accessibility and the pointer-centered magnifier.
        for name, value in [("numlock-by-default", True), ("repeat-rate", 0),
                            ("repeat-delay", 800), ("resolve-binds-by-sym", True)]:
            call("Set", "accessibility-keyboard.compositor-" + name, json.dumps(value))
        for name, value in [("zoom-factor", 2.25), ("zoom-detached-camera", False),
                            ("zoom-rigid", True), ("zoom-disable-aa", True)]:
            call("Set", "magnifier." + name, json.dumps(value))
        hyprctl("reload")
        controls = {entry["name"]: entry["current"] for entry in json.loads(hyprctl("-j", "descriptions"))}
        assert controls["input:numlock_by_default"] is True
        assert controls["input:repeat_rate"] == 0 and controls["input:repeat_delay"] == 800
        assert controls["input:resolve_binds_by_sym"] is True
        assert controls["cursor:zoom_factor"] == 2.25
        assert controls["cursor:zoom_detached_camera"] is False
        assert controls["cursor:zoom_rigid"] is True and controls["cursor:zoom_disable_aa"] is True
        assert not call("Get", "input")["conflict"] and not call("Get", "desktop")["conflict"]
        assert "InvalidArgument" in call("Set", "accessibility-keyboard.compositor-repeat-rate", "201", ok=False)
        assert "InvalidArgument" in call("Set", "magnifier.zoom-factor", "0.99", ok=False)
        call("Set", "magnifier.zoom-factor", "1")
        assert json.loads(hyprctl("-j", "getoption", "cursor:zoom_factor"))["float"] == 1

        # Shortcuts: conflicts need replace, keycodes become key names, restore reloads.
        add = {"keys": "SUPER + code:24", "action": "command", "command": "true", "description": "Smoke", "replace": False}
        assert "already used" in call("Set", "keyboard-shortcuts.add", json.dumps(add), ok=False)
        lookup = call("Get", "keyboard-shortcuts.lookup:" + json.dumps({"keys": "SUPER + code:24"}))
        assert lookup["keys"] == "SUPER + q" and lookup["conflicts"][0]["description"] == "Window: Close"
        state = call("Set", "keyboard-shortcuts.add", json.dumps({**add, "replace": True}))
        assert state["custom"][0]["keys"] == "SUPER + q" and state["disabled"][0]["keys"] == "SUPER + Q"
        assert [b for b in json.loads(hyprctl("-j", "binds")) if b["key"].lower() == "q"][0]["description"] == "Smoke"
        call("Set", "keyboard-shortcuts.disable", json.dumps({"keys": "SUPER + J", "disabled": True}))
        assert (64, "j") not in binds()
        call("Set", "keyboard-shortcuts.disable", json.dumps({"keys": "SUPER + J", "disabled": False}))
        assert (64, "j") in binds()
        call("Set", "keyboard-shortcuts.remove", json.dumps({"keys": "SUPER + q"}))
        # Window group actions compile and read back as labelled shortcuts.
        for keys, action in [("SUPER + G", "group"), ("SUPER + TAB", "group-next")]:
            state = call("Set", "keyboard-shortcuts.add", json.dumps({**add, "keys": keys, "action": action, "command": ""}))
            assert any(s["action"] == action for s in state["custom"]), state["custom"]
        labels = {e["keys"]: e["actions"] for e in call("Get", "input")["shortcuts"]}
        assert labels["SUPER + g"] == ["Group or ungroup windows"], labels
        assert labels["SUPER + Tab"] == ["Switch tab in group"], labels
        for keys in ["SUPER + g", "SUPER + Tab"]:
            call("Set", "keyboard-shortcuts.remove", json.dumps({"keys": keys}))

        # Recording suspends compositor shortcuts in a pass-through submap.
        call("Set", "keyboard-shortcuts.record", "true")
        assert json.loads(hyprctl("-j", "submap")) == "remya-settings-record"
        call("Set", "keyboard-shortcuts.record", "false")
        assert json.loads(hyprctl("-j", "submap")) == "default"

        # A hand-edited file is never overwritten.
        owned.write_text(owned.read_text() + 'hl.config({ input = { kb_layout = "us" } })\n')
        state = call("Get", "input")
        assert state["write_blocked"], state
        call("Set", "mouse.natural-scroll", "true", ok=False)
        assert owned.read_text().endswith('kb_layout = "us" } })\n')
        print("input smoke test passed")


if __name__ == "__main__":
    main()
