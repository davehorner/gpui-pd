"""Exercise timed Catalog document changes in a debug standalone editor."""
import argparse
import base64
import importlib.util
import json
from pathlib import Path
import time

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location('native', ROOT / 'scripts/play-assist-native.py')
native = importlib.util.module_from_spec(spec)
spec.loader.exec_module(native)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--seconds', type=int, default=1)
    parser.add_argument('--passes', type=int, default=2)
    parser.add_argument('--keep-open', action='store_true', help='Keep the test launcher attached until the editor closes')
    args = parser.parse_args()
    report = {'passes': [], 'passed': False}
    destination = ROOT / 'target/catalog-playback-regression.json'
    with native.native_editor(None, allow_model=True) as command:
        endpoint = {'url': command.endpoint, 'pid': command.native_pid, 'workspace': 'editor'}
        (ROOT / 'target/catalog-test-endpoint.json').write_text(json.dumps(endpoint))
        command('fullwindow', {'enabled': True, 'fullwindow_controls': True})
        for iteration in range(args.passes):
            command('help', {'action': 'filter', 'library': 'All'})
            command('help', {'action': 'duration', 'seconds': args.seconds})
            command('help', {'action': 'play'})
            visited = []
            previous = None
            deadline = time.monotonic() + 90
            while time.monotonic() < deadline:
                state = json.loads(command('help', {'action': 'state'}))
                current = state.get('current')
                if current and current['id'] != previous:
                    previous = current['id']
                    visited.append(previous)
                    print(f"Pass {iteration + 1}: {state['index'] + 1}/{len(state['queue'])} {previous}", flush=True)
                if state.get('error'):
                    raise RuntimeError(state['error'])
                if state['completed']:
                    break
                if not state['active']:
                    raise RuntimeError(f'Playback stopped early at {previous}')
                time.sleep(.15)
            else:
                raise RuntimeError(f'Playback timed out at {previous}')
            if len(visited) != len(state['queue']):
                raise RuntimeError(f"Visited {len(visited)} of {len(state['queue'])} patches")
            report['passes'].append({'visited': visited, 'completed': state['completed'], 'last_result': state.get('last_result')})
            destination.write_text(json.dumps(report, indent=2))
        report['passed'] = True
        report['window'] = json.loads(command('fullwindow'))
        destination.write_text(json.dumps(report, indent=2))
        client = native.mcp.Client(command.endpoint)
        result = client.rpc('tools/call', {'name': 'pd_screenshot', 'arguments': {'workspace': 'editor', 'target': 'window', 'max_width': 1400}})
        for item in result['content']:
            if item['type'] == 'image':
                (ROOT / 'target/catalog-playback-regression.png').write_bytes(base64.b64decode(item['data']))
        print(f'PASS: {args.passes} Catalog passes; fullwindow editor left open at {command.endpoint}', flush=True)
        if args.keep_open:
            command.native_process.wait()


if __name__ == '__main__':
    main()
