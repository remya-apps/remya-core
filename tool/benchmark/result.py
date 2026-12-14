"""Command line, limits and result format shared by every app's benchmark/run.py."""

import argparse
from datetime import datetime
import json
from pathlib import Path
import re
import signal
import subprocess


def environment():
    model = re.search(r"^model name\s*:\s*(.+)$", Path("/proc/cpuinfo").read_text(), re.M)[1]
    monitors = json.loads(subprocess.check_output(["hyprctl", "-j", "monitors"], text=True, timeout=10))
    return {
        "machine": re.sub(r"\((?:R|TM)\)", "", model),
        "displays": len(monitors),
    }


def build_result(version, environment, metrics, limits, summary):
    """Attaches limits and renders the README sentence from the metric values."""
    metrics = [{**metric, "limit": limits[metric["name"]]} for metric in metrics]
    return {
        "version": version,
        "measured_at": datetime.now().astimezone().isoformat(timespec="seconds"),
        "environment": environment,
        "passed": all(metric["value"] <= metric["limit"] for metric in metrics),
        "summary": summary.format(**environment, **{metric["name"]: metric["value"] for metric in metrics}),
        "metrics": metrics,
    }


def main(executable, measure, limits, summary):
    """Measures the installed app and returns 1 when a metric exceeds its limit."""
    parser = argparse.ArgumentParser(description=f"Run the {executable.name} release benchmark.")
    parser.add_argument("--output", type=Path, help="Write the result as JSON")
    options = parser.parse_args()
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    version = json.loads((executable.resolve().parent / "data/flutter_assets/version.json").read_text())["version"]
    result = build_result(version, environment(), measure(), limits, summary)
    if options.output:
        options.output.parent.mkdir(parents=True, exist_ok=True)
        options.output.write_text(json.dumps(result, indent=2) + "\n")
    for metric in result["metrics"]:
        status = "ok" if metric["value"] <= metric["limit"] else "FAIL"
        print(f"{status} {metric['name']}: {metric['value']} {metric['unit']} (limit {metric['limit']})")
    print(result["summary"])
    return int(not result["passed"])
