"""Precompress static files and record exact deployed WASM provenance."""
from pathlib import Path
import gzip, hashlib, json

root=Path(__file__).resolve().parent.parent
dist=root/'dist'
assets=[]
for path in sorted([*(dist/'web').rglob('*'),dist/'library/assets.bin',dist/'library/manifest.json']):
    if path.suffix not in ('.js','.wasm','.bin','.json'):
        continue
    data=path.read_bytes()
    compressed=gzip.compress(data,compresslevel=9,mtime=0)
    path.with_name(path.name+'.gz').write_bytes(compressed)
    if path.suffix=='.wasm':
        record={'file':path.relative_to(dist).as_posix(),'bytes':len(data),'gzipBytes':len(compressed),'sha256':hashlib.sha256(data).hexdigest()}
        assets.append(record)
        print(f'{record["file"]}: {len(data):,} bytes; gzip {len(compressed):,} bytes')
info={'pureData':json.loads((dist/'web/engine/provenance.json').read_text()),'ui':{'framework':'GPUI Kit 0.13.0','profile':'release + wasm-opt -Oz','npm':False},'assets':assets}
library=json.loads((dist/'library/manifest.json').read_text())
info['musicLibrary']={'examples':len(library['examples']),'supportAssets':len(library['files']),'revision':library['revision'],'license':library['license'],'packSha256':hashlib.sha256((dist/'library/assets.bin').read_bytes()).hexdigest()}
(dist/'build-info.json').write_text(json.dumps(info,indent=2))
