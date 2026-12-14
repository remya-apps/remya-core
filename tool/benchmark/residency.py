"""Sample the idle memory and CPU of a resident systemd user unit."""

from pathlib import Path
import re
import statistics
import subprocess
import time


def field(path, name):
    return int(re.search(rf"^{name}:?\s+(\d+)", path.read_text(), re.M)[1])


def process_tree(main, parents):
    """The main process and its descendants, given each process's parent."""
    tree = {main}
    while added := {pid for pid, parent in parents.items() if parent in tree} - tree:
        tree |= added
    return tree


def memory_mib(main, cgroup):
    parents = {}
    for pid in map(int, (cgroup / "cgroup.procs").read_text().split()):
        try:
            parents[pid] = field(Path(f"/proc/{pid}/status"), "PPid")
        except (OSError, TypeError):
            continue  # Exited after the listing.
    total = 0
    for pid in process_tree(main, parents):
        proc = Path(f"/proc/{pid}")
        try:
            total += field(proc / "smaps_rollup", "Pss")
        except PermissionError:
            total += field(proc / "status", "VmRSS")  # Helpers that disable dumping.
        except (OSError, TypeError):
            if pid == main:
                raise
    return total / 1024


def residency(unit, seconds):
    """Median PSS of the unit's process tree and mean CPU of its cgroup, as metrics."""
    def show():
        values = subprocess.check_output(
            ["systemctl", "--user", "show", unit, "-p", "MainPID", "-p", "ControlGroup"], text=True, timeout=10)
        return dict(line.split("=", 1) for line in values.splitlines())

    before = show()
    main = int(before["MainPID"])
    if not main:
        raise RuntimeError(f"{unit} is not running.")
    cgroup = Path("/sys/fs/cgroup") / before["ControlGroup"].lstrip("/")
    started, used = time.monotonic(), field(cgroup / "cpu.stat", "usage_usec")
    memory = [memory_mib(main, cgroup)]
    while (remaining := started + seconds - time.monotonic()) > 0:
        time.sleep(min(remaining, 10))
        memory.append(memory_mib(main, cgroup))
    elapsed, used = time.monotonic() - started, field(cgroup / "cpu.stat", "usage_usec") - used
    if show() != before:
        raise RuntimeError(f"{unit} restarted while it was measured.")
    return [
        {"name": "memory", "unit": "MiB", "value": round(statistics.median(memory))},
        {"name": "cpu", "unit": "% of one core", "value": round(used / elapsed / 1e4, 1)},
    ]
