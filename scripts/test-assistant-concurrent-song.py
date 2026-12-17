"""Trigger concurrent, narrated document assistants to compose a song.

Run against a disposable MCP-enabled desktop with Codex sign-in. The native
coordinator must delegate to independent document sessions, not simulate them
with sequential tool calls. A JSON report retains worker overlap and sources.
"""
import argparse
import importlib.util
import json
from pathlib import Path
import time
import uuid

spec = importlib.util.spec_from_file_location('song_mcp', Path(__file__).with_name('test-mcp.py'))
mcp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mcp)


def run(args):
    client = mcp.Client(args.url)
    def command(action, value=''):
        return client.command(args.workspace, action, value if isinstance(value, str) else json.dumps(value))
    def read(action, value=''):
        return json.loads(command(action, value))
    initial = read('assistant')['chat']
    if initial is None or initial['running']:
        raise RuntimeError('Requires an idle native assistant in a disposable desktop')
    token = 'SONG-' + uuid.uuid4().hex[:10]
    prompt = f'''Run a live concurrent document-assistant test now. You are the
coordinator. Use exactly {args.documents} distinct visible document panes and
the delegate tool with one task per pane in ONE call. Set assistant_pointers
to at least {args.documents} first. Sequential editing by you does not qualify.
Before delegation, inspect actual catalog tests, examples, and help sources.
Use catalog discovery and source inspection; choose real returned IDs. Open
the selected references as split panes using split-view ids. No files may be
saved or overwritten. Preserve existing scratch work. Enable read aloud.
Explain OUT LOUD with narrate what each reference teaches BEFORE delegating.
Assign musical roles such as drums, bass, and melody across the panes. Every
worker must work in its own pane and use its own document voice and pointer.
Give workers concrete source excerpts/ideas from tests, examples, and help,
because workers cannot browse the global catalog themselves.
Build complementary parts of ONE short song with verse, chorus, and outro:
verse 0-6 seconds, chorus 6-12 seconds, outro 12-16 seconds then stop. Use a
common tempo and a visible local START control in each pane. Wire
r gpui-session-play to local START/reset and r gpui-session-stop to stop. Use local $0
receivers to avoid collisions. Label each part Verse, Chorus, Outro and include
the marker {token} in a comment in EVERY worker document. Have each worker
make at least three objects, real signal/control connections, and audition
its part through an actual control. Quiet audio only; stop after audition.
Essential worker instruction: use narrate repeatedly to TEACH HOW IT WORKS,
not announce tool calls or planning. Explain how metro clocks the pattern,
how counters select notes, how envelopes shape sounds, how signals reach the
output, and what changes at the chorus and outro. Point to the objects being
explained. Continue moving and editing relevant objects WHILE speech plays;
use narrate without wait:true. Do not freeze the pointer until speech ends. Speak before the first edit,
after wiring a functional group, and before playback. Do not remain silent
while building. Narration must be actual document speech, not only chat text.
Workers must use visible incremental edits and animated wires. No whole-source
replacement. Each worker inspects source, controls, console and levels and
reports actual observations. You collect all worker results, check each pane,
then demonstrate the parts together using Session control start (one shared
transport trigger, not separate per-document starts) and
explain what to listen for. Stop all test audio afterward. Do not ask for
confirmation for these authorized in-app operations. Report blockers honestly.
Finish with source IDs, pane roles, section timings and measured results.'''
    report = {'passed': False, 'token': token, 'prompt': prompt, 'samples': [], 'documents': {}}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    original_settings = read('settings')
    started = False
    worker_keys = set()
    try:
        command('assistant', {'action': 'ask', 'prompt': prompt})
        started = True
        deadline = time.monotonic() + args.timeout
        previous = None
        max_running = 0
        spoken = set()
        moving_while_speaking = set()
        last_pointer = {}
        was_speaking = {}
        while True:
            chat = read('assistant')['chat']
            report['chat'] = chat
            workers = chat.get('workers', [])
            worker_keys.update(w['document'] for w in workers)
            active = [w['document'] for w in workers if w['status'] == 'running']
            max_running = max(max_running, len(set(active)))
            report['samples'].append({'elapsed': round(args.timeout - (deadline-time.monotonic()), 2), 'workers': workers})
            for worker in workers:
                key = worker['document']
                speech = json.loads(command('document-command', {'document': key, 'action': 'speech', 'argument': ''}))
                pointer = json.loads(command('document-command', {'document': key, 'action': 'agent-pointer', 'argument': 'state'}))
                position = pointer.get('pointer', {}).get('screen') if isinstance(pointer.get('pointer'), dict) else None
                if speech.get('speaking'):
                    spoken.add(key)
                    if was_speaking.get(key) and position is not None and key in last_pointer and position != last_pointer[key]:
                        moving_while_speaking.add(key)
                was_speaking[key] = bool(speech.get('speaking'))
                if position is not None:
                    last_pointer[key] = position
            status = (chat['status'], tuple(active), tuple(sorted(spoken)), tuple(sorted(moving_while_speaking)))
            if status != previous:
                print(f'{status[0]} | active workers {active} | heard documents {sorted(spoken)} | moving during speech {sorted(moving_while_speaking)}', flush=True)
                previous = status
                args.output.write_text(json.dumps(report, indent=2), encoding='utf-8')
            if not chat['running']:
                break
            if time.monotonic() >= deadline:
                raise TimeoutError('Concurrent song creation exceeded timeout')
            time.sleep(.5)
        report['max_simultaneous_workers'] = max_running
        report['speaking_documents'] = sorted(spoken)
        report['moving_while_speaking'] = sorted(moving_while_speaking)
        if not chat['status'].startswith('Connected with ChatGPT'):
            raise AssertionError(chat['status'])
        workers = chat.get('workers', [])
        if len(workers) != args.documents or any(w['status'] != 'complete' for w in workers):
            raise AssertionError('Not all requested document workers completed')
        if max_running < args.documents:
            raise AssertionError('Requested document workers did not overlap')
        for worker in workers:
            key = worker['document']
            source = command('document-command', {'document': key, 'action': 'source', 'argument': ''})
            report['documents'][str(key)] = source
            if key not in spoken:
                raise AssertionError(f'Document {key} never produced observable speech')
            if key not in moving_while_speaking:
                raise AssertionError(f'Document {key} never moved its pointer during speech')
            for marker in (token, 'verse', 'chorus', 'outro'):
                if marker.lower() not in source.lower():
                    raise AssertionError(f'Document {key} missing {marker}')
            if source.count('#X connect ') < 2:
                raise AssertionError(f'Document {key} lacks connected musical objects')
        report['passed'] = True
        print('PASS concurrent document workers, spoken explanations and three song sections', flush=True)
    except BaseException as error:
        report['error'] = str(error)
        raise
    finally:
        try:
            if started:
                command('assistant-stop')
            for key in worker_keys:
                command('session', {'action':'control','key':key,'control':'stop'})
            # The coordinator can change concurrency and speech preferences.
            command('settings', original_settings)
        except Exception as error:
            report['cleanup_error'] = str(error)
            report['passed'] = False
        args.output.write_text(json.dumps(report, indent=2), encoding='utf-8')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--url', required=True)
    parser.add_argument('--workspace', default='editor')
    parser.add_argument('--documents', type=int, choices=range(2, 9), default=3)
    parser.add_argument('--timeout', type=float, default=1200)
    parser.add_argument('--output', type=Path, default=Path('target/assistant-concurrent-song-result.json'))
    run(parser.parse_args())
