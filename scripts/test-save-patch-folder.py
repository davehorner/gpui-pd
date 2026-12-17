"""Live desktop Save Patch Folder regression. Run against an isolated test editor."""
import argparse,json,time,uuid,wave,math,struct,tempfile
from pathlib import Path
from importlib.machinery import SourceFileLoader
Client=SourceFileLoader('folder_mcp',str(Path(__file__).with_name('test-mcp.py'))).load_module().Client

def create_fixture():
 root=Path(tempfile.mkdtemp(prefix='pd-folder-fixture-'));(root/'voices').mkdir();(root/'audio/drums').mkdir(parents=True);(root/'presets').mkdir()
 (root/'main.pd').write_text('#N canvas 0 0 500 400 12;\n#X obj 20 20 voices/voice;\n#X obj 20 70 *~ 0.01;\n#X obj 20 120 dac~;\n#X obj 250 20 array define sample;\n#X obj 250 70 loadbang;\n#X msg 250 120 read -resize audio/drums/hit.wav sample;\n#X obj 250 170 soundfiler;\n#X connect 0 0 1 0;\n#X connect 1 0 2 0;\n#X connect 1 0 2 1;\n#X connect 4 0 5 0;\n#X connect 5 0 6 0;\n')
 (root/'voices/voice.pd').write_text('#N canvas 0 0 200 200 12;\n#X obj 10 10 osc~ 440;\n#X obj 10 60 outlet~;\n#X connect 0 0 1 0;\n')
 (root/'onload.js').write_text('console.log("Preserved companion");');(root/'tour.assist.json').write_text('{"version":1,"events":[]}');(root/'presets/chords.txt').write_text('Cmaj7 Dm7 G7;')
 with wave.open(str(root/'audio/drums/hit.wav'),'wb') as w:
  w.setnchannels(1);w.setsampwidth(2);w.setframerate(48000);w.writeframes(b''.join(struct.pack('<h',int(12000*math.sin(i*.1))) for i in range(480)))
 return root

def exercise(url,fixture,workspace='editor'):
 c=Client(url);root=Path(fixture).resolve();out=root.parent/('patch-folder-export-'+uuid.uuid4().hex[:10])
 def cmd(action,value=''):return c.command(workspace,action,value if isinstance(value,str) else json.dumps(value))
 def open_patch(directory,source):return json.loads(cmd('documents',dict(action='open',name='main.pd',source=source,context=str(directory),dirty=False)))['active']
 def audible():
  deadline=time.monotonic()+8
  while time.monotonic()<deadline:
   levels=json.loads(cmd('levels'))
   if levels and any(v>-85 for v in levels[2:6]):return levels
   time.sleep(.1)
  raise AssertionError(('Reopened patch did not play',cmd('console')))
 original=(root/'main.pd').read_text();tabs=[]
 try:
  tabs.append(open_patch(root,original));cmd('start');audible()
  cmd('edit-object',dict(index=1,text='*~ 0.02'));live=cmd('source')
  cmd('save-patch-folder',dict(destination=str(out)))
  expected={p.relative_to(root).as_posix():p.read_bytes() for p in root.rglob('*') if p.is_file()};expected['main.pd']=live.encode()
  actual={p.relative_to(out).as_posix():p.read_bytes() for p in out.rglob('*') if p.is_file()}
  assert actual==expected,(actual.keys(),expected.keys());assert (root/'main.pd').read_text()==original
  try:cmd('save-patch-folder',dict(destination=str(out)))
  except RuntimeError:pass
  else:raise AssertionError('Existing folder must not be overwritten')
  cmd('stop');tabs.append(open_patch(out,live));cmd('start');levels=audible()
  errors=[line for line in json.loads(cmd('console')) if 'error:' in line.lower() or "couldn't create" in line]
  assert not errors,errors
  print(json.dumps(dict(passed=True,destination=str(out),files=len(actual),reopened_levels=levels)))
 finally:
  cmd('stop')
  for tab in reversed(tabs):cmd('documents',dict(action='close',id=tab,discard_changes=True))
 return out
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--url',required=True);p.add_argument('--workspace',default='editor');p.add_argument('--fixture',type=Path);a=p.parse_args();exercise(a.url,a.fixture or create_fixture(),a.workspace)
