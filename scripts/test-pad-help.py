"""Exercise original pad Help controls through the embedded editor's semantic driver."""
import argparse, importlib.util, json, time
from pathlib import Path

spec = importlib.util.spec_from_file_location('mcp', Path(__file__).with_name('test-mcp.py'))
mcp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mcp)
p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--url', required=True)
args = p.parse_args()
c = mcp.Client(args.url)
command = lambda action, arg='': c.command('help', action, arg)
help = lambda action='state', **kw: json.loads(command('help', json.dumps({'action': action, **kw})))
help('back')
help('filter', library='All', query='', sound='all', status='all', controls='all',
     console='all', interaction='all', audition='all', files='all')
help('duration', seconds=15)
help('open', id='else-help-pad-help.pd')
deadline = time.monotonic() + 15
while help()['loading']:
    assert time.monotonic() < deadline
    time.sleep(.05)
time.sleep(.2)
command('clear-console')
command('record-interactions', 'true')
command('clear-interactions')
controls = json.loads(command('controls'))
pad = next(row for row in controls if row['path'] == [] and row['text'].startswith('else/pad '))
assert 'pointer' in pad['actions'], pad
for phase, x, y in [(0, 12, 60), (1, 20, 55), (2, 20, 55)]:
    command('interact', json.dumps({'id': pad['id'], 'action': 'pointer', 'phase': phase, 'x': x, 'y': y}))
# Original help messages must still drive the GUI's actual inlet.
resize = next(row for row in controls if row['path'] == [] and row['text'] == 'dim 50 75')
command('interact', json.dumps({'id': resize['id'], 'action': 'bang'}))
time.sleep(.2)
console = json.loads(command('console'))
assert not any('error:' in line or "couldn't create" in line for line in console), console
events = json.loads(command('interaction-log'))['events']
assert len(events) >= 4, events
command('record-interactions', 'false')
help('pause')
print('PASS original pad Help: pointer press/drag/release, original dimension message, clean console, recorded interactions')
