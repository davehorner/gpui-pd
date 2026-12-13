"""Verify rendered document switching and bidirectional pan via a live MCP editor."""
import argparse,json,time
from importlib.machinery import SourceFileLoader
Client=SourceFileLoader('mcp_test',__file__.replace('test-mcp-scroll.py','test-mcp.py')).load_module().Client
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--url',required=True);p.add_argument('--workspace',required=True)
a=p.parse_args();c=Client(a.url)
cmd=lambda action,arg='':c.command(a.workspace,action,arg)
examples=json.loads(cmd('examples'))
ids=[e['id'] for e in examples if e['id'].startswith('pd-help-')][:2]
core=[e['id'] for e in examples if not e['category'].startswith('Help')]
if core:ids.insert(1,core[0]);ids.append(core[-1])
assert ids
cmd('stop')
try:
 for eid in ids:
  cmd('canvas-pan','[0,-400]')
  cmd('example',eid)
  expected=next(e['path'].split('/')[-1] for e in examples if e['id']==eid)
  for _ in range(100):
   if cmd('title')==expected:break
   time.sleep(.1)
  else:raise AssertionError('Example did not open: '+eid)
  time.sleep(.5) # Read after layout, not just immediately after command acceptance.
  v=json.loads(cmd('canvas-view'));assert v['offset']==[0,0],(eid,v)
  cmd('canvas-pan','[0,-300]');time.sleep(.2)
  down=json.loads(cmd('canvas-view'))
  cmd('canvas-pan','[0,10000]');time.sleep(.2)
  up=json.loads(cmd('canvas-view'));assert up['offset'][1]==0,(eid,up)
  print(json.dumps({'id':eid,'opened':v['offset'],'down':down['offset'],'up':up['offset']}),flush=True)
 print('PASS: MCP document switching and scrolling upward after rendered layout')
finally:cmd('stop')
