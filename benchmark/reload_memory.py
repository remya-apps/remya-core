#!/usr/bin/env python3
"""Benchmark isolated Core `remyad` resident memory across repeated `remya reload` calls."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tests'))
import _smoke


def read_smaps_rollup(pid):
    fields = {}
    for line in Path(f'/proc/{pid}/smaps_rollup').read_text().splitlines():
        if ':' in line:
            key, val = line.split(':', 1)
            fields[key.strip()] = int(val.strip().split()[0])
    return fields


def run_session(binaries: Path, reloads: int, sleep_seconds: float, trend: bool):
    cli = binaries / 'remya'

    def call(*args):
        return _smoke.cli_call(cli, *args, timeout=35)

    with _smoke.managed_process([str(binaries / 'remyad')]) as service:
        _smoke.wait_service_ready(process=service)
        call('reload')
        assert call('get', 'date-time')['timezone']
        warmed = read_smaps_rollup(service.pid)
        steps = []
        for step in range(1, reloads + 1):
            call('reload')
            assert call('get', 'date-time')['timezone']
            if sleep_seconds > 0:
                time.sleep(sleep_seconds)
            sample = read_smaps_rollup(service.pid)
            steps.append(
                {
                    'step': step,
                    'pss_kib': sample['Pss'],
                    'pss_anon_kib': sample['Pss_Anon'],
                    'pss_file_kib': sample['Pss_File'],
                    'rss_kib': sample['Rss'],
                }
            )
            if trend:
                print(
                    f"{step:2d}  Pss={sample['Pss']} kB  "
                    f"Pss_Anon={sample['Pss_Anon']} kB  "
                    f"Pss_File={sample['Pss_File']} kB",
                    flush=True,
                )
        final = read_smaps_rollup(service.pid)
        call('quit')
        service.wait(timeout=10)
        return {
            'warmed_pss_kib': warmed['Pss'],
            'warmed_pss_anon_kib': warmed['Pss_Anon'],
            'reloaded_pss_kib': final['Pss'],
            'reloaded_pss_anon_kib': final['Pss_Anon'],
            'delta_kib': final['Pss'] - warmed['Pss'],
            'delta_anon_kib': final['Pss_Anon'] - warmed['Pss_Anon'],
            'steps': steps,
        }


def run_isolated(args):
    env_binaries = os.environ.get('REMYA_SMOKE_BINARIES')
    binaries = Path(args.binaries or env_binaries or (ROOT / 'target/release'))
    results = []
    for run_index in range(1, args.runs + 1):
        with tempfile.TemporaryDirectory(prefix='remya-core-bench-') as temporary:
            environment = _smoke.isolated_env(
                temporary,
                extra={
                    'NO_AT_BRIDGE': '1',
                    'GTK_USE_PORTAL': '0',
                    'REMYA_BENCH_BINARIES': str(binaries),
                    'REMYA_BENCH_RELOADS': str(args.reloads),
                    'REMYA_BENCH_SLEEP': str(args.sleep),
                    'REMYA_BENCH_TREND': '1' if args.trend else '0',
                },
            )
            proc = subprocess.run(
                ['dbus-run-session', '--', sys.executable, __file__, '--session'],
                env=environment,
                capture_output=True,
                text=True,
                check=True,
                timeout=120,
            )
            lines = [line for line in proc.stdout.splitlines() if line.strip()]
            payload = json.loads(lines[-1])
            payload['run'] = run_index
            results.append(payload)
            if args.trend and not args.json:
                for line in lines[:-1]:
                    print(line)
            if not args.json:
                print(
                    f"run={run_index} warmed={payload['warmed_pss_kib']} KiB "
                    f"reloaded={payload['reloaded_pss_kib']} KiB "
                    f"delta={payload['delta_kib']} KiB "
                    f"(anon_delta={payload['delta_anon_kib']} KiB)"
                )
    if args.json:
        print(json.dumps({'runs': results}, indent=2))
    if args.max_delta_kib is not None:
        worst = max(r['delta_kib'] for r in results)
        if worst >= args.max_delta_kib:
            raise SystemExit(
                f"FAIL: max PSS delta {worst} KiB >= threshold {args.max_delta_kib} KiB"
            )


def main():
    if '--session' in sys.argv:
        binaries = Path(os.environ['REMYA_BENCH_BINARIES'])
        reloads = int(os.environ['REMYA_BENCH_RELOADS'])
        sleep_seconds = float(os.environ['REMYA_BENCH_SLEEP'])
        trend = os.environ['REMYA_BENCH_TREND'] == '1'
        result = run_session(binaries, reloads, sleep_seconds, trend)
        print(json.dumps(result), flush=True)
        return

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binaries', help='Directory containing remyad and remya (default: target/release)')
    parser.add_argument('--reloads', type=int, help='Number of reloads after warmup (default: 3, or 16 with --trend)')
    parser.add_argument('--runs', type=int, default=1, help='Number of isolated session runs (default: 1)')
    parser.add_argument('--sleep', type=float, help='Seconds to sleep between reloads (default: 0.0, or 0.7 with --trend)')
    parser.add_argument('--trend', action='store_true', help='Print per-reload Pss/Pss_Anon/Pss_File trend (defaults to 16 reloads, 0.7s sleep)')
    parser.add_argument('--max-delta-kib', type=int, default=5120, help='Fail if PSS growth meets or exceeds this KiB threshold (default: 5120)')
    parser.add_argument('--json', action='store_true', help='Emit machine-readable JSON summary')
    args = parser.parse_args()
    if args.reloads is None:
        args.reloads = 16 if args.trend else 3
    if args.sleep is None:
        args.sleep = 0.7 if args.trend else 0.0
    run_isolated(args)


if __name__ == '__main__':
    main()
