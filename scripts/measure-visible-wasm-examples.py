"""Same-source optimized Visible Dave comparison: ten versus seventeen examples.
Always restore the full catalog and rebuild its distribution before returning.
"""
import gzip,json,subprocess
from pathlib import Path
root=Path(__file__).resolve().parent.parent
catalog=root/'patches/library.json';original=catalog.read_bytes()
out=root/'target/visible-wasm-example-sizes.json'
def measure():
    dist=root/'vendor/1-visible-dave/dist/web'
    files=[p for p in dist.rglob('*') if p.is_file() and 'builds' not in p.relative_to(dist).parts]
    main=next(dist.glob('brain-viewer-*_bg.wasm'))
    sizes=lambda p:{'bytes':p.stat().st_size,'gzipBytes':len(gzip.compress(p.read_bytes(),mtime=0))}
    return {'examples':len(json.loads(catalog.read_bytes())),'mainWasm':sizes(main),'engine':sizes(dist/'pd-editor/web/engine/pd-engine.wasm'),'libraryPack':sizes(dist/'pd-editor/library/assets.bin'),'logicalSite':{'bytes':sum(p.stat().st_size for p in files),'gzipBytes':sum(len(gzip.compress(p.read_bytes(),mtime=0)) for p in files)}}
def build():subprocess.run(['powershell','-NoProfile','-File',str(root/'scripts/build-visible-web.ps1')],cwd=root,check=True)
results={'seventeen':measure()}
try:
    catalog.write_text(json.dumps(json.loads(original)[:10],indent=2)+'\n',encoding='utf-8')
    build();results['ten']=measure()
finally:
    catalog.write_bytes(original);build()
results['seventeen']=measure()
results['added']={key:{size:results['seventeen'][key][size]-results['ten'][key][size] for size in ['bytes','gzipBytes']} for key in ['mainWasm','engine','libraryPack','logicalSite']}
out.write_text(json.dumps(results,indent=2)+'\n',encoding='utf-8')
print(json.dumps(results,indent=2),flush=True)
