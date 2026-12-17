#!/usr/bin/env python3
"""Live regression for selected TOC splits and active-pane routing; restores the previous selection."""
import argparse,json,time
from pathlib import Path
from importlib.machinery import SourceFileLoader
Client=SourceFileLoader('mcp_test',str(Path(__file__).with_name('test-mcp.py'))).load_module().Client
parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--url',required=True)
client=Client(parser.parse_args().url)
def command(action,argument=''):return client.command('editor',action,argument)
def split(options=None):return json.loads(command('split-view','' if options is None else json.dumps(options)))
original=split();original_source=command('source');original_dsp=json.loads(command('levels'))[0]
selection=['editor-demo','test-gop-arrays']
try:
    split({'ids':selection});deadline=time.monotonic()+15
    while True:
        state=split()
        if not state['loading'] and not state['queued'] and len(state['panes'])==2 and all(p['bounds'] for p in state['panes']):break
        assert time.monotonic()<deadline,state
        time.sleep(.1)
    a,b=[pane['bounds'] for pane in state['panes']]
    assert a[0]+a[2]<=b[0]+2 or b[0]+b[2]<=a[0]+2 or a[1]+a[3]<=b[1]+2 or b[1]+b[3]<=a[1]+2,(a,b)
    for pane in state['panes']:
        split({'active':pane['key']})
        assert command('title')==pane['name']
        assert json.loads(command('canvas-view'))['zoom']>0
    print('PASS: selected patches have separate fitted canvases and commands follow pane focus')
finally:
    if split()['selected']==selection:
        split({'active':original['active'],'ids':original['selected']})
        time.sleep(.2)
        if not original_dsp:command('stop')
        assert command('source')==original_source,'Original source changed'
    else:
        print('User changed selection during the test; left it untouched')
