"""Time an app's startup in both modes and sample its resident cost on Hyprland."""

from contextlib import contextmanager
from dataclasses import dataclass
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import tempfile
import time

from residency import residency

DAY = 86400
LINE = re.compile(r"\[(\d\d):(\d\d):(\d\d\.\d+)\] (?:\{.*?\})?\s*(?:-> )?(\w+)#(\d+)\.(\w+)\((.*)\)$")


@dataclass(frozen=True)
class App:
    executable: Path
    unit: str
    preference: str
    namespace: str
    open: tuple[str, ...]
    close: tuple[str, ...]
    every_output: bool
    direct_layer: bool = False
    trace_phases: bool = False


class Trace:
    """Finds when each layer surface first shows content in a WAYLAND_DEBUG log.

    GTK can map a transparent parent first, and Flutter can first swap a buffer
    of the old size. A layer counts once its parent is mapped and its desynchronized
    Flutter subsurface has a buffer of the configured size, in either order.
    Direct renderers instead attach a full-size dmabuf to the layer itself.
    Their first such frame must contain the actual UI, not a placeholder.
    """

    def __init__(self, namespace, direct_layer=False):
        self.namespace = namespace
        self.direct_layer = direct_layer
        self.viewports, self.fractional_scales = {}, {}
        self.surfaces, self.buffers, self.configured = {}, {}, {}
        self.pending_buffers = {}
        self.layers = []

    def feed(self, line):
        match = LINE.match(line)
        if not match:
            return
        hours, minutes, seconds, interface, number, message, text = match.groups()
        args = text.split(", ")
        ids = [arg.rpartition("#")[2] for arg in args]
        if message == "create_surface":
            self.surfaces[ids[0]] = {"parent": None, "scale": 1, "buffer": None, "layer": None}
        elif interface == "zwp_linux_buffer_params_v1" and message == "create":
            # Asynchronous allocation reports the buffer ID in a later event.
            self.pending_buffers[number] = (int(args[0]), int(args[1]))
        elif interface == "zwp_linux_buffer_params_v1" and message == "created":
            self.buffers[ids[0]] = self.pending_buffers.pop(number, None)
        elif interface == "zwp_linux_buffer_params_v1" and message in ("failed", "destroy"):
            self.pending_buffers.pop(number, None)
        elif message == "create_immed":
            self.buffers[ids[0]] = (int(args[1]), int(args[2]))
        elif message == "create_buffer":
            # Shared-memory buffers hold GTK's layers and the frozen screenshot.
            self.buffers[ids[0]] = None
        elif self.direct_layer and message == "get_viewport":
            self.viewports[ids[0]] = self.surfaces[ids[1]]
        elif self.direct_layer and message == "get_fractional_scale":
            surface = self.surfaces[ids[1]]
            surface["fraction"] = None
            self.fractional_scales[ids[0]] = surface
        elif interface == "wp_viewport" and number in self.viewports:
            if message == "set_destination":
                self.viewports[number]["destination"] = (int(args[0]), int(args[1]))
            elif message == "destroy":
                del self.viewports[number]
        elif interface == "wp_fractional_scale_v1" and number in self.fractional_scales:
            if message == "preferred_scale":
                self.fractional_scales[number]["fraction"] = int(args[0])
            elif message == "destroy":
                del self.fractional_scales[number]
        elif message == "get_subsurface":
            self.surfaces[ids[1]]["parent"] = ids[2]
        elif message == "get_layer_surface" and args[4] == f'"{self.namespace}"':
            layer = {"size": None, "mapped": False, "painted": False, "shown": None}
            self.surfaces[ids[1]]["layer"] = self.configured[ids[0]] = layer
            self.layers.append(layer)
        elif interface == "zwlr_layer_surface_v1" and number in self.configured:
            if message == "configure":
                self.configured[number]["size"] = (int(args[1]), int(args[2]))
            elif message == "destroy":
                del self.configured[number]
        elif interface == "wl_surface" and number in self.surfaces:
            surface = self.surfaces[number]
            if message == "set_buffer_scale":
                surface["scale"] = int(args[0])
            elif message == "attach":
                surface["buffer"] = None if args[0] == "nil" else ids[0]
            elif message == "commit" and surface["buffer"]:
                parent = self.surfaces.get(surface["parent"])
                if self.direct_layer:
                    # Ignore state-only commits and buffers submitted before the final scale.
                    buffer = self.buffers.get(surface["buffer"])
                    surface["buffer"] = None
                    layer = surface["layer"]
                    if not layer or not layer["size"] or not buffer:
                        return
                    size = layer["size"]
                    scale = surface.get("fraction", 120 * surface["scale"])
                    if not scale or surface.get("destination", size) != size:
                        return
                    # Fractional scale uses units of 1/120. GPUI rounds to the nearest pixel.
                    layer["painted"] = buffer == tuple((side * scale + 60) // 120 for side in size)
                elif parent and parent["layer"] and parent["layer"]["size"]:
                    size = tuple(side * surface["scale"] for side in parent["layer"]["size"])
                    if self.buffers.get(surface["buffer"]) == size:
                        parent["layer"]["painted"] = True
                if surface["layer"]:
                    surface["layer"]["mapped"] = True
                layer = surface["layer"] or (parent and parent["layer"])
                if layer and layer["mapped"] and layer["painted"] and layer["shown"] is None:
                    layer["shown"] = int(hours) * 3600 + int(minutes) * 60 + float(seconds)


def output(*command):
    return subprocess.check_output(command, text=True, timeout=10)


def open_layers(namespace):
    return any(
        layer["namespace"] == namespace
        for monitor in json.loads(output("hyprctl", "-j", "layers")).values()
        for level in monitor["levels"].values()
        for layer in level
    )


def wait_for(check, message, timeout=15):
    deadline = time.monotonic() + timeout
    while not check():
        if time.monotonic() > deadline:
            raise RuntimeError(message)
        time.sleep(0.05)


@contextmanager
def traced(app, *arguments):
    """Runs the app with Wayland tracing and yields its process and a timer."""
    with tempfile.TemporaryFile("w+") as log:
        started = time.time()
        process = subprocess.Popen(
            [app.executable, *arguments], stdout=subprocess.DEVNULL, stderr=log,
            env={**os.environ, "WAYLAND_DEBUG": "client"},
        )
        trace = Trace(app.namespace, app.direct_layer)
        position, partial = 0, ""

        def shown_after(start, expected):
            """Milliseconds from start until every expected layer shows content."""
            first = len(trace.layers)
            offset = position

            def ready():
                nonlocal position, partial
                # The child shares this file offset, so read without moving it.
                data = os.pread(log.fileno(), os.fstat(log.fileno()).st_size - position, position)
                position += len(data)
                *lines, partial = (partial + data.decode(errors="replace")).split("\n")
                for line in lines:
                    trace.feed(line)
                layers = trace.layers[first:]
                return len(layers) >= expected and all(layer["shown"] is not None for layer in layers)

            wait_for(ready, f"{app.executable.name} did not show its window. Close other instances and retry.")
            ms = (max(layer["shown"] for layer in trace.layers[first:]) - start % DAY) % DAY * 1000
            if app.trace_phases:
                import sys
                print(f"REMYA_TRACE {round(start * 1e6)} launch", file=sys.stderr)
                for line in os.pread(log.fileno(), position - offset, offset).splitlines():
                    if line.startswith(b"REMYA_TRACE "):
                        print(line.decode(errors="replace"), file=sys.stderr)
                print(f"REMYA_TRACE {round(start * 1e6 + ms * 1000)} shown", file=sys.stderr)
            return ms

        try:
            yield process, started, shown_after
        finally:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


def wait_closed(app):
    wait_for(lambda: not open_layers(app.namespace), f"{app.executable.name} did not close its window.")
    time.sleep(1)


def on_demand(app, expected):
    with traced(app, *app.open) as (_, started, shown_after):
        elapsed = shown_after(started, expected)
    wait_closed(app)
    return elapsed


def resident(app, expected, count):
    with traced(app, "--background") as (process, _, shown_after):
        time.sleep(5)
        for _ in range(count):
            if process.poll() is not None:
                raise RuntimeError(f"The resident {app.executable.name} process exited.")
            started = time.time()
            subprocess.run([app.executable, *app.open], check=True, timeout=10)
            yield shown_after(started, expected)
            subprocess.run(app.close, check=True, timeout=10)
            wait_closed(app)


def resident_usage(app, seconds):
    """Idle cost of the real prewarm unit after its window has been used."""
    output("systemctl", "--user", "start", app.unit)
    time.sleep(5)
    for _ in range(3):
        subprocess.run([app.executable, *app.open], check=True, timeout=10)
        wait_for(lambda: open_layers(app.namespace), f"{app.executable.name} did not show its window.")
        time.sleep(1)
        subprocess.run(app.close, check=True, timeout=10)
        wait_closed(app)
    time.sleep(15)
    return residency(app.unit, seconds)


@contextmanager
def startup_preference(app):
    """Yields a setter for the startup mode, then restores it and the prewarm unit."""
    def set_mode(enabled):
        output("remya", "set", app.preference, json.dumps(enabled))

    original = json.loads(output("remya", "get", app.preference))["value"]
    active = subprocess.run(["systemctl", "--user", "is-active", "--quiet", app.unit]).returncode == 0
    try:
        output("systemctl", "--user", "stop", app.unit)
        yield set_mode
    finally:
        set_mode(original)
        output("systemctl", "--user", "start" if active else "stop", app.unit)


def measure(app, samples=10, idle_seconds=60):
    if open_layers(app.namespace):
        raise RuntimeError(f"Close {app.executable.name} before measuring.")
    displays = len(json.loads(output("hyprctl", "-j", "monitors")))
    expected = displays if app.every_output else 1
    # The first open of each mode warms the file cache and is not counted.
    with startup_preference(app) as set_mode:
        set_mode(False)
        cold = [on_demand(app, expected) for _ in range(samples + 1)][1:]
        set_mode(True)
        warm = list(resident(app, expected, samples + 1))[1:]
        usage = resident_usage(app, idle_seconds)

    return [
        {"name": name, "unit": "ms", "value": round(statistics.median(values)),
         "samples": [round(value) for value in values]}
        for name, values in (("on_demand", cold), ("resident", warm))
    ] + usage
