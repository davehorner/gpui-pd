"""Check that native example startup does not silently reload and reset gain."""
import argparse
import importlib.util
from pathlib import Path
import json
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--url', required=True)
parser.add_argument('--workspace', default='help')
args = parser.parse_args()
spec = importlib.util.spec_from_file_location('mcp_test', Path(__file__).with_name('test-mcp.py'))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
client = module.Client(args.url)
for attempt in range(3):
    client.command(args.workspace, 'example', 'else-help-bandstop~-help.pd')
    deadline = time.monotonic() + 5
    while True:
        levels = json.loads(client.command(args.workspace, 'levels'))
        if levels[0] == 1 and levels[1] == 0 and max(levels[4:6]) > -90:
            break
        if time.monotonic() >= deadline:
            raise AssertionError(f'Example startup is silent: {levels}')
        time.sleep(0.1)
    time.sleep(0.4)
    levels = json.loads(client.command(args.workspace, 'levels'))
    assert levels[0] == 1 and max(levels[4:6]) > -90, levels
    print(f'Start {attempt + 1}: signal remains active, peaks {levels[4:6]}')
