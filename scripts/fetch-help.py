"""Fetch pinned pd-help packs on a developer machine; all help by default."""
from pathlib import Path
import argparse,hashlib,json,os,urllib.request,zipfile,io
ROOT=Path(__file__).resolve().parent.parent
PROFILES={'default':('vanilla','else','cyclone'),'help-none':()}
LIMIT=64*1024*1024

def fetch(profile,destination,pin=None,offline=False):
    pin=pin or json.loads((ROOT/'help-release.json').read_text())
    selected=PROFILES[profile];destination=Path(destination);destination.mkdir(parents=True,exist_ok=True)
    if selected:
        record=pin['catalog'];cached=destination/'catalog.json'
        data=cached.read_bytes() if cached.exists() else None
        if data is not None and hashlib.sha256(data).hexdigest()!=record['sha256']:data=None
        if data is None:
            if offline:raise RuntimeError('Pinned catalog is not cached')
            with urllib.request.urlopen(urllib.request.Request(record['url'],headers={'User-Agent':'gpui-pd help loader'}),timeout=45) as response:data=response.read(record['bytes']+1)
            if len(data)!=record['bytes'] or hashlib.sha256(data).hexdigest()!=record['sha256']:raise RuntimeError('Catalog hash mismatch')
            cached.write_bytes(data)
    examples=[];files=[];pack=bytearray();metadata=dict(schema_version=1,entries=[],search={});seen={}
    for library in selected:
        item=pin['packs'][library];cache=destination/'packs'/(item['sha256']+'.zip');cache.parent.mkdir(exist_ok=True)
        data=cache.read_bytes() if cache.exists() else None
        if data is not None and hashlib.sha256(data).hexdigest()!=item['sha256']:raise RuntimeError('Cached help pack hash mismatch: '+library)
        if data is None:
            if offline:raise RuntimeError('Help pack not cached: '+library)
            request=urllib.request.Request(item['url'],headers={'User-Agent':'gpui-pd help loader'})
            with urllib.request.urlopen(request,timeout=45) as response:data=response.read(item['bytes']+1)
            if len(data)!=item['bytes'] or hashlib.sha256(data).hexdigest()!=item['sha256']:raise RuntimeError('Downloaded help pack hash mismatch: '+library)
            temp=cache.with_suffix('.tmp');temp.write_bytes(data);os.replace(temp,cache)
        if len(data)!=item['bytes']:raise RuntimeError('Help pack size mismatch: '+library)
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            if sum(f.file_size for f in archive.infolist())>LIMIT:raise RuntimeError('Help pack exceeds extraction limit')
            for name in archive.namelist():
                p=Path(name)
                if p.is_absolute() or '..' in p.parts or '\\' in name or ':' in name:raise RuntimeError('Unsafe help asset path')
            manifest=json.loads(archive.read('manifest.json'))
            if manifest['library']!=library or manifest['version']!=pin['version']:raise RuntimeError('Help manifest mismatch')
            examples+=manifest['examples'];evidence=json.loads(archive.read('metadata.json'))
            metadata['entries']+=evidence['entries'];metadata['search'].update(evidence['search'])
            for item in manifest['files']:
                content=archive.read('assets/'+item['path'])
                if len(content)!=item['bytes'] or hashlib.sha256(content).hexdigest()!=item['sha256']:raise RuntimeError('Help asset hash mismatch')
                path='/pd/'+item['path']
                if path in seen:
                    if seen[path]!=item['sha256']:raise RuntimeError('Conflicting help companion')
                    continue
                seen[path]=item['sha256'];files.append(dict(path=path,offset=len(pack),length=len(content),sha256=item['sha256']));pack.extend(content)
                if len(pack)>LIMIT:raise RuntimeError('Combined help exceeds limit')
                output=destination/'files'/item['path'];output.parent.mkdir(parents=True,exist_ok=True);output.write_bytes(content)
            for name in archive.namelist():
                if name.startswith('licenses/'):
                    output=destination/name;output.parent.mkdir(exist_ok=True);output.write_bytes(archive.read(name))
    if len({e['id'] for e in examples})!=len(examples):raise RuntimeError('Duplicate help ids')
    (destination/'manifest.json').write_text(json.dumps(dict(schema_version=1,version=pin['version'],profile=profile,examples=examples,files=files),indent=2))
    (destination/'assets.bin').write_bytes(pack)
    (destination/'metadata.json').write_text(json.dumps(metadata,ensure_ascii=True,separators=(',',':')))
    return destination
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--profile',choices=PROFILES,default='default');p.add_argument('--destination',type=Path,default=ROOT/'target/pd-help');p.add_argument('--offline',action='store_true');a=p.parse_args()
    output=fetch(a.profile,a.destination,offline=a.offline);m=json.loads((output/'manifest.json').read_text());print(f"{output}: {len(m['examples'])} help patches; {len(m['files'])} companion files")
