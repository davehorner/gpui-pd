"""Conservative static file references and abstraction closure, never opening user paths."""
from pathlib import Path
import re
import json
from functools import lru_cache

@lru_cache(maxsize=None)
def canonical(path):
    return path.resolve()

@lru_cache(maxsize=None)
def exists(path):
    return path.is_file()

RESOLUTIONS={}

@lru_cache(maxsize=None)
def packaged(root):
    paths=set()
    manifest=root/'public/library/manifest.json'
    if manifest.exists():
        for f in json.loads(manifest.read_text(encoding='utf-8'))['files']:
            paths.add(canonical(root/'upstream/pure-data'/f['path'].removeprefix('/pd/')))
    provenance=root/'patches/extensions/provenance.json'
    if provenance.exists():
        for f in json.loads(provenance.read_text(encoding='utf-8'))['files']:
            paths.add(canonical(root/'patches/extensions'/f['path']))
    for lib in ('else','cyclone'):
        folder=root/'crates/pd-engine-sys/vendor'/lib
        if (folder/'manifest.json').exists():
            for f in json.loads((folder/'manifest.json').read_text(encoding='utf-8'))['files']:
                if f['path'].endswith('.pd'):paths.add(canonical(folder/f['path']))
    return paths

EXTENSIONS = {'.pd':'patch', '.wav':'audio', '.wave':'audio', '.aif':'audio', '.aiff':'audio',
              '.mp3':'audio', '.flac':'audio', '.ogg':'audio', '.opus':'audio', '.m4a':'audio',
              '.mid':'midi', '.midi':'midi', '.txt':'text', '.csv':'text', '.json':'data',
              '.sf2':'soundfont', '.sfz':'soundfont', '.png':'image', '.gif':'image',
              '.jpg':'image', '.jpeg':'image', '.svg':'image', '.mp4':'video', '.mov':'video'}

def scan(path, root, records):
    root=canonical(root)
    # Match the host's mounted asset search roots and reviewed native abstractions.
    bases=[root/'patches/extensions/else/Documentation/Extra-files',
           root/'patches/extensions/else/Documentation/Extra-files/audio',
           root/'patches/extensions/cyclone/documentation/extra_files']
    bases += [root/'upstream/pure-data'/p for p in ('extra','doc/3.audio.examples','doc/7.stuff/synth')]
    bases += [root/'crates/pd-engine-sys/vendor/else/Classes/Abstractions',
              root/'crates/pd-engine-sys/vendor/cyclone/abstractions']
    found={}; visited=set(); dialogs=[]; truncated=False
    def display(p):
        return canonical(p).relative_to(root).as_posix()
    def resolve(name, source, declared):
        if re.search(r'\$[0-9]',name):return 'dynamic',None
        if '://' in name:return 'remote',None
        # Host-specific absolute names are not probed on the scanning machine.
        if Path(name).is_absolute() or re.match(r'^[A-Za-z]:',name):return 'external',None
        cache_key=(name,source.parent,tuple(declared),root)
        if cache_key in RESOLUTIONS:return RESOLUTIONS[cache_key]
        names=[name]
        if name.startswith(('else/','cyclone/')):names.append(name.split('/',1)[1])
        for base in [source.parent,*declared,*bases]:
            for value in names:
                candidate=canonical(base/value)
                if candidate.is_relative_to(root) and exists(candidate):
                    result=('bundled' if candidate in packaged(root) else 'not_bundled',candidate)
                    RESOLUTIONS[cache_key]=result
                    return result
        RESOLUTIONS[cache_key]=('missing',None)
        return 'missing',None
    def add(name,usage,source,declared,depth):
        nonlocal truncated
        name=re.sub(r'\\([\s,;$])',r'\1',name).strip('"')
        status,resolved=resolve(name,source,declared)
        if usage=='write':status='output'
        key=(usage,display(resolved) if resolved else name)
        row=found.setdefault(key,{'reference':name,'kind':EXTENSIONS.get(Path(name).suffix.lower(),'file'),
                                  'usage':usage,'status':status,'resolved':display(resolved) if resolved else None,
                                  'direct':depth==0,'via':[]})
        row['direct'] |= depth==0
        via=display(source)
        if via not in row['via']:row['via'].append(via)
        if resolved and resolved.suffix=='.pd' and usage!='write':
            if depth<24:visit(resolved,depth+1)
            else:truncated=True
    def visit(source,depth):
        if source in visited:return
        visited.add(source)
        parsed=[];declared=[]
        for record in records(source.read_text(encoding='utf-8',errors='replace')):
            a=re.findall(r'(?:\\.|[^\s])+',record)
            if len(a)<2 or a[0]!='#X':continue
            if a[1]=='declare':payload=a[2:]
            elif a[1]=='obj' and len(a)>4 and a[4]=='declare':payload=a[5:]
            else:payload=[]
            for i,t in enumerate(payload[:-1]):
                if t in ('-path','-stdpath') and '$' not in payload[i+1]:
                    declared.append(source.parent/payload[i+1])
            if a[1] in ('obj','msg') and len(a)>4:parsed.append((a[1],a[4:]))
        for kind,a in parsed:
            if kind=='obj':
                cls=a[0]
                bare=cls.split('/')[-1]
                if bare in ('openpanel','savepanel'):
                    dialogs.append({'source':display(source),'kind':bare})
                status,p=resolve(cls+'.pd',source,declared)
                if p and p!=source:add(cls+'.pd','abstraction',source,declared,depth)
                if bare=='clone':
                    for token in a[1:]:
                        if not token.startswith('-') and not re.fullmatch(r'[\d.+-]+',token):
                            add(token if token.endswith('.pd') else token+'.pd','abstraction',source,declared,depth);break
            usage='write' if kind=='msg' and a[0] in ('write','writeagain','save','writeaiff','writewave') else 'read'
            tokens=a[1:] if kind=='obj' else a
            literals=[t for t in tokens if Path(t.strip('"')).suffix.lower() in EXTENSIONS]
            for token in literals:add(token,usage,source,declared,depth)
            if kind=='msg' and a[0] in ('open','read','write','save') and not literals:
                operand=next((t for t in a[1:] if not t.startswith('-') and t not in ('\\,','\\;')),None)
                if operand and not re.fullmatch(r'[\d.+-]+',operand):add(operand,usage,source,declared,depth)
                elif a[0]=='open':dialogs.append({'source':display(source),'kind':'open-message'})
    visit(path.resolve(),0)
    files=sorted(found.values(),key=lambda f:(f['usage'],f['resolved'] or f['reference']))
    # Unique read/abstraction files; repeated references and write destinations are separate evidence.
    inputs={f['resolved'] or f['reference']:f for f in files if f['usage']!='write' and f['status'] not in ('dynamic','remote')}
    return {'scope':'Static executable-record references and resolved abstraction closure; conditional/unused references may be included. Dynamic paths and dialogs are not resolved.',
            'file_count':len(inputs), 'direct_file_count':len({f['resolved'] or f['reference'] for f in files if f['direct'] and f['usage']!='write' and f['status'] not in ('dynamic','remote')}),
            'missing_file_count':sum(f['status']=='missing' for f in inputs.values()),
            'unbundled_file_count':sum(f['status']=='not_bundled' for f in inputs.values()),
            'dynamic_reference_count':sum(f['status']=='dynamic' for f in files),
            'output_file_count':sum(f['usage']=='write' for f in files),
            'dialog_count':len(dialogs),'closure_truncated':truncated,'files':files,'dialogs':dialogs}
