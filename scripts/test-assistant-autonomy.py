"""Trigger a live model-driven catalog composition test in a disposable desktop.

Requires an MCP-enabled native editor and an existing Codex sign-in. Running
this command is the trigger; --trigger-file instead arms it until a file exists.
The assistant chooses its own catalog entries and performs the editor operations.
"""
import argparse
import importlib.util
import json
from pathlib import Path
import time
import uuid

spec = importlib.util.spec_from_file_location('autonomy_mcp', Path(__file__).with_name('test-mcp.py'))
mcp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mcp)


def exercise(args):
    client = mcp.Client(args.url)
    def command(action, value=''):
        return client.command(args.workspace, action, value if isinstance(value, str) else json.dumps(value))
    def read(action, value=''):
        return json.loads(command(action, value))

    chat = read('assistant').get('chat')
    if not isinstance(chat, dict):
        raise RuntimeError('Native embedded assistant is unavailable')
    if chat.get('running'):
        raise RuntimeError('Assistant is already running; use a disposable editor')
    if args.trigger_file:
        print('Armed; waiting for ' + str(args.trigger_file), flush=True)
        deadline = time.monotonic() + args.timeout
        while not args.trigger_file.exists():
            if time.monotonic() >= deadline:
                raise TimeoutError('Trigger file did not arrive')
            time.sleep(.25)

    token = 'AUTONOMY-' + uuid.uuid4().hex[:10]
    prompt = f'''Run this authorized autonomous song-creation test now.
Browse catalog scope tests, bundled examples (examples/example actions), and
catalog scope help. Choose and inspect at least one actual source from EACH
of tests, examples, and help; combine ideas from all three into a playable
original song in Scratch. Preserve existing documents and scratch contents.
The song must have a distinct verse, chorus, and outro, with an automatic
sequencer that progresses through all three sections and stops after the outro.
Label the sections with comments Verse, Chorus, and Outro. Give them audibly
different patterns or instrumentation. Keep the complete song short (about
20 seconds) so you can audition the entire arrangement during this test.
Use visible incremental edits and pointer/wire animations. Include a comment
containing {token} in Scratch. Start playback yourself using an actual control
or receiver, verify the section transitions, inspect console and audio levels,
and correct errors you introduce. Keep audio quiet and stop it at the end.
Do not save or overwrite files. No confirmation is needed for these in-app
actions. Finish with the exact source IDs from tests, examples, and help,
what each contributed, the section timings, and observed playback results.
Report missing catalog scopes or other blockers honestly; do not invent IDs.'''
    args.output.parent.mkdir(parents=True, exist_ok=True)
    report = {'trigger': str(args.trigger_file) if args.trigger_file else 'command',
              'token': token, 'prompt': prompt, 'passed': False}
    recording = False
    try:
        command('assist', {'action': 'record', 'title': 'Autonomous verse chorus outro song', 'prompt': prompt})
        recording = True
        command('assistant', {'action': 'ask', 'prompt': prompt})
        deadline = time.monotonic() + args.timeout
        previous = None
        while True:
            chat = read('assistant')['chat']
            report['chat'] = chat
            status = chat.get('status', '')
            if status != previous:
                print(status, flush=True)
                previous = status
            if not chat.get('running'):
                break
            if time.monotonic() >= deadline:
                raise TimeoutError('Autonomous assistant timed out')
            time.sleep(.5)
        report['chat'] = chat
        if not chat.get('status', '').startswith('Connected with ChatGPT'):
            raise AssertionError(chat.get('status', 'Assistant failed'))
        reply = next((m['content'] for m in reversed(chat.get('messages', [])) if m['role'] == 'assistant'), '')
        if not reply.strip():
            raise AssertionError('Assistant returned no response')
        timeline = read('assist', {'action': 'export'})
        report['timeline'] = timeline
        # Count nested document operations as well as direct editor actions.
        events = []
        for event in timeline['events']:
            action, argument = event['action'], event['argument']
            if action == 'document-command':
                nested = json.loads(argument)
                action, argument = nested['action'], nested.get('argument', '')
            events.append((action, argument))
        if sum(a == 'add' for a, _ in events) < 3:
            raise AssertionError('Assistant did not visibly create three objects')
        if not any(a == 'connect' for a, _ in events):
            raise AssertionError('Assistant did not connect objects')
        if not any(a in ('interact', 'message') for a, _ in events):
            raise AssertionError('Assistant did not exercise a control or receiver')
        if not any(token in str(b) for a, b in events if a == 'add'):
            raise AssertionError('Missing unique Scratch test marker')
        edits = ' '.join(str(b).lower() for a, b in events if a in ('add', 'edit-object'))
        for section in ('verse', 'chorus', 'outro'):
            if section not in edits:
                raise AssertionError('Missing song section: ' + section)
        report['passed'] = True
        print('PASS autonomous assistant performed visible edits, wiring and interaction', flush=True)
    except BaseException as error:
        report['error'] = str(error)
        raise
    finally:
        try:
            if recording:
                try:
                    if 'timeline' not in report:
                        report['timeline'] = read('assist', {'action': 'export'})
                finally:
                    command('assist', {'action': 'stop'})
        except Exception as error:
            report['cleanup_error'] = str(error)
            if report['passed']:
                report['passed'] = False
                raise
        finally:
            args.output.write_text(json.dumps(report, indent=2), encoding='utf-8')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--url', required=True)
    parser.add_argument('--workspace', default='editor')
    parser.add_argument('--timeout', type=float, default=300)
    parser.add_argument('--trigger-file', type=Path)
    parser.add_argument('--output', type=Path, default=Path('target/assistant-autonomy-result.json'))
    exercise(parser.parse_args())
