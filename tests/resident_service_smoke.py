"""Verify standalone Core residency and reload PSS on an isolated bus."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import _smoke

ROOT = _smoke.ROOT
BINARIES = ROOT / 'target/release'


def pss(pid):
    fields = dict(line.split(':', 1) for line in Path(f'/proc/{pid}/smaps_rollup').read_text().splitlines() if ':' in line)
    return int(fields['Pss'].split()[0])


def checks():
    cli = BINARIES / 'remya'
    def call(*args):
        return _smoke.cli_call(cli, *args, timeout=35)
    with _smoke.managed_process([str(BINARIES / 'remyad')]) as service:
        _smoke.wait_service_ready(process=service)
        # The standalone theme read can finish before other subsystems warm up.
        # Measure repeated reloads after the first full read.
        call('reload')
        assert call('get', 'date-time')['timezone']
        warmed = pss(service.pid)
        for _ in range(3):
            call('reload')
            assert call('get', 'date-time')['timezone']
        closed = pss(service.pid)
        assert closed - warmed < 5 * 1024, 'Resident memory grew unexpectedly'
        output = {'warmed_pss_kib': warmed, 'after_reload_pss_kib': closed}
        print('PASS: standalone Core residency and reload:', output)
        call('quit')
        service.wait(timeout=10)


if __name__ == '__main__':
    if '--session' in sys.argv:
        checks()
    else:
        with tempfile.TemporaryDirectory(prefix='remya-resident-') as temporary:
            environment = _smoke.isolated_env(
                temporary, extra={'NO_AT_BRIDGE': '1', 'GTK_USE_PORTAL': '0'}
            )
            subprocess.run(['dbus-run-session', '--', sys.executable, __file__, '--session'], env=environment, check=True, timeout=90)
