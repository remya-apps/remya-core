"""Run on a private session bus with isolated XDG roots and synthetic hypridle.conf.

Usage: dbus-run-session -- python tests/power_interface_smoke.py
Uses the Core release binaries; reads real hardware but never writes host settings.
"""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

import _smoke

ROOT = _smoke.ROOT
BINARIES = ROOT / 'target/release'
BUS = _smoke.BUS


def call(method, *args):
    return _smoke.gdbus_call(method, *args)


def wait_for(predicate):
    _smoke.wait_until(predicate, 'hypridle', timeout=5.0, interval=0.05)


@contextmanager
def idle_daemon(root, env):
    config = root / 'idle-test.conf'
    config.write_text(
        'general {\n    inhibit_sleep = 0\n    ignore_systemd_inhibit = true\n}\n'
        'listener {\n    timeout = 60\n    on-timeout = true\n}\n'
    )
    path = root / 'idle-test.log'
    with path.open('w') as log:
        daemon = subprocess.Popen(
            ['hypridle', '-c', str(config)], env=env, stdout=log, stderr=log,
        )
        try:
            wait_for(lambda: call('Get', 'power.keep-awake')['availability'] == 'available')
            yield path
        finally:
            daemon.terminate()
            daemon.wait(timeout=5)


def keep_awake_checks(root, env, cli):
    setting = 'power.keep-awake'

    def cli_json(*args):
        return json.loads(subprocess.check_output([*cli, *args], env=env))

    initial = cli_json('get', setting)
    assert initial == call('Get', setting)
    assert initial['availability'] == 'unavailable' and initial['value'] is None
    for argument, error in [('true', 'Unavailable'), ('1', 'InvalidArgument')]:
        result = subprocess.run([*cli, 'set', setting, argument], env=env,
                                capture_output=True, text=True)
        assert result.returncode and error in result.stderr, result
    result = subprocess.run([*cli, 'set', 'power.idle-daemon', 'stop'], env=env,
                            capture_output=True, text=True)
    assert result.returncode and 'InvalidArgument' in result.stderr, result
    if '--with-hypridle' not in sys.argv:
        return
    with idle_daemon(root, env) as log:
        assert cli_json('set', 'power.idle-daemon', 'start') == {'running': True}
        assert call('Set', 'power.idle-daemon', 'start') == {'running': True}
        assert call('Get', setting)['value'] is False
        assert cli_json('set', setting, 'true') == call('Get', setting)
        assert call('Set', setting, 'true')['value'] is True
        wait_for(lambda: 'Inhibit locks: 1' in log.read_text())
        assert 'Inhibit locks: 2' not in log.read_text()
        assert call('Set', setting, 'false') == cli_json('get', setting)
        assert cli_json('get', setting)['value'] is False
        wait_for(lambda: 'Inhibit locks: 0' in log.read_text())
        assert call('Set', setting, 'true')['value'] is True
    assert call('Get', setting)['value'] is None
    with idle_daemon(root, env) as log:
        assert cli_json('get', setting)['value'] is False
        assert call('Set', setting, 'true')['value'] is True
        call('Quit')
        wait_for(lambda: 'Inhibit locks: 0' in log.read_text())
    print('Keep awake CLI/D-Bus parity, hypridle restart and service cleanup passed')


with tempfile.TemporaryDirectory(prefix='remya-power-api-') as directory:
    root = Path(directory)
    config = root / 'config'
    (config / 'hypr').mkdir(parents=True)
    (config / 'hypr/hypridle.conf').write_text(
        'general {\n    inhibit_sleep = 0\n    ignore_systemd_inhibit = true\n}\n'
        'listener {\n    timeout = 300\n    on-timeout = true\n}\n'
    )
    env = os.environ | {'XDG_CONFIG_HOME': str(config), 'XDG_STATE_HOME': str(root / 'state'),
        'XDG_DATA_HOME': str(root / 'data'), 'XDG_CACHE_HOME': str(root / 'cache')}
    with open(root / 'service.log', 'w+') as log, \
         _smoke.managed_process([str(BINARIES / 'remyad')], env=env, stdout=log, stderr=log, timeout=15) as service:
        _smoke.wait_service_ready(method='Get', arg='power', env=env, process=service)
        state = call('Get', 'power')
        assert state['available'] and state['error'] is None, state
        cli = subprocess.check_output([str(BINARIES / 'remya'), 'get', 'power'], env=env, text=True)
        assert json.loads(cli)['system']['profile'] == state['system']['profile']
        assert call('Resolve', 'power', 'system')['conflict'] is False
        assert call('Set', 'battery-saver.power-source', 'false')['saved']['include_ac'] is False
        auto_on = 'battery-saver.9b0caf70'
        auto_off = 'battery-saver.off-threshold'
        cli = [str(BINARIES / 'remya')]
        assert call('Get', auto_off)['value'] == -1
        assert call('Set', auto_off, '80')['saved']['off_threshold'] == 80
        assert json.loads(subprocess.check_output([*cli, 'get', auto_off], env=env))['value'] == 80
        subprocess.run([*cli, 'set', auto_off, '0'], env=env, check=True, stdout=subprocess.DEVNULL)
        assert call('Get', auto_off)['value'] == 0
        assert call('Set', auto_on, 'false')['saved']['threshold'] == 0
        saved = json.loads((config / 'remya/system/power.json').read_text())
        assert saved['threshold'] == 0 and saved['off_threshold'] == 0
        try:
            call('Set', auto_on, '101')
            raise AssertionError('invalid threshold accepted')
        except subprocess.CalledProcessError:
            pass
        result = call('Get', 'battery-history:' + json.dumps({'from': 0, 'to': int(time.time()) + 1}))
        assert result['observations'], result
        assert list((root / 'state/remya/core').glob('power.sqlite3'))
        keep_awake_checks(root, env, cli)
        if '--with-hypridle' not in sys.argv:
            call('Quit')
        service.wait(timeout=15)
        import sqlite3
        with sqlite3.connect(root / 'state/remya/core/power.sqlite3') as db:
            assert db.execute("SELECT value FROM observations WHERE kind='session' ORDER BY id DESC LIMIT 1").fetchone()[0] == '"stop"'
        print('Power CLI/D-Bus readback, validation, persistence, SQLite query and clean stop passed')
