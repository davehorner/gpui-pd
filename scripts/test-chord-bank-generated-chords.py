import importlib.util,json,time,re
from pathlib import Path
s=importlib.util.spec_from_file_location('m','scripts/test-mcp.py');m=importlib.util.module_from_spec(s);s.loader.exec_module(m)
c=m.Client(json.loads(Path('R:/w/gpui-pd-chord-bank/.mcp-runtime.json').read_text())['url'])
cmd=lambda a,b='':c.command('patch-app',a,b if isinstance(b,str) else json.dumps(b))
seen=set();samples=[]
for i in range(12):
 controls=json.loads(cmd('controls'));transport=next(n for n in controls if not n['path'] and n['text'].startswith('tgl '));playing=i%2
 cmd('interact',{'id':transport['id'],'action':'value','value':playing})
 button=next(n for n in controls if n['text'].startswith('bng ') and 'automation' in n['text'])
 cmd('interact',{'id':button['id'],'action':'bang'});time.sleep(.3)
 text=next(n['text'] for n in json.loads(cmd('current'))['nodes'] if n['text'].startswith('list store ') and ' - ' in n['text'])
 tokens=text.removeprefix('list store ').split();assert len(tokens)==16,text
 chords=tokens[::2];assert tokens[1::2]==['-']*8
 assert len({t.split('(')[0] for t in chords})==8,chords
 assert all(re.fullmatch(r'[A-G][#b]?(?:maj7|maj9|maj11|maj13|7|9|11|13|m|m7|m9|m11|aug|dim|sus2|sus4)\(-?[12]\)',t) for t in chords),chords
 assert any('(-' in t for t in chords) and any('(-' not in t for t in chords)
 assert text not in seen;seen.add(text)
 current=next(n for n in json.loads(cmd('controls')) if not n['path'] and n['text'].startswith('tgl '));assert current['value']==playing
 if i<2:samples.append(' '.join(chords))
assert Path('R:/w/gpui-pd-chord-bank/patch/01-chord-bank.pd').read_bytes()==Path('target/user-chords-check.pd').read_bytes()
print(json.dumps({'pass':True,'unique_progressions':len(seen),'samples':samples,'transport_preserved':True,'original_unchanged':True}))