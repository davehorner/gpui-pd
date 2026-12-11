"""Embed Pd songs and equivalent MIDI timelines directly in e_midi.

Pd synthesizes the instruments; e_midi owns scheduling, parts, bars and sessions.
Only project-created arrangements are included, not upstream instructional demos.
"""
from pathlib import Path
import hashlib,json,shutil,struct
root=Path(__file__).resolve().parent.parent
emidi=root/'vendor/1-visible-dave/vendor/e-midi/e_midi'
integration=emidi/'pd'
source=emidi/'puredata';output=source
output.mkdir(parents=True,exist_ok=True)
catalog=json.loads((integration/'examples.json').read_text(encoding='utf-8'))
for example in catalog:example['source']='Source: e_midi embedded song catalog / editable Pd arrangement'
info=json.loads((source/'arrangements.json').read_text(encoding='utf-8'))
for file in ['bachata.json','salsa.json']:info.append(json.loads((source/file).read_text(encoding='utf-8')))

def vlq(n):
    result=[n&127];n>>=7
    while n:result.append((n&127)|128);n>>=7
    return bytes(result[::-1])

def track(events):
    events.sort(key=lambda e:(e[0],e[1]))
    previous=0;data=bytearray()
    for tick,_,event in events:data.extend(vlq(tick-previous)+event);previous=tick
    data.extend(b'\0\xff\x2f\0')
    return b'MTrk'+struct.pack('>I',len(data))+data

entries=[]
for example in catalog:
    meta=next(m for m in info if example['id'] in (m['id'],m['id']+'-rock'))
    stem=Path(example['path']).stem;score=source/(meta['id']+'-score.txt')
    tempo=round(60000000/meta['bpm']);ppq=960
    tick=lambda ms:round(ms*1000/tempo*ppq)
    control=[(0,0,b'\xff\x51\x03'+tempo.to_bytes(3,'big')),(0,1,b'\xff\x58\x04\x04\x02\x18\x08')]
    labels=['Lead','Rhythm','Bass','Kick','Snare','Hi-hat','Crash']
    if meta.get('style')=='bachata':labels=['Requinto','Segunda','Bass','Low bongo','High bongo','Guira','Slap']
    if meta.get('style')=='salsa':labels=['Brass','Piano','Bass','Congas','Timbales','Cowbell','Clave']
    tracks=[];now=0.
    for line in score.read_text(encoding='utf-8').splitlines():
        delta,part,key,velocity,duration=map(float,line.rstrip(';').split());now+=delta
        tracks.append((now,int(part),int(key),int(velocity),max(30.,duration)))
    chunks=[track(control)]
    for channel,label in enumerate(labels):
        name=label.encode();events=[(0,0,b'\xff\x03'+vlq(len(name))+name)]
        for ms,part,key,velocity,duration in tracks:
            if part==channel:
                events.append((tick(ms),2,bytes([0x90|channel,key,velocity])))
                events.append((max(tick(ms)+1,tick(ms+duration)),1,bytes([0x80|channel,key,0])))
        chunks.append(track(events))
    filename=stem+'-timeline.mid'
    (output/filename).write_bytes(b'MThd'+struct.pack('>IHHH',6,1,len(chunks),ppq)+b''.join(chunks))
    entries.append({'id':example['id'],'title':example['title'],'patch':stem+'.pd','timeline':filename,'parts':labels,'durationSeconds':meta['durationSeconds']})

for file in sorted(source.rglob('*')):
    if file.is_file():
        target=file
        if file.suffix=='.pd' and file.name.startswith(('rock-','bachata-','salsa-')):
            # Host-owned transport needs a panic/reset inlet on each instrument.
            lines=file.read_text(encoding='utf-8').splitlines();objects=[line for line in lines if line.startswith(('#X obj ','#X msg ','#X text ','#X floatatom '))]
            envelopes=[i for i,line in enumerate(objects) if line.endswith(' vline~;')]
            if envelopes and 'r pd-runtime-clear;' not in file.read_text(encoding='utf-8'):
                n=len(objects)
                lines += [f'#X obj 20 690 r pd-runtime-clear;',f'#X msg 240 690 0 5;',f'#X connect {n} 0 {n+1} 0;']
                lines += [f'#X connect {n+1} 0 {i} 0;' for i in envelopes]
                target.write_text('\n'.join(lines)+'\n',encoding='utf-8')
manifest={'songs':entries,'files':[]}
digest=hashlib.sha256()
for file in sorted(p for p in output.rglob('*') if p.is_file() and p.name!='manifest.json'):
    relative=file.relative_to(output).as_posix();data=file.read_bytes();digest.update(relative.encode()+b'\0'+data)
    manifest['files'].append({'name':relative,'sha256':hashlib.sha256(data).hexdigest()})
manifest['assetHash']=digest.hexdigest()
(output/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf-8')
def quoted(s):return json.dumps(s,ensure_ascii=False)
rust='''//! Embedded e_midi songs; not part of the core editor.
pub use pd_runtime::catalog::{Song,Asset};
pub const EDITOR_EXAMPLES:&str=include_str!("../../pd/editor/examples.json");
pub const EDITOR_MANIFEST:&str=include_str!("../../pd/editor/manifest.json");
pub const EDITOR_ASSETS:&[u8]=include_bytes!("../../pd/editor/assets.bin");
pub const ASSET_HASH:&str = '''+quoted(manifest['assetHash'])+''';
pub static SONGS:&[Song] = &[\n'''
for e in entries:
    rust+='    Song{id:'+quoted(e['id'])+',title:'+quoted(e['title'])+',patch:'+quoted(e['patch'])+',timeline:include_bytes!("../../puredata/'+e['timeline']+'"),duration_seconds:'+str(float(e['durationSeconds']))+'},\n'
rust+='];\npub static ASSETS:&[Asset] = &[\n'
for file in sorted(p for p in output.rglob('*') if p.is_file()):
    name=file.relative_to(output).as_posix();rust+='    Asset{name:'+quoted(name)+',bytes:include_bytes!("../../puredata/'+name+'")},\n'
rust+='];\n'
(emidi/'src/pd').mkdir(exist_ok=True)
(emidi/'src/pd/songs.rs').write_text(rust,encoding='utf-8')
editor=integration/'editor';editor.mkdir(exist_ok=True)
(editor/'examples.json').write_text(json.dumps(catalog,indent=2)+'\n')
editor_files=[];editor_bytes=bytearray()
for file in sorted(p for p in source.rglob('*') if p.is_file() and not p.name.endswith('-timeline.mid') and p.name!='manifest.json'):
    name=file.relative_to(source).as_posix();data=file.read_bytes()
    editor_files.append({'path':'/pd/music/'+name,'offset':len(editor_bytes),'length':len(data)})
    editor_bytes.extend(data)
(editor/'manifest.json').write_text(json.dumps({'examples':catalog,'files':editor_files},indent=2)+'\n')
(editor/'assets.bin').write_bytes(editor_bytes)
print(f'Packaged {len(entries)} Pd songs with equivalent seven-part MIDI timelines')
