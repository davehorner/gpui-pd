"""Live MCP regression: independent document narration, references, per-channel and global Stop."""
import argparse,json,time
from pathlib import Path
from importlib.machinery import SourceFileLoader
Client=SourceFileLoader('document_speech_mcp',str(Path(__file__).with_name('test-mcp.py'))).load_module().Client

def exercise(url,workspace,create=False,leave=False,output=None):
 c=Client(url);cmd=lambda a,v='':c.command(workspace,a,v if isinstance(v,str) else json.dumps(v))
 assistant=json.loads(cmd('assistant'));assert not (assistant.get('chat') or {}).get('running'), 'Assistant is editing user documents; wait before testing'
 before=json.loads(cmd('split-view'));was_enabled=assistant.get('speech',{}).get('enabled',True)
 if create and len([p for p in before['panes'] if p['name'].startswith('Voice test ')])==2:
  panes=[p for p in before['panes'] if p['name'].startswith('Voice test ')]
 elif create:
  for name in ['A','B']:cmd('documents',dict(action='open',name=f'Voice test {name}.pd',source=f'#N canvas 0 0 600 400 12;\n#X obj 90 90 bng;\n#X text 90 150 Document {name} narration;\n',dirty=False))
  session=json.loads(cmd('session'));a=next(d for d in session['documents'] if d['name'].startswith('Voice test A.pd'));cmd('session',dict(action='activate',id=a['id']));
  session=json.loads(cmd('session'));rows=[d for d in session['documents'] if d['name'].startswith('Voice test ')]
  a=next(d for d in rows if d['name'].startswith('Voice test A.pd'))
  b=next(d for d in rows if d['name'].startswith('Voice test B.pd') and d['key']!=a['key'])
  view=json.loads(cmd('split-view'));tags={p['key']:p['id'] for p in view['panes']}
  cmd('split-view',dict(ids=[tags.get(a['key'],a['id']),tags.get(b['key'],b['id'])]))
  time.sleep(2)
  panes=[a,b]
 else:panes=json.loads(cmd('split-view'))['panes'][:2]
 assert len(panes)==2,dict(panes=panes,session=json.loads(cmd('session')),view=json.loads(cmd('split-view')))
 keys=[p['key'] for p in panes];local=lambda key,a,v='':json.loads(cmd('document-command',dict(document=key,action=a,argument=v if isinstance(v,str) else json.dumps(v))))
 texts=['The first document is speaking with its own independent voice. Its blue pointer and yellow highlights stay on this object while the other document explains its own patch. This narration belongs only to the first document and it does not block the second voice.', 'The second document is speaking at the same time in a different voice. Its pointer and highlights belong to this document. Stopping the first voice must leave this second voice running, until the global Stop button cancels all narration and movement together.']
 try:
  cmd('speech',dict(enabled=True));cmd('dock',dict(open=False))
  for key,text in zip(keys,texts):
   patch=local(key,'current');index=next((i for i,n in enumerate(patch['nodes']) if n['kind']=='obj'),0);node=patch['nodes'][index]
   local(key,'agent-pointer',dict(x=node['x']+5,y=node['y']+5));local(key,'agent-reference',dict(objects=[index]));local(key,'narrate',text)
  deadline=time.monotonic()+35
  while time.monotonic()<deadline:
   voices=[local(k,'speech') for k in keys]
   if any(v.get('error') for v in voices):raise AssertionError(voices)
   if all(v.get('phase')=='playing' for v in voices):break
   time.sleep(.1)
  else:raise AssertionError(('Concurrent playback did not start',voices))
  assert len({v['channel'] for v in voices})==2;assert voices[0]['profile']!=voices[1]['profile']
  for key in keys:
   assert local(key,'agent-pointer','state')['active'];assert local(key,'agent-reference')['objects'];assert local(key,'tour-comment')['visible']
  print(json.dumps({'simultaneous_playback':True,'voices':[{k:v.get(k) for k in ['channel','voice','profile','phase','backend']} for v in voices]}),flush=True)
  if output:Path(output).write_text(json.dumps({'workspace':workspace,'voices':voices,'simultaneous_playback':True},indent=2))
  if leave:return keys
  local(keys[0],'speech',dict(action='stop'));assert not local(keys[0],'speech')['speaking'];assert local(keys[1],'speech')['speaking'],'Stopping one voice affected another'
  cmd('assistant-stop');assert all(not local(k,'speech')['speaking'] for k in keys);assert all(not local(k,'agent-pointer','state')['active'] for k in keys);assert all(not local(k,'agent-reference')['objects'] for k in keys)
  # Cancel while synthesis is pending; it must not play after Stop.
  for key,text in zip(keys,texts):local(key,'narrate',text)
  cmd('assistant-stop');time.sleep(.5);assert all(not local(k,'speech')['speaking'] for k in keys)
  print('Per-document Stop, global Stop, pointer/highlight cleanup, and pending-synthesis cancellation passed.',flush=True)
 finally:
  if not leave:
   cmd('speech',dict(action='stop-all'));cmd('speech',dict(enabled=was_enabled))
 return keys
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--url',required=True);p.add_argument('--workspace',default='editor');p.add_argument('--create-documents',action='store_true');p.add_argument('--leave-speaking',action='store_true');p.add_argument('--output');a=p.parse_args();exercise(a.url,a.workspace,a.create_documents,a.leave_speaking,a.output)

