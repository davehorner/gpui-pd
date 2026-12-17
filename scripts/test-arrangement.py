"""Live native arrangement round trip. Use an isolated editor; this replaces its documents."""
import argparse,json,time,uuid,zipfile
from pathlib import Path
from importlib.machinery import SourceFileLoader
Client=SourceFileLoader('arrangement_mcp',str(Path(__file__).with_name('test-mcp.py'))).load_module().Client
fixture_module=SourceFileLoader('arrangement_fixture',str(Path(__file__).with_name('test-save-patch-folder.py'))).load_module()
def exercise(url,workspace='editor'):
 c=Client(url);cmd=lambda a,b='':c.command(workspace,a,b if isinstance(b,str) else json.dumps(b))
 deadline=time.monotonic()+10
 while time.monotonic()<deadline:
  levels=json.loads(cmd('levels'))
  if levels and levels[0]:break
  time.sleep(.1)
 time.sleep(.5) # Let the initial example's queued document events settle before replacing its tab.
 assert len(json.loads(cmd('session'))['documents'])==1,'Run this regression in a fresh isolated editor'
 root=fixture_module.create_fixture();base=json.loads(cmd('documents'))['active'];source=(root/'main.pd').read_text()
 source=source.replace('#X connect 0 0 1 0;','#X obj 20 210 tgl 19 0 empty empty RUN 0 -10 0 12 #ffffff #000000 #000000 0 1;\n#X obj 20 250 metro 100;\n#X obj 20 290 f 0;\n#X obj 120 290 + 1;\n#X floatatom 20 330 5 0 0 0 - - - 0;\n#X connect 7 0 8 0;\n#X connect 8 0 9 0;\n#X connect 9 0 10 0;\n#X connect 10 0 9 1;\n#X connect 9 0 11 0;\n#X connect 0 0 1 0;')
 def add(name,text):return json.loads(cmd('documents',dict(action='open',name=name,source=text,context=str(root),dirty=True)))['active']
 a=add('Unsaved A.pd',source);cmd('documents',dict(action='close',id=base,discard_changes=True));add('Inactive unsaved.pd',source.replace('0.01','0.012'));add('Unsaved B.pd',source.replace('0.01','0.015'))
 row=next(d for d in json.loads(cmd('session'))['documents'] if d['name'].startswith('Unsaved A.pd'));cmd('session',dict(action='activate',id=row['id']));cmd('session',dict(action='mixer'))
 cmd('session',dict(action='scratch',activate=True));cmd('source-update','#N canvas 0 0 400 300 12;\n#X text 20 20 Preserve scratch notes;\n');cmd('session',dict(action='scratch'))
 session=json.loads(cmd('session'));rows={d['name'].removesuffix(' *'):d for d in session['documents']}
 for name,gain,muted in [('Unsaved A.pd',.35,False),('Unsaved B.pd',.18,True)]:
  d=rows[name];cmd('session',dict(action='control',key=d['key'],control='volume',value=gain));cmd('session',dict(action='control',key=d['key'],control='mute',value=int(muted)));cmd('session',dict(action='control',key=d['key'],control='start'))
 cmd('session',dict(action='control',control='volume',value=.3))
 arow=rows['Unsaved A.pd'];local=lambda key,a,b='':c.command(workspace+'/pane/'+str(key),a,b if isinstance(b,str) else json.dumps(b))
 controls=json.loads(local(arow['key'],'controls'));toggle=next(v for v in controls if v.get('label')=='RUN');local(arow['key'],'interact',dict(id=toggle['id'],action='value',value=1))
 cmd('split-view',dict(active=9000000));cmd('source-update',cmd('source')+'#X text 10 480 My custom arrangement mixer;\n');cmd('session',dict(action='activate',id=arow['id']));time.sleep(.3)
 before=json.loads(cmd('arrangement'));archive=Path('target')/('arrangement-roundtrip-'+uuid.uuid4().hex[:8]+'.pdarr.zip');cmd('arrangement',dict(action='save',path=str(archive.resolve())))
 with zipfile.ZipFile(archive) as z:
  assert z.testzip() is None;assert len([n for n in z.namelist() if n.endswith('audio/drums/hit.wav')])==1
  saved=json.loads(z.read('arrangement/arrangement.json'));assert all('context' not in f for f in saved['folders'])
 root.rename(root.with_name(root.name+'-unavailable'))
 try:cmd('arrangement',dict(action='open',path=str(archive.resolve())))
 except RuntimeError:pass
 else:raise AssertionError('Unsaved replacement was not refused')
 cmd('arrangement',dict(action='open',path=str(archive.resolve()),replace=True))
 deadline=time.monotonic()+25
 while time.monotonic()<deadline:
  after=json.loads(cmd('arrangement'))
  if after['master_muted']==before['master_muted']:break
  time.sleep(.1)
 else:raise AssertionError('Arrangement restoration remained muted')
 def docs(a):return sorted((d['name'],d['source'],d['dirty']) for p in a['panes'] for d in p['documents'])
 Path('target/arrangement-before-test.json').write_text(json.dumps(before,indent=2));Path('target/arrangement-after-test.json').write_text(json.dumps(after,indent=2))
 assert docs(before)==docs(after),[(name,source) for name,source,dirty in docs(before) if (name,source,dirty) not in docs(after)]
 assert sorted((p['key'],p['selected'],p['gain'],p['muted']) for p in before['panes'])==sorted((p['key'],p['selected'],p['gain'],p['muted']) for p in after['panes'])
 assert after['master_volume']==before['master_volume'];assert len(after['panes'])==4
 assert sorted((p['key'],p['running']) for p in before['panes'])==sorted((p['key'],p['running']) for p in after['panes'])
 assert after['layout']==before['layout'];assert after['active']==before['active']
 values=[]
 for _ in range(8):values.append(next(v['value'] for v in json.loads(local(arow['key'],'controls')) if v.get('index')==11));time.sleep(.15)
 assert len(set(values))>1,values
 for pane in after['panes']:
  if pane['selected']:
   errors=[v for v in json.loads(local(pane['key'],'console')) if 'error:' in v or "couldn't create" in v];assert not errors,errors
 levels=json.loads(local(arow['key'],'levels'));assert any(v>-85 for v in levels[2:6]),levels
 # Reopen a second time to verify old hosts, ports and document entities are released.
 cmd('arrangement',dict(action='open',path=str(archive.resolve()),replace=True));time.sleep(.5)
 assert len(json.loads(cmd('session'))['documents'])==5
 print(json.dumps(dict(passed=True,archive=str(archive),documents=5,panes=4,pitch_values=values,levels=levels)))
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--url',required=True);p.add_argument('--workspace',default='editor');a=p.parse_args();exercise(a.url,a.workspace)
