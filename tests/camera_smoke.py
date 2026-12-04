"""Camera CLI/D-Bus parity on a private bus/PipeWire, without hardware monitors."""
from contextlib import ExitStack
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

import _smoke

ROOT = _smoke.ROOT
BUS = _smoke.BUS


def run(*args, ok=True):
    p = subprocess.run(args, capture_output=True, text=True, timeout=30)
    assert (p.returncode == 0) == ok, (args, p.stdout, p.stderr)
    return p.stdout if ok else p.stderr


def check(profile, cli):
    with ExitStack() as processes:
        def start(*args):
            return processes.enter_context(
                _smoke.managed_process(args, timeout=5, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            )
        def dbus(method, *args, ok=True):
            return _smoke.gdbus_call(method, *args, ok=ok)
        def command(*args, ok=True):
            return _smoke.cli_call(cli, *args, ok=ok)
        start('pipewire')
        _smoke.wait_until(
            lambda: (Path(os.environ['XDG_RUNTIME_DIR']) / 'pipewire-0').exists(),
            'pipewire socket',
        )
        service = start(str(ROOT / f'target/{profile}/remyad'))
        _smoke.wait_service_ready(process=service)
        state = dbus('Get', 'cameras')
        signals = processes.enter_context(tempfile.TemporaryFile(mode='w+t'))
        processes.enter_context(
            _smoke.managed_process(['gdbus', 'monitor', '--session', '--dest', BUS, '--object-path', _smoke.OBJECT],
                                   timeout=5, stdout=signals, stderr=subprocess.DEVNULL)
        )
        time.sleep(.15)
        assert state == command('get', 'cameras')
        assert state['available'] and state['initialized'] and state['devices'] == []
        assert command('get', 'cameras.devices')['id'] == 'cameras.devices'
        assert 'ReadOnly' in command('set', 'cameras.devices', '{}', ok=False)
        for setting, body in [('cameras.brightness', '{"camera":"missing","serial":1,"value":2}'), ('cameras.reset', '{}')]:
            a = command('set', setting, body, ok=False)
            b = dbus('Set', setting, body, ok=False)
            assert ('identity' in a and 'identity' in b) or ('InvalidArgument' in a and 'InvalidArgument' in b), (a,b)
        for source in ['system', 'settings']:
            assert 'no longer available' in command('resolve', 'cameras:missing', source, ok=False)
        for page in ['pen', 'pen-shortcuts', 'recovery']:
            assert 'Unknown page' in command('get', f'page:{page}', ok=False)
        assert command('get', 'configuration')['cameras']['devices'] == []
        config = Path(os.environ['XDG_CONFIG_HOME']) / 'remya/system/cameras.toml'
        assert not config.exists()
        assert command('manage', 'cameras') == dbus('Get', 'cameras')
        assert config.exists()
        signals.seek(0)
        assert "Changed ('cameras'" in signals.read(), 'Missing camera change notification'
        signals.close()
        command('quit')
        print('PASS Camera CLI/D-Bus parity, initialization, validation and removed pages')


def main():
    if len(sys.argv) > 1 and sys.argv[1] == '--inside':
        check(sys.argv[2], sys.argv[3]); return
    profile = sys.argv[1] if len(sys.argv)>1 else 'debug'
    assert profile in ('debug', 'release')
    cli = ROOT / 'target/release/remya'
    with tempfile.TemporaryDirectory(prefix='remya-camera-api-') as tmp:
        env = _smoke.isolated_env(
            tmp, extra={'XDG_RUNTIME_DIR': tmp, 'PIPEWIRE_RUNTIME_DIR': tmp, 'PIPEWIRE_REMOTE': 'pipewire-0',
                        'HYPRLAND_INSTANCE_SIGNATURE': '', 'DBUS_SYSTEM_BUS_ADDRESS': f'unix:path={tmp}/no-system-bus'})
        subprocess.run(['dbus-run-session', '--', sys.executable, __file__, '--inside', profile, str(cli)], env=env, cwd=ROOT, check=True, timeout=60)
if __name__ == '__main__': main()
