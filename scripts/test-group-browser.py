"""Group browser/Android fixture setup and verification via the app's MCP bridge."""
import argparse,json,time,base64
from pathlib import Path
from importlib.machinery import SourceFileLoader
C=SourceFileLoader('group_web_mcp',str(Path(__file__).with_name('test-mcp.py'))).load_module().Client
def run(url,workspace,action,archive=None):
 c=C(url);cmd=lambda a,b='':c.command(workspace,a,b if isinstance(b,str) else json.dumps(b));state=Path('target')/(workspace.replace('/','-')+'-group-before.json')
 if action=='setup':
  source=Path('target/patch-folder-fixture/main.pd').read_text();cmd('documents',dict(action='open',name='main.pd',source=source,context=json.dumps(dict(patchDirectory='/pd/export-fixture',currentExample=None)),dirty=True))
  cmd('group',dict(action='new',name='Portable duplicate voices'));one=json.loads(cmd('group',dict(action='add')))['instances'][0];two=json.loads(cmd('group',dict(action='duplicate')))['instances'][1];assert one['key']!=two['key'];cmd('edit-object',dict(index=1,text='*~ 0.025'));cmd('session',dict(action='control',key=one['key'],control='volume',value=.37));cmd('session',dict(action='control',key=two['key'],control='mute',value=1));cmd('session',dict(action='mixer'));time.sleep(.4);before=json.loads(cmd('group',dict(action='snapshot')));state.write_text(json.dumps(before));assert len(before['workspace']['panes'])==3;cmd('group',dict(action='export'));print('Export requested; saved expected state in',state)
 elif action=='open':
  data=base64.b64encode(Path(archive).read_bytes()).decode();js='pd.openGroupBytes(Uint8Array.from(atob('+json.dumps(data)+'),c=>c.charCodeAt(0)).buffer,{replace:true}).then(()=>console.log("GROUP_REOPEN_OK")).catch(e=>console.error("GROUP_REOPEN_ERROR",String(e)))';cmd('javascript',dict(source=js,run=True));print('Reopen requested')
 elif action=='verify':
  before=json.loads(state.read_text());deadline=time.monotonic()+20
  while time.monotonic()<deadline:
   after=json.loads(cmd('group',dict(action='snapshot')))
   if after['id']==before['id'] and len(after['workspace']['panes'])==3:break
   time.sleep(.2)
  def docs(s):return sorted((d['id'],d['name'],d['source']) for p in s['workspace']['panes'] for d in p['documents'])
  assert docs(after)==docs(before);assert len(json.loads(cmd('group'))['instances'])==2
  assert sorted((p['key'],p['gain'],p['muted']) for p in after['workspace']['panes'])==sorted((p['key'],p['gain'],p['muted']) for p in before['workspace']['panes'])
  assert len(json.loads(cmd('session'))['documents'])==3;assert all('/pd/groups/' in f['context'] for f in after['workspace']['folders']);print('PASS',workspace,'Group reopen: two independent instances, per-instance changes, mixer and mounted companion folders.')
 elif action=='save':cmd('group',dict(action='save'));print('Save requested')
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--url',required=True);p.add_argument('--workspace',required=True);p.add_argument('action',choices=['setup','open','verify','save']);p.add_argument('archive',nargs='?');a=p.parse_args();run(a.url,a.workspace,a.action,a.archive)
