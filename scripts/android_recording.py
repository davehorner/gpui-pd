"""Owned relay/USB bridge lifecycle for one Android recording; no saved tokens."""
import json
import importlib.util
import os
import re
from pathlib import Path
import secrets
import shutil
import subprocess
import time
import uuid

ROOT = Path(__file__).resolve().parent.parent
PACKAGE = 'org.davehorner.pd_chord_bank'


class AndroidRecording:
    def __init__(self, serial, package=PACKAGE, *, allow_model=True):
        if not re.fullmatch(r'[A-Za-z][A-Za-z0-9_]*(?:\.[A-Za-z][A-Za-z0-9_]*)+', package):
            raise RuntimeError('Invalid Android package ID')
        self.allow_model = allow_model
        self.serial, self.package = serial, package
        self.children, self.logs = [], []
        self.directory = ROOT / 'target/recording-services' / uuid.uuid4().hex
        self.directory.mkdir(parents=True)
        self.info = self.directory / 'endpoint.json'
        self.url = None
        self.bridge_state = self.directory / "bridge-state.json"

    def adb(self, *args):
        return subprocess.check_output([os.environ.get('ADB') or shutil.which('adb') or 'adb', '-s', self.serial, *args], text=True, timeout=25).strip()

    def start_child(self, args, env, name):
        log = (self.directory / (name + '.log')).open('w', encoding='utf-8')
        self.logs.append(log)
        child = subprocess.Popen([str(a) for a in args], cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT,
                                 creationflags=subprocess.CREATE_NO_WINDOW if os.name == 'nt' else 0)
        self.children.append(child)
        return child

    def __enter__(self):
        try:
            node = shutil.which('node')
            if not node:
                raise RuntimeError('Install Node for the USB assistant bridge (npm is not needed)')
            codex = (os.environ.get('GPUI_PD_CODEX') or shutil.which('codex')) if self.allow_model else None
            if self.allow_model and not codex:
                raise RuntimeError('Install Codex and sign in with codex login before recording an assist')
            print('Opening chord-bank on Android...', flush=True)
            activities = self.adb('shell', 'cmd', 'package', 'resolve-activity', '--brief', self.package).splitlines()
            activity = activities[-1] if activities else ''
            if not activity.startswith(self.package + '/'):
                raise RuntimeError('Install the assistant-enabled debug chord-bank APK first')
            self.adb('shell', 'input', 'keyevent', 'KEYCODE_WAKEUP')
            launched = self.adb('shell', 'am', 'start', '-W', '-n', activity)
            if 'Error:' in launched:
                raise RuntimeError('Could not open the Android app: ' + launched)
            binary = os.environ.get('GPUI_PD_MCP_RELAY')
            if not binary:
                output = ROOT / 'target/recording-relay'
                output.mkdir(parents=True, exist_ok=True)
                binary = output / ('gpui-pd-mcp.exe' if os.name == 'nt' else 'gpui-pd-mcp')
                print('Preparing the local assistant relay...', flush=True)
                subprocess.run(['cargo', 'rustc', '--locked', '--no-default-features', '--features', 'mcp',
                                '--bin', 'gpui-pd-mcp', '--', '-o', str(binary)], cwd=ROOT, check=True)
            env = dict(os.environ, GPUI_PD_MCP_PORT='0', GPUI_PD_MCP_INFO_FILE=str(self.info),
                       GPUI_PD_MCP_BRIDGE_TOKEN=secrets.token_urlsafe(40))
            if self.allow_model:
                env['GPUI_PD_CODEX']=codex
            else:
                env['GPUI_PD_DISABLE_MODEL']='1'
                env.pop('GPUI_PD_CODEX',None)
            relay = self.start_child([binary], env, 'relay')
            deadline = time.monotonic() + 30
            while not self.info.exists():
                if relay.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError(f'Relay failed to start; see {self.directory}')
                time.sleep(.1)
            self.url = json.loads(self.info.read_text(encoding='utf-8'))['url']
            bridge = self.start_child([node, ROOT / 'scripts/connect-android-assistant.mjs', '--serial', self.serial,
                                      '--package', self.package, '--info-file', self.info, '--state-file', self.bridge_state, '--watch'], env, 'bridge')
            deadline = time.monotonic() + 90
            while 'Phone assistant connected' not in (self.directory / 'bridge.log').read_text(encoding='utf-8', errors='replace'):
                if bridge.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError(f'Phone bridge failed to connect; see {self.directory}')
                time.sleep(.25)
            spec = importlib.util.spec_from_file_location('recording_service_mcp', ROOT / 'scripts/test-mcp.py')
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            client = module.Client(self.url)
            workspace = 'remote/android-' + re.sub(r'[^A-Za-z0-9_-]', '_', self.serial)
            while not any(w['id'] == workspace and w['ready'] for w in json.loads(client.tool('list_workspaces', {}))):
                if time.monotonic() > deadline:
                    raise RuntimeError(f'Phone workspace did not become ready; see {self.directory}')
                time.sleep(.25)
            print('Phone assistant bridge connected.', flush=True)
            return self
        except BaseException:
            self.__exit__(None, None, None)
            raise

    def __exit__(self, *unused):
        for child in reversed(self.children):
            if child.poll() is None:
                child.terminate()
                try:
                    child.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()
        if self.url:
            from urllib.parse import urlsplit
            try:
                self.adb('reverse', '--remove', 'tcp:' + str(urlsplit(self.url).port))
                if self.bridge_state.exists():
                    state = json.loads(self.bridge_state.read_text(encoding='utf-8'))
                    if state.get('serial') == self.serial and str(state.get('forward', '')).isdigit():
                        self.adb('forward', '--remove', 'tcp:' + str(state['forward']))
            except (OSError, subprocess.SubprocessError):
                pass
        for log in self.logs:
            log.close()
