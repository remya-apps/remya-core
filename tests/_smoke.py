"""Shared helpers for isolated Core CLI/D-Bus and nested-Hyprland smoke scripts."""
import ast
from contextlib import contextmanager
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
BUS = 'top.remya.Core1'
INTERFACE = 'top.remya.Core1'
OBJECT = '/top/remya/Core1'
DEST = ('--session', '--dest', BUS, '--object-path', OBJECT)


def run(*args, env=None, check=True, timeout=30):
    return subprocess.run(
        args, env=env, check=check, capture_output=True, text=True, timeout=timeout,
    )


def gdbus_call(method, *args, ok=True, env=None, timeout=30):
    command = ['gdbus', 'call', *DEST, '--method', f'{INTERFACE}.{method}', *args]
    result = subprocess.run(
        command, env=env, capture_output=True, text=True, timeout=timeout,
    )
    if not ok:
        assert result.returncode != 0, (method, args, result.stdout, result.stderr)
        return result.stderr
    assert result.returncode == 0, (method, args, result.stdout, result.stderr)
    return json.loads(ast.literal_eval(result.stdout)[0])


def cli_call(executable, *args, ok=True, env=None, timeout=30):
    result = subprocess.run(
        [str(executable), *args], env=env, capture_output=True, text=True, timeout=timeout,
    )
    if not ok:
        assert result.returncode != 0, (args, result.stdout, result.stderr)
        return result.stderr
    assert result.returncode == 0, (args, result.stdout, result.stderr)
    return json.loads(result.stdout)


def wait_until(predicate, what='condition', timeout=10.0, interval=0.1):
    deadline = time.monotonic() + timeout
    while True:
        value = predicate()
        if value:
            return value
        assert time.monotonic() < deadline, f'Timed out waiting for {what}'
        time.sleep(interval)


def wait_service_ready(method='Get', arg='about', env=None, timeout=10.0, process=None):
    deadline = time.monotonic() + timeout
    while True:
        if process is not None:
            assert process.poll() is None, f'remyad exited early with code {process.returncode}'
        probe = subprocess.run(
            ['gdbus', 'call', *DEST, '--method', f'{INTERFACE}.{method}', arg],
            env=env, capture_output=True, text=True,
        )
        if probe.returncode == 0:
            return
        assert time.monotonic() < deadline, 'Timed out waiting for remyad on D-Bus'
        time.sleep(0.1)


@contextmanager
def managed_process(args, *, timeout=10, **kwargs):
    process = subprocess.Popen(args, **kwargs)
    try:
        yield process
    finally:
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=timeout)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=timeout)


def isolated_env(root, *, extra=None, drop=()):
    root_path = Path(root)
    env = {k: v for k, v in os.environ.items() if k not in drop}
    env.update(
        HOME=str(root_path),
        XDG_CONFIG_HOME=str(root_path / 'config'),
        XDG_DATA_HOME=str(root_path / 'data'),
        XDG_CACHE_HOME=str(root_path / 'cache'),
        XDG_STATE_HOME=str(root_path / 'state'),
        GSETTINGS_BACKEND='keyfile',
        GIO_USE_VFS='local',
    )
    if extra:
        env.update(extra)
    return env


@contextmanager
def nested_hyprland(prefix, hyprland_lua, *, extra_files=None, env_overrides=None):
    home = Path(tempfile.mkdtemp(prefix=prefix))
    config = home / 'config'
    hypr = config / 'hypr'
    hypr.mkdir(parents=True)
    (hypr / 'hyprland.lua').write_text(hyprland_lua)
    if extra_files:
        for rel_path, content in extra_files.items():
            target = hypr / rel_path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(content)
    before = {i['instance'] for i in json.loads(run('hyprctl', '-j', 'instances').stdout)}
    isolated = isolated_env(home, extra=env_overrides, drop=('HYPRLAND_CONFIG',))
    compositor = subprocess.Popen(
        ['Hyprland', '--config', str(hypr / 'hyprland.lua')],
        cwd=hypr, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=isolated,
    )
    bus = None
    try:
        def find_instance():
            live = {i['instance'] for i in json.loads(run('hyprctl', '-j', 'instances').stdout)}
            new = live - before
            return new.pop() if new else None

        instance = wait_until(find_instance, 'nested Hyprland instance')
        # Wait until the nested instance responds to hyprctl.
        wait_until(
            lambda: run('hyprctl', '-i', instance, '-j', 'monitors', check=False).returncode == 0,
            'nested Hyprland IPC readiness',
        )

        def hyprctl(*args):
            return run('hyprctl', '-i', instance, *args).stdout

        bus = subprocess.Popen(
            ['dbus-daemon', '--session', '--print-address', '--nofork'],
            stdout=subprocess.PIPE, text=True, env=isolated,
        )
        env = {
            **isolated,
            'DBUS_SESSION_BUS_ADDRESS': bus.stdout.readline().strip(),
            'HYPRLAND_INSTANCE_SIGNATURE': instance,
        }
        yield home, config, hypr, instance, env, hyprctl
    finally:
        if bus is not None:
            bus.terminate()
            bus.wait(timeout=10)
        compositor.terminate()
        compositor.wait(timeout=10)
        shutil.rmtree(home, ignore_errors=True)
