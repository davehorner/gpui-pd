"""Live MCP regression for corrected and newly recurring Pd diagnostics.
Run against an isolated test editor; opens a disposable patch and closes it afterward.
"""
import argparse,json,time
from pathlib import Path
from importlib.machinery import SourceFileLoader
Client=SourceFileLoader('console_test_mcp',str(Path(__file__).with_name('test-mcp.py'))).load_module().Client

def exercise(url,workspace='editor'):
 c=Client(url)
 def cmd(action,value=''):
  return c.command(workspace,action,value if isinstance(value,str) else json.dumps(value))
 def console():return json.loads(cmd('console','state'))
 def wait(predicate,description):
  until=time.monotonic()+8
  while time.monotonic()<until:
   value=console()
   if predicate(value):return value
   time.sleep(.1)
  raise AssertionError((description,console()))
 tab=json.loads(cmd('documents',dict(action='open',name='Console recovery test.pd',source='#N canvas 0 0 500 300 12;\n#X obj 80 80 gpui_pd_missing_console_test;\n',dirty=False)))['active']
 try:
  cmd('start');wait(lambda v:v['overlay']['visible'],'Missing object must raise diagnostics')
  generation=console()['generation']
  cmd('edit-object',dict(index=0,text='osc~ 440'))
  wait(lambda v:not v['overlay']['visible'] and not v['lines'] and v['generation']>generation,'Correction must clear console and overlay')
  cmd('edit-object',dict(index=0,text='gpui_pd_missing_console_test'))
  wait(lambda v:v['overlay']['visible'],'New error must reopen overlay')
  cmd('edit-object',dict(index=0,text='gpui_pd_missing_again_console_test'))
  wait(lambda v:any('gpui_pd_missing_again_console_test' in line for line in v['lines']),'New diagnostics must be captured')
  time.sleep(2.5)
  state=console();assert state['overlay']['visible'] and any('gpui_pd_missing_again_console_test' in line for line in state['lines']),state
  cmd('edit-object',dict(index=0,text='osc~ 330'))
  wait(lambda v:not v['overlay']['visible'] and not v['lines'],'Next quiet correction must clear recurring diagnostics')
  print('PASS: correction clears old diagnostics; new diagnostics remain visible; later correction clears them.')
 finally:
  cmd('documents',dict(action='close',id=tab,discard_changes=True))
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--url',required=True);p.add_argument('--workspace',default='editor');a=p.parse_args();exercise(a.url,a.workspace)
