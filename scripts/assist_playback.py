"""Shared assist validation and model-free playback for desktop and Android."""
import json
from pathlib import Path
import time
ROOT=Path(__file__).resolve().parent.parent


def load_assist(filename):
    path=Path(filename).expanduser()
    if not path.is_file() and not path.is_absolute():
        path=ROOT/'target/recordings'/path
    if not path.is_file():raise RuntimeError(f'Assist file not found: {filename}')
    if path.stat().st_size>64*1024*1024:raise RuntimeError('Assist file exceeds 64 MiB')
    data=json.loads(path.read_text(encoding='utf-8-sig'))
    if not isinstance(data,dict) or data.get('format')!='gpui-pd-assist' or data.get('version')!=1:
        raise RuntimeError('Expected a gpui-pd-assist version 1 file')
    duration=data.get('duration_ms')
    if type(duration) is not int or not 0<=duration<=86_400_000 or not isinstance(data.get('events'),list):
        raise RuntimeError('Invalid assist duration or events')
    return path.resolve(),data


def play(command,data,timeout):
    before=json.loads(command('assistant',{'action':'poll'}))['requests']
    command('assist',{'action':'load','recording':data})
    try:
        command('assist',{'action':'play'})
        deadline=time.monotonic()+timeout
        progress=time.monotonic()+20
        while time.monotonic()<deadline:
            state=json.loads(command('assist'))
            if state.get('error'):raise RuntimeError(state['error'])
            if not state['playing'] and not state['animating']:
                if not json.loads(command('speech')).get('speaking'):
                    if state['position_ms']<data['duration_ms']:raise RuntimeError('Replay stopped before completion')
                    after=json.loads(command('assistant',{'action':'poll'}))['requests']
                    if before!=after:raise RuntimeError('Assistant requests changed during offline playback')
                    print('Playback complete. No model requests.',flush=True)
                    return
            if time.monotonic()>=progress:
                print(f"Playing {state['position_ms']/1000:.1f}s / {data['duration_ms']/1000:.1f}s",flush=True)
                progress=time.monotonic()+20
            time.sleep(.2)
        raise RuntimeError('Assist playback timed out')
    finally:
        command('assist',{'action':'stop'})
