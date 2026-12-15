"""Record Android MP4s with scrcpy, optionally performing a phone Assistant turn."""
from contextlib import ExitStack, contextmanager
import argparse
import datetime
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import time
import urllib.error

ROOT = Path(__file__).resolve().parent.parent


def executable(name):
    value = os.environ.get(name.upper()) or shutil.which(name)
    if not value:
        raise RuntimeError(f"Install {name} and put it on PATH, or set {name.upper()}")
    return value


def device(serial):
    result = subprocess.run([executable('adb'), 'devices'], capture_output=True, text=True, check=True, timeout=20)
    devices = [line.split()[0] for line in result.stdout.splitlines()[1:] if len(line.split()) >= 2 and line.split()[1] == 'device']
    serial = serial or os.environ.get('ANDROID_SERIAL', '')
    if serial:
        if serial not in devices:
            raise RuntimeError(f"Device {serial} is not authorized/connected; check adb devices")
        return serial
    if len(devices) != 1:
        raise RuntimeError('Connect one authorized Android device, or specify its serial / ANDROID_SERIAL')
    return devices[0]


def paths(filename):
    path = Path(filename).expanduser()
    if not path.is_absolute():
        path = ROOT / 'target/recordings' / path
    if not path.suffix:
        path = path.with_suffix('.mp4')
    if path.suffix.lower() != '.mp4':
        raise RuntimeError('Recording filename must end in .mp4 (or have no extension)')
    path = path.resolve()
    outputs = {'video': path, 'log': path.with_suffix('.scrcpy.log'),
               'timeline': path.with_suffix('.assist.json'), 'metadata': path.with_suffix('.recording.json')}
    for output in outputs.values():
        if output.exists():
            raise RuntimeError(f'Refusing to overwrite {output}')
    path.parent.mkdir(parents=True, exist_ok=True)
    return outputs


class Recorder:
    def __init__(self, outputs, serial, seconds=0, no_audio=False, preview=False):
        self.outputs = outputs
        self.log = outputs['log'].open('w', encoding='utf-8')
        args = [executable('scrcpy'), '--serial=' + serial, '--record=' + str(outputs['video']),
                '--record-format=mp4', '--video-codec=h264', '--no-control']
        args += ['--no-audio'] if no_audio else ['--audio-codec=aac', '--require-audio']
        if not preview:
            args += ['--no-window', '--no-video-playback']
        if seconds:
            args += ['--time-limit=' + str(seconds)]
        try:
            self.process = subprocess.Popen(args, stdout=self.log, stderr=subprocess.STDOUT,
                creationflags=subprocess.CREATE_NEW_PROCESS_GROUP if os.name == 'nt' else 0)
        except BaseException:
            self.log.close()
            raise

    def ready(self):
        deadline = time.monotonic() + 25
        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise RuntimeError(f'scrcpy exited before recording; see {self.outputs["log"]}')
            text = self.outputs['log'].read_text(encoding='utf-8', errors='replace')
            if 'Recording started' in text:
                return
            time.sleep(.1)
        raise RuntimeError(f'scrcpy did not start recording in 25 seconds; see {self.outputs["log"]}')

    def stop(self):
        try:
            if self.process.poll() is None:
                self.process.send_signal(signal.CTRL_BREAK_EVENT if os.name == 'nt' else signal.SIGINT)
                try:
                    self.process.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    self.process.terminate()
                    self.process.wait(timeout=10)
                    raise RuntimeError('scrcpy did not finalize gracefully; MP4 may be incomplete')
            if self.process.returncode != 0:
                raise RuntimeError(f'scrcpy exited with {self.process.returncode}; see {self.outputs["log"]}')
        finally:
            self.log.close()


def connect(url, workspace, serial):
    if not url:
        info = Path(os.environ.get('GPUI_PD_MCP_INFO_FILE', ROOT / 'target/mcp-runtime.json'))
        if not info.is_file():
            raise RuntimeError('Start the desktop MCP relay and connect the phone; set GPUI_PD_MCP_INFO_FILE or --url')
        url = json.loads(info.read_text(encoding='utf-8'))['url']
    spec = importlib.util.spec_from_file_location('recording_mcp', ROOT / 'scripts/test-mcp.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    try:
        client = module.Client(url)
    except (OSError, urllib.error.URLError) as error:
        raise RuntimeError('Desktop MCP relay is unavailable; start it and reconnect the Android assistant bridge') from error
    workspace = workspace or 'remote/android-' + re.sub(r'[^A-Za-z0-9_-]', '_', serial)
    available = json.loads(client.tool('list_workspaces', {}))
    if not workspace.startswith('remote/') or not any(w['id'] == workspace and w['ready'] for w in available):
        raise RuntimeError(f'Phone workspace {workspace} is not connected/ready; connect the Android assistant bridge first')
    def command(action, argument=''):
        return client.command(workspace, action, argument if isinstance(argument, str) else json.dumps(argument))
    state = json.loads(command('assistant', {'action': 'poll'}))
    if any(r['status'] == 'waiting' for r in state['requests']):
        raise RuntimeError('The phone already has a pending assistant request; finish or stop it first')
    assist = json.loads(command('assist'))
    if assist['recording'] or assist['playing']:
        raise RuntimeError('The phone is already recording/playing an assist; save/stop it first')
    return command, workspace


def perform(command, prompt, timeout, recorder):
    try:
        response = json.loads(command('assistant', {'action': 'send', 'prompt': prompt}))
        request_id = max(r['id'] for r in response['requests'])
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if recorder.process.poll() is not None:
                raise RuntimeError('scrcpy stopped during the assist')
            state = json.loads(command('assistant', {'action': 'poll'}))
            request = next((r for r in state['requests'] if r['id'] == request_id), None)
            if request is None or request['status'] == 'cancelled':
                raise RuntimeError('Assistant request was cancelled or lost')
            if request['status'] == 'answered':
                speech = json.loads(command('speech'))
                if not speech.get('speaking'):
                    time.sleep(1)
                    return request_id
            time.sleep(.25)
        raise RuntimeError(f'Assistant exceeded {timeout} seconds')
    except BaseException:
        command('assistant-stop')
        raise
    finally:
        command('assist', {'action': 'stop'})


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('filename', nargs='?')
    p.add_argument('prompt', nargs='?')
    p.add_argument('--assist', action='store_true')
    p.add_argument('--no-wait', action='store_true')
    p.add_argument('--recipe', action='store_true')
    p.add_argument('--serial', default='')
    p.add_argument('--url', default='')
    p.add_argument('--workspace', default='')
    p.add_argument('--seconds', type=int, default=0)
    p.add_argument('--timeout', type=int, default=600)
    p.add_argument('--no-audio', action='store_true')
    p.add_argument('--preview', action='store_true')
    p.add_argument('--package', default='org.davehorner.pd_chord_bank')
    p.add_argument('--keep-system-bars', action='store_true')
    p.add_argument('--no-narration', action='store_true')
    a = p.parse_args()
    if a.recipe:
        for key in ['filename', 'prompt', 'serial', 'url', 'workspace']:
            setattr(a, key, os.environ.get('record_' + key, getattr(a, key)))
        a.seconds = int(os.environ.get('record_seconds', a.seconds))
    if not a.filename or (a.assist and not (a.prompt or '').strip()):
        p.error('Provide filename, then prompt for --assist')
    if a.seconds < 0 or a.timeout <= 0:
        p.error('seconds must be nonnegative; timeout must be positive')
    serial = device(a.serial)
    outputs = paths(a.filename)
    if a.no_wait:
        if not a.assist:p.error('--no-wait requires --assist')
        executable('ffmpeg');executable('ffprobe')
        for suffix in ['.raw.mp4','.raw.assist.json','.edit.json','.activity.json','.ffmpeg-filter.txt']:
            if outputs['video'].with_suffix(suffix).exists():raise RuntimeError('Existing no-wait recording companion: '+suffix)
    with ExitStack() as stack:
        if a.assist and not a.url:
            from android_recording import AndroidRecording
            services = stack.enter_context(AndroidRecording(serial, a.package))
            a.url = services.url
        command, workspace = connect(a.url, a.workspace, serial) if a.assist else (None, None)
        if command:
            stack.enter_context(recording_display(command, not a.keep_system_bars, not a.no_narration))
        record(a, serial, outputs, command, workspace)


@contextmanager
def recording_display(command, fullscreen, narration):
    original_fullscreen = json.loads(command('fullscreen'))['enabled'] if fullscreen else None
    original_speech = json.loads(command('speech'))['enabled'] if narration else None
    chrome = json.loads(command('chrome'))
    original_chrome = {key:chrome[key] for key in ('menu_visible','toolbar_visible','statusbar_visible','dock_visible')}
    dock = json.loads(command('dock'))
    original_dock = {'open':dock['open'],'panel':dock['selected_panel']}
    try:
        command('chrome', {'menu_visible':False,'toolbar_visible':False,'statusbar_visible':False,'dock_visible':False})
        if fullscreen:
            command('fullscreen', True)
        if narration:
            command('speech', {'enabled': True})
        # Let the WebView resize after system bars are removed, before scrcpy starts.
        time.sleep(.5)
        yield
    finally:
        try:
            if narration:
                command('speech', {'enabled': original_speech})
        finally:
            try:
                if fullscreen:
                    command('fullscreen', original_fullscreen)
            finally:
                try:
                    command('dock', original_dock)
                finally:
                    command('chrome', original_chrome)


def record(a, serial, outputs, command, workspace):
    metadata = dict(started=datetime.datetime.now().astimezone().isoformat(), serial=serial,
                    prompt=a.prompt if a.assist else None, workspace=workspace, status='recording',
                    audio='disabled' if a.no_audio else 'device output (AAC)', model_wait_in_video=True)
    capture_outputs = dict(outputs,video=outputs['video'].with_suffix('.raw.mp4')) if a.no_wait else outputs
    recorder = Recorder(capture_outputs, serial, seconds=a.seconds if not a.assist else 0,
                        no_audio=a.no_audio, preview=a.preview)
    timeline_started = False
    try:
        recorder.ready()
        video_ready = time.monotonic()
        print(f'Recording: {outputs["video"]}', flush=True)
        print('Close with Ctrl+C. Device audio is forwarded to the computer.', flush=True)
        if command:
            before = time.monotonic()
            command('assist', {'action': 'record', 'title': a.prompt[:120], 'prompt':a.prompt, 'include_model_wait': a.no_wait})
            metadata['assist_video_offset_seconds'] = (before + time.monotonic())/2 - video_ready
            timeline_started = True
            metadata['request_id'] = perform(command, a.prompt, a.timeout, recorder)
        else:
            if recorder.process.wait() != 0:
                raise RuntimeError(f'scrcpy failed; see {outputs["log"]}')
        metadata['status'] = 'completed'
    except KeyboardInterrupt:
        metadata['status'] = 'interrupted'
    except Exception as error:
        metadata['status'] = 'failed'
        metadata['error'] = str(error)
        raise
    finally:
        try:
            recorder.stop()
        except Exception as error:
            metadata['status'] = 'failed'
            metadata['error'] = str(error)
            raise
        finally:
            try:
                if timeline_started:
                    try:
                        recording = json.loads(command('assist', {'action': 'export'}))
                    except RuntimeError as error:
                        if 'exceeds bridge limit' not in str(error):
                            raise
                        # Large tours retain full captions/activity metadata. Export the
                        # stopped application-owned timeline in bounded debug chunks.
                        export_path=outputs['video'].with_suffix('.export.assist.json')
                        subprocess.run([executable('node'),str(ROOT/'scripts/export-android-assist.mjs'),
                                        '--serial',serial,'--package',a.package,'--output',str(export_path)],check=True)
                        recording=json.loads(export_path.read_text(encoding='utf-8'))
                        metadata['export_method']='bounded application debug bridge'
                    recording['prompt'] = a.prompt
                    if a.no_wait:
                        outputs['video'].with_suffix('.raw.assist.json').write_text(json.dumps(recording),encoding='utf-8')
                        from assist_video import export_no_wait
                        recording,edit = export_no_wait(capture_outputs['video'],outputs['video'],recording,metadata['assist_video_offset_seconds'])
                        metadata['edit'] = edit
                        metadata['model_wait_in_video'] = False
                        print(f"No-wait edit: {edit['source_duration_seconds']:.2f}s -> {edit['output_duration_seconds']:.2f}s; removed {edit['removed_seconds']:.2f}s",flush=True)
                    outputs['timeline'].write_text(json.dumps(recording), encoding='utf-8')
            except Exception as error:
                metadata['status'] = 'failed'
                metadata['error'] = str(error)
                raise
            finally:
                metadata['finished'] = datetime.datetime.now().astimezone().isoformat()
                outputs['metadata'].write_text(json.dumps(metadata, indent=2) + '\n', encoding='utf-8')
                print(f'Saved recording details: {outputs["metadata"]}', flush=True)


if __name__ == '__main__':
    try:
        main()
    except (RuntimeError, OSError, subprocess.SubprocessError, ValueError) as error:
        print(error, file=sys.stderr)
        sys.exit(1)
