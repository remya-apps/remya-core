"""CLI/D-Bus Sound parity on private buses/audio; never touches desktop audio.

Usage: python tests/sound_smoke.py [debug|release]
Requires a compiled Rust service and the standalone release CLI.
"""
import ast
from contextlib import ExitStack
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

import _smoke

ROOT = _smoke.ROOT
BUS = _smoke.BUS
API = _smoke.INTERFACE
TARGET = Path(os.environ.get('CARGO_TARGET_DIR', ROOT / 'target')).resolve()


def run(*args, ok=True):
    result = subprocess.run(args, capture_output=True, text=True, timeout=40)
    assert (result.returncode == 0) == ok, (args, result.stdout, result.stderr)
    return result.stdout if ok else result.stderr


def dbus(method, *args):
    return _smoke.gdbus_call(method, *args, timeout=40)


def check(profile, cli):
    runtime = Path(os.environ['XDG_RUNTIME_DIR'])
    with ExitStack() as processes:
        def start(*args, stdout=subprocess.DEVNULL):
            return processes.enter_context(
                _smoke.managed_process(args, timeout=5, stdout=stdout, stderr=subprocess.DEVNULL)
            )

        def wait(predicate):
            _smoke.wait_until(predicate, 'Private test service did not become ready', timeout=10.0, interval=0.05)

        start('pipewire')
        wait(lambda: (runtime / 'pipewire-0').exists())
        start('pipewire-pulse')
        wait(lambda: (runtime / 'pulse/native').exists())
        # Policy manages virtual nodes; no hardware monitor profile is started.
        start('wireplumber', '--profile', 'policy')
        time.sleep(0.2)
        for name in ('remya_api_a', 'remya_api_b'):
            run('pactl', 'load-module', 'module-null-sink', f'sink_name={name}')
        for name in ('remya_api_mic_a', 'remya_api_mic_b'):
            run('pw-cli', 'create-node', 'adapter', '{ factory.name=support.null-audio-sink '
                f'node.name={name} media.class=Audio/Source/Virtual '
                'object.linger=true audio.position=[ MONO ] }')
        wait(lambda: 'remya_api_mic_b' in run('pactl', 'list', 'short', 'sources'))
        service = start(str(TARGET / profile / 'remyad'))
        def ready():
            try:
                return dbus('Get', 'sound')['available']
            except AssertionError:
                return False
        wait(ready)
        def command(*args, ok=True):
            return _smoke.cli_call(cli, *args, ok=ok, timeout=40)
        initial = command('get', 'sound')
        assert initial == dbus('Get', 'sound')
        assert initial['available'], initial
        assert not {'saved', 'conflict', 'initialized'} & initial.keys(), initial
        assert all(d['name'].startswith('remya_api_') for d in initial['system']['devices'])
        assert command('get', 'sound.devices')['id'] == 'sound.devices'
        assert 'ReadOnly' in command('set', 'sound.devices', '{}', ok=False)
        assert 'InvalidArgument' in command('set', 'sound.output-volume', '{"percent":151}', ok=False)
        assert initial['system']['cards'] == []
        assert all(not d['ports'] and d['active_port'] is None for d in initial['system']['devices'])
        for setting, body in (
            ('sound.pipewire-profile', {'card': 'missing-card', 'profile': 'off'}),
            ('sound.pipewire-port', {'direction': 'output', 'name': 'remya_api_a', 'port': 'missing-port'}),
        ):
            assert command('get', setting) == dbus('Get', setting)
            request = json.dumps(body)
            assert 'InvalidArgument' in command('set', setting, request, ok=False)
            error = run('gdbus', 'call', '--session', '--dest', BUS, '--object-path', '/top/remya/Core1',
                        '--method', f'{API}.Set', setting, request, ok=False)
            assert 'InvalidArgument' in error
        signals = processes.enter_context(tempfile.TemporaryFile(mode='w+t'))
        start('gdbus', 'monitor', '--session', '--dest', BUS,
              '--object-path', '/top/remya/Core1', stdout=signals)
        time.sleep(0.1)
        for method, setting, body in (
            ('Set', 'sound.output-device', {'name': 'remya_api_b'}),
            ('Set', 'sound.output-volume', {'percent': 43}),
            ('Set', 'sound.output-muted', {'muted': True}),
            ('Set', 'sound.input-device', {'name': 'remya_api_mic_b'}),
            ('Set', 'sound.input-muted', {'muted': True}),
        ):
            expected = dbus(method, setting, json.dumps(body))
            assert command('get', 'sound') == expected
        run('pactl', 'set-sink-mute', 'remya_api_b', '0')
        run('pactl', 'set-sink-volume', 'remya_api_b', '27%')
        run('pactl', 'set-source-mute', 'remya_api_mic_b', '0')
        run('pactl', 'set-source-volume', 'remya_api_mic_b', '31%')
        run('pactl', 'set-default-sink', 'remya_api_a')
        run('pactl', 'set-default-source', 'remya_api_mic_a')

        def external_signal():
            # Read without moving the monitor process's shared file offset.
            log = os.pread(signals.fileno(), os.fstat(signals.fileno()).st_size, 0).decode()
            for line in log.splitlines():
                _, _, body = line.partition('Changed ')
                if not body.startswith("('sound',"):
                    continue
                try:
                    snapshot = json.loads(ast.literal_eval(body)[1])['system']
                except (ValueError, SyntaxError):
                    continue  # The monitor may still be writing the last line.
                if not snapshot or snapshot['default_output'] != 'remya_api_a':
                    continue
                device = next(d for d in snapshot['devices'] if d['name'] == 'remya_api_b')
                prefs = device['preferences']
                if not prefs['muted'] and abs(max(prefs['channels']) * 100 / 65536 - 27) < 0.01:
                    return True
            return False

        wait(external_signal)
        live = command('get', 'sound')
        assert live == dbus('Get', 'sound') and live['error'] is None, live
        assert live['system']['default_output'] == 'remya_api_a'
        assert live['system']['default_input'] == 'remya_api_mic_a'
        for name, expected in [('remya_api_b', 27), ('remya_api_mic_b', 31)]:
            device = next(d for d in live['system']['devices'] if d['name'] == name)
            assert not device['preferences']['muted'], device
            assert abs(max(device['preferences']['channels']) * 100 / 65536 - expected) < 0.01
        assert 'Unknown feature' in command('resolve', 'sound', 'settings', ok=False)
        assert 'Unknown feature' in command('resolve', 'sound', 'system', ok=False)
        error = run('gdbus', 'call', '--session', '--dest', BUS,
                    '--object-path', '/top/remya/Core1', '--method', f'{API}.Resolve',
                    'sound', 'settings', ok=False)
        assert 'Unknown feature' in error, error
        config = Path(os.environ['XDG_CONFIG_HOME']) / 'remya/system/sound.toml'
        assert not config.exists(), config
        # Restart only the private Settings service, retaining the live audio server.
        service.terminate()
        service.wait(timeout=5)
        start(str(TARGET / profile / 'remyad'))
        wait(ready)
        assert command('get', 'sound')['system'] == live['system']
        assert not config.exists(), config
        signals.seek(0)
        assert 'Changed (\'sound\'' in signals.read(), 'Missing Sound change notification'
        command('quit')
        print('Sound CLI/D-Bus parity, live state, removed resolutions, restart and signals passed')


def main():
    if len(sys.argv) > 1 and sys.argv[1] == '--inside':
        check(sys.argv[2], sys.argv[3])
        return
    profile = sys.argv[1] if len(sys.argv) > 1 else 'debug'
    assert profile in ('debug', 'release')
    cli = TARGET / 'release/remya'
    assert cli.exists(), 'Compile target/release/remya first'
    with tempfile.TemporaryDirectory(prefix='remya-sound-api-') as tmp:
        env = _smoke.isolated_env(
            tmp, extra={'XDG_RUNTIME_DIR': tmp, 'PIPEWIRE_RUNTIME_DIR': tmp, 'PIPEWIRE_REMOTE': 'pipewire-0',
                        'PULSE_RUNTIME_PATH': f'{tmp}/pulse', 'PULSE_SERVER': f'unix:{tmp}/pulse/native',
                        'HYPRLAND_INSTANCE_SIGNATURE': '', 'DBUS_SYSTEM_BUS_ADDRESS': f'unix:path={tmp}/no-system-bus'})
        subprocess.run(['dbus-run-session', '--', sys.executable, __file__, '--inside', profile,
                        str(cli)], env=env, cwd=ROOT, check=True, timeout=90)


if __name__ == '__main__':
    main()
