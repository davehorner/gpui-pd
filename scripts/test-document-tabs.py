#!/usr/bin/env python3
"""Exercise temporary Pd document tabs in a running editor, then restore its active tab."""
import argparse
import json
from pathlib import Path
from importlib.machinery import SourceFileLoader

Client=SourceFileLoader('mcp_test',str(Path(__file__).with_name('test-mcp.py'))).load_module().Client
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--url',required=True)
args=parser.parse_args()
client=Client(args.url)
def command(action,argument=''):
    return client.command('editor',action,argument)
def documents(**options):
    return json.loads(command('documents',json.dumps(options)))

original=documents()['active']
source=command('source')
running=json.loads(command('levels'))[0]
created=[]
try:
    first=documents(action='open',name='Temporary A.pd',source='#N canvas 0 0 400 300 12;\n#X obj 20 20 osc~ 220;')['active'];created.append(first)
    command('add',json.dumps(dict(kind='obj',text='*~ 0.1',x=20,y=70)))
    edited=command('source')
    second=documents(action='open',name='Temporary B.pd',source='#N canvas 0 0 400 300 12;\n#X obj 20 20 noise~;')['active'];created.append(second)
    assert second!=first!=original
    documents(action='select',id=first)
    assert command('source')==edited
    command('undo');assert '*~ 0.1' not in command('source')
    command('redo');assert command('source')==edited
    assert json.loads(command('levels'))[0]==running,'Tab selection changed DSP state'
    try:
        documents(action='open',source='invalid Pd source')
    except RuntimeError:
        pass
    else:
        raise AssertionError('Invalid source accepted')
    assert documents()['active']==first
finally:
    documents(action='select',id=original)
    for tab in created:
        documents(action='close',id=tab,discard_changes=True)
assert command('source')==source,'Original patch changed'
assert json.loads(command('levels'))[0]==running
print('PASS: temporary tabs retain edits and undo/redo, original patch restored, DSP unchanged')
