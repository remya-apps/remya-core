"""Automatic brightness CLI and D-Bus integration with a fake SensorProxy.

Usage: python tests/auto_brightness_smoke.py [debug|release]
Availability probes may open a camera, but no measurement is started.
"""
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

import gi

gi.require_version('Gio', '2.0')
from gi.repository import Gio, GLib

import _smoke

NAME = 'net.hadess.SensorProxy'
OBJECT = '/net/hadess/SensorProxy'
CONTROL = 'top.remya.smoke.Sensor'
KEY = 'auto-brightness'
XML = f'''<node>
<interface name="{NAME}">
  <method name="ClaimLight"/><method name="ReleaseLight"/>
  <property name="HasAmbientLight" type="b" access="read"/>
  <property name="LightLevelUnit" type="s" access="read"/>
  <property name="LightLevel" type="d" access="read"/>
</interface>
<interface name="{CONTROL}">
  <method name="Reading"><arg type="s"/><arg type="d"/></method>
  <method name="Vanish"/>
  <method name="Claims"><arg type="u" direction="out"/></method>
</interface>
</node>'''


class Stub:
    def __init__(self):
        self.bus = Gio.bus_get_sync(Gio.BusType.SYSTEM)
        self.loop = GLib.MainLoop()
        self.info = Gio.DBusNodeInfo.new_for_xml(XML)
        self.props = {
            'HasAmbientLight': GLib.Variant('b', True),
            'LightLevelUnit': GLib.Variant('s', 'lux'),
            'LightLevel': GLib.Variant('d', 42.0),
        }
        self.claims = 0
        for interface in (NAME, CONTROL):
            self.bus.register_object(
                OBJECT, self.info.lookup_interface(interface), self.method, self.get)
        self.control_owner = Gio.bus_own_name_on_connection(
            self.bus, CONTROL, Gio.BusNameOwnerFlags.NONE, None, None)
        self.owner = Gio.bus_own_name_on_connection(
            self.bus, NAME, Gio.BusNameOwnerFlags.NONE, None, None)

    def get(self, _bus, _sender, _path, _interface, name):
        return self.props[name]

    def method(self, _bus, _sender, _path, _interface, method, args, invocation):
        if method == 'ClaimLight':
            self.claims += 1
        elif method == 'ReleaseLight':
            self.claims = max(0, self.claims - 1)
        elif method == 'Reading':
            unit, level = args.unpack()
            changed = {'LightLevelUnit': GLib.Variant('s', unit),
                       'LightLevel': GLib.Variant('d', level)}
            self.props.update(changed)
            self.bus.emit_signal(None, OBJECT, 'org.freedesktop.DBus.Properties',
                                 'PropertiesChanged',
                                 GLib.Variant('(sa{sv}as)', (NAME, changed, [])))
        elif method == 'Vanish':
            Gio.bus_unown_name(self.owner)
            self.owner = None
            self.claims = 0
        elif method == 'Claims':
            invocation.return_value(GLib.Variant('(u)', (self.claims,)))
            return
        invocation.return_value(GLib.Variant('()', ()))


def control(method, *args):
    return _smoke.run('gdbus', 'call', '--system', '--dest', CONTROL,
                      '--object-path', OBJECT, '--method', f'{CONTROL}.{method}',
                      *args, timeout=10).stdout


def get(setting=KEY):
    return _smoke.gdbus_call('Get', setting)


def set_value(setting, value, *, ok=True):
    return _smoke.gdbus_call('Set', f'{KEY}.{setting}', value, ok=ok)


def wait(predicate, what, timeout=15):
    def check():
        state = get()
        return state if predicate(state) else None
    return _smoke.wait_until(check, what, timeout=timeout)


def available(state, source):
    return next((row['available'] for row in state['sources'] if row['id'] == source), False)


def invalid_values():
    for setting, value in [('enabled', 'yes'), ('source', 'invalid'), ('interval', '2'),
                           ('interval', '05'),
                           ('output:nonexistent', 'true'), ('reset', 'false')]:
        assert 'InvalidArgument' in set_value(setting, value, ok=False)


def session(binary, root):
    root = Path(root)
    assert os.environ['DBUS_SYSTEM_BUS_ADDRESS'] == f'unix:path={root}/system-bus'
    assert os.environ['DBUS_SESSION_BUS_ADDRESS'] != os.environ['DBUS_SYSTEM_BUS_ADDRESS']
    cli = _smoke.ROOT / 'target/release/remya'
    assert cli.is_file(), 'Build the remya CLI binary before testing CLI parity'
    config = root / 'config/system/auto-brightness.toml'
    config.parent.mkdir(parents=True)
    empty_path = root / 'bin'
    empty_path.mkdir()
    env = {**os.environ, 'PATH': str(empty_path)}

    with _smoke.managed_process([binary, '--debug-root', str(root)], env=env,
                                stdout=subprocess.DEVNULL) as service:
        _smoke.wait_service_ready(process=service, timeout=30)
        state = wait(lambda s: available(s, 'sensor'), 'sensor availability')
        assert [row['id'] for row in state['sources']] == ['sensor', 'daylight', 'camera']
        assert not state['enabled'] and state['source'] == 'sensor'
        assert state['interval'] == 5 and state['level'] is None
        assert not state['outputs'], state
        assert '(uint32 0,)' in control('Claims')
        assert not config.exists()
        for suffix, value in [('enabled', False), ('source', 'sensor'), ('interval', '5'),
                              ('output', {}), ('reset', None)]:
            setting = f'{KEY}.{suffix}'
            metadata = get(setting)
            assert metadata['id'] == setting and metadata['availability'] == 'available'
            assert metadata['value'] == value and metadata['reason']
            assert metadata == _smoke.cli_call(cli, 'get', setting)
        invalid_values()
        assert not config.exists()

        state = _smoke.cli_call(cli, 'set', f'{KEY}.enabled', 'true')
        assert state['enabled'], state
        state = wait(lambda s: s['level'] == 42, 'initial lux reading')
        assert state['read_at'] > 0 and state['error'] is None, state
        assert tomllib.loads(config.read_text())['enabled']
        assert '(uint32 1,)' in control('Claims')
        assert state == _smoke.cli_call(cli, 'get', KEY)
        assert set_value('interval', '15')['interval'] == 15
        assert _smoke.cli_call(cli, 'get', f'{KEY}.interval')['value'] == '15'
        assert set_value('source', 'sensor')['source'] == 'sensor'

        control('Reading', 'vendor', '80')
        lux = round(math.expm1(0.8 * math.log(838)))
        wait(lambda s: s['level'] == lux, 'vendor-unit reading')
        assert set_value('reset', 'reset')['enabled']
        assert not set_value('enabled', 'false')['enabled']
        _smoke.wait_until(lambda: '(uint32 0,)' in control('Claims'), 'sensor release')
        assert set_value('enabled', 'true')['enabled']
        wait(lambda s: s['level'] == lux, 'sensor re-claim')
        control('Vanish')
        state = wait(lambda s: not available(s, 'sensor') and s['error'], 'sensor loss')
        assert state['enabled'] and state['source'] == 'sensor'
        assert 'Unavailable' in set_value('source', 'sensor', ok=False)
        _smoke.gdbus_call('Quit')

    config.unlink()
    with _smoke.managed_process([binary, '--debug-root', str(root)], env=env,
                                stdout=subprocess.DEVNULL) as service:
        _smoke.wait_service_ready(process=service, timeout=30)
        state = wait(lambda s: len(s['sources']) == 3, 'source discovery without sensor')
        assert not state['enabled'] and not available(state, 'sensor')
        assert state['source'] == ('daylight' if available(state, 'daylight') else None), state
        assert 'Unavailable' in set_value('source', 'sensor', ok=False)
        assert not config.exists()
        _smoke.gdbus_call('Quit')

    invalid = 'interval = 2\n'
    config.write_text(invalid)
    with _smoke.managed_process([binary, '--debug-root', str(root)], env=env,
                                stdout=subprocess.DEVNULL) as service:
        _smoke.wait_service_ready(process=service, timeout=30)
        state = wait(lambda s: s['error'], 'invalid-file error')
        assert not state['enabled']
        invalid_values()
        assert config.read_text() == invalid
        assert set_value('interval', '5')['interval'] == 5
        assert tomllib.loads(config.read_text())['interval'] == 5
        _smoke.gdbus_call('Quit')


def main():
    if sys.argv[1:2] == ['--stub']:
        assert os.environ['DBUS_SYSTEM_BUS_ADDRESS'] == f'unix:path={sys.argv[2]}/system-bus'
        Stub().loop.run()
        return
    if sys.argv[1:2] == ['--session']:
        session(sys.argv[2], sys.argv[3])
        return
    profile = sys.argv[1] if len(sys.argv) > 1 else 'debug'
    assert profile in ('debug', 'release')
    with tempfile.TemporaryDirectory(prefix='remya-auto-brightness-') as root:
        root = Path(root)
        runtime = root / 'runtime'
        runtime.mkdir(mode=0o700)
        address = f'unix:path={root}/system-bus'
        env = _smoke.isolated_env(root, extra={
            'DBUS_SYSTEM_BUS_ADDRESS': address, 'XDG_RUNTIME_DIR': str(runtime),
        }, drop=('DBUS_SESSION_BUS_ADDRESS', 'HYPRLAND_INSTANCE_SIGNATURE',
                 'HYPRLAND_CONFIG', 'WAYLAND_DISPLAY', 'DISPLAY', 'PULSE_SERVER',
                 'PIPEWIRE_REMOTE'))
        with _smoke.managed_process(['dbus-daemon', '--session', '--nofork',
                                     f'--address={address}'], env=env):
            _smoke.wait_until((root / 'system-bus').exists, 'private system bus')
            with _smoke.managed_process([sys.executable, __file__, '--stub', str(root)], env=env):
                _smoke.wait_until(lambda: _smoke.run(
                    'gdbus', 'call', '--system', '--dest', NAME, '--object-path', OBJECT,
                    '--method', 'org.freedesktop.DBus.Properties.Get', NAME,
                    'HasAmbientLight', env=env, check=False).returncode == 0, 'SensorProxy')
                subprocess.run(['dbus-run-session', '--', sys.executable, __file__,
                                '--session', str(_smoke.ROOT / 'target' / profile / 'remyad'),
                                str(root)], env=env, check=True, timeout=180)
    print('Automatic brightness smoke passed')


if __name__ == '__main__':
    main()
