"""Isolated live Group regression; replaces only the specified test workspace."""
import argparse,json,time,uuid,zipfile
from pathlib import Path
from importlib.machinery import SourceFileLoader
C=SourceFileLoader('group_mcp',str(Path(__file__).with_name('test-mcp.py'))).load_module().Client
fixture=SourceFileLoader('group_fixture',str(Path(__file__).with_name('test-save-patch-folder.py'))).load_module()
def exercise(url,workspace='editor'):
 c=C(url);cmd=lambda a,b='':c.command(workspace,a,b if isinstance(b,str) else json.dumps(b))
 root=fixture.create_fixture();source=(root/'main.pd').read_text();cmd('documents',dict(action='open',name='main.pd',source=source,context=str(root),dirty=True))
 cmd('group',dict(action='new',name='Group round trip'));one=json.loads(cmd('group',dict(action='add')))['instances'][0];two=json.loads(cmd('group',dict(action='duplicate')))['instances'][1]
 assert one['key']!=two['key'];cmd('edit-object',dict(index=1,text='*~ 0.025'));cmd('session',dict(action='control',key=one['key'],control='volume',value=.37));cmd('session',dict(action='control',key=two['key'],control='mute',value=1))
 cmd('session',dict(action='mixer'))
 for reference,label in [('doc:9000001:1','Editable generated Scratch'),('assistant-session','Editable generated Session')]:
  cmd('session',dict(action='activate',id=reference));cmd('add',dict(kind='text',text=label,x=20,y=650))
 cmd('group',dict(action='select'));before=json.loads(cmd('group',dict(action='snapshot')));members=[p for p in before['workspace']['panes'] if p['key']<9000000];assert len(members)==2;assert members[0]['documents'][0]['source']!=members[1]['documents'][0]['source']
 # Browsing a new tab must not enroll it in the Group.
 cmd('documents',dict(action='open',name='Not a member.pd',source='#N canvas 0 0 200 200 12;\n',dirty=True));assert len(json.loads(cmd('group'))['instances'])==2
 out=Path('target')/('group-live-'+uuid.uuid4().hex[:8]);folder=out/'saved';out.mkdir();archive=out/'export.pd-group.zip';cmd('group',dict(action='save',path=str(folder.resolve())));cmd('group',dict(action='export',path=str(archive.resolve())))
 m=json.loads((folder/'pd-group.json').read_text());assert len(m['bases'])==3 # one patch base plus editable Scratch and Session
 patch=[d for p in m['workspace']['panes'] if p['key']<9000000 for d in p['documents']];assert patch[0]['base']==patch[1]['base'];assert any(d['differences'] for d in patch)
 generated=[d for p in m['workspace']['panes'] if p['key']>=9000000 for d in p['documents']];assert len(generated)==2 and all(d['differences'] for d in generated)
 assert all('source' not in d for d in patch);assert len(m['companions'])==6
 with zipfile.ZipFile(archive) as z:assert z.testzip() is None;assert len([n for n in z.namelist() if n.startswith('group/assets/')])==len(set(r['blob'] for r in list(m['bases'].values())+list(m['companions'].values()) if 'blob' in r))
 root.rename(root.with_name(root.name+'-unavailable'))
 for path in [folder,archive]:
  cmd('group',dict(action='open',path=str(path.resolve()),replace=True));deadline=time.monotonic()+20
  while time.monotonic()<deadline:
   after=json.loads(cmd('group',dict(action='snapshot')))
   if len(json.loads(cmd('session'))['documents'])==4 and after['workspace']['master_muted']==before['workspace']['master_muted']:break
   time.sleep(.2)
  def docs(s):return sorted((d['id'],d['name'],d['source']) for p in s['workspace']['panes'] for d in p['documents'])
  assert docs(after)==docs(before)
  assert sorted((p['key'],p['gain'],p['muted']) for p in after['workspace']['panes'])==sorted((p['key'],p['gain'],p['muted']) for p in before['workspace']['panes'])
  for f in after['workspace']['folders']:assert (Path(f['context'])/'audio/drums/hit.wav').read_bytes()==(root.with_name(root.name+'-unavailable')/'audio/drums/hit.wav').read_bytes()
 print('PASS native Group folder and ZIP reopen: duplicate instances, independent edits/mixer, explicit membership, nested companions, deduplicated blobs, original folder unavailable. '+str(out))
 return out
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--url',required=True);p.add_argument('--workspace',default='editor');a=p.parse_args();exercise(a.url,a.workspace)
