#!/usr/bin/env python3
"""Check every bundled TOC example against the running host, preserving the active document."""
import argparse,json,time
from pathlib import Path
from importlib.machinery import SourceFileLoader
Client=SourceFileLoader('mcp_test',str(Path(__file__).with_name('test-mcp.py'))).load_module().Client
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--url',required=True)
args=parser.parse_args();client=Client(args.url)
def cmd(action,arg=''):return client.command('editor',action,arg)
def documents(**options):return json.loads(cmd('documents',json.dumps(options)))
original=documents()['active'];source=cmd('source');running=json.loads(cmd('levels'))[0]
examples=[e for e in json.loads(cmd('examples')) if e['path'].startswith('doc/')]
assert len(examples)==17,len(examples)
preview=documents(action='open',name='TOC test.pd',source='#N canvas 0 0 400 300 12;')['active']
try:
    before=json.loads(cmd('levels'))[0]
    try:cmd('example','missing-toc-regression-example')
    except RuntimeError:pass
    else:raise AssertionError('Unknown example was accepted')
    assert json.loads(cmd('levels'))[0]==before,'Failed selection stopped DSP'
    for example in examples:
        print('Opening',example['id'],flush=True)
        cmd('example',example['id']);expected=Path(example['path']).name
        time.sleep(.3)
        deadline=time.monotonic()+5
        while cmd('title')!=expected:
            assert time.monotonic()<deadline,(example['id'],cmd('title'))
            time.sleep(.05)
        assert not any('Unknown Pd example' in str(row) for row in json.loads(cmd('console'))),example['id']
finally:
    documents(action='select',id=original)
    documents(action='close',id=preview,discard_changes=True)
    if not running:cmd('stop')
assert cmd('source')==source,'Original document changed'
print(f'PASS: {len(examples)} TOC examples opened; invalid selection preserved DSP; original document restored')
