"""Validate the static editor artifact and its project-Pages URL layout."""
from pathlib import Path
from html.parser import HTMLParser
from urllib.parse import urljoin,urlparse
import argparse,hashlib,json
p=argparse.ArgumentParser();p.add_argument('--directory',default='dist');args=p.parse_args()
root=Path(args.directory).resolve()
class Scripts(HTMLParser):
    sources=[]
    def handle_starttag(self,tag,attrs):
        if tag=='script' and dict(attrs).get('src'):self.sources.append(dict(attrs)['src'])
page=Scripts();page.feed((root/'index.html').read_text(encoding='utf-8'))
assert page.sources,'No entry script'
for source in page.sources:
    parsed=urlparse(source)
    assert not parsed.scheme and not parsed.netloc and not source.startswith('/'),f'Entry must work under /gpui-pd/: {source}'
    url=urljoin('https://example.github.io/gpui-pd/',source)
    assert urlparse(url).path.startswith('/gpui-pd/')
    assert (root/parsed.path).is_file(),f'Missing entry script: {source}'
for name in ['web/group.js','web/arrangement.js','web/patch-folder.js','web/wasm/gpui_pd.js','web/wasm/gpui_pd_bg.wasm','web/engine/pd-engine.js','web/engine/pd-engine.wasm','web/editor-host.js','web/canvas-pan.js','web/help-library.js','web/mcp-bridge.js','web/screenshot.js','web/fullscreen.js','web/user-pointer.js','web/pd-worklet.js','web/live-engine.js','web/music-library.js','library/manifest.json','library/assets.bin','licenses/Pure-Data-BSD.txt','licenses/Ooura-FFT.txt']:
    assert (root/name).is_file(),f'Missing site asset: {name}'
for name in ['web/wasm/gpui_pd_bg.wasm','web/engine/pd-engine.wasm']:
    assert (root/name).read_bytes()[:4]==b'\0asm',f'Invalid WASM: {name}'
assert (root/'web/startup.js').is_file(),'Missing workspace readiness helper'
assert (root/'web/download-status.js').is_file(),'Missing download status helper'
info=json.loads((root/'build-info.json').read_text())
for asset in info['assets']:
    data=(root/asset['file']).read_bytes()
    assert len(data)==asset['bytes'] and hashlib.sha256(data).hexdigest()==asset['sha256']
manifest=json.loads((root/'library/manifest.json').read_text(encoding='utf-8'))
pack=(root/'library/assets.bin').read_bytes()
assert sum(not any(example['id'].startswith(prefix) for prefix in ('pd-help-','else-help-','cyclone-help-')) for example in manifest['examples'])==17
assert not any('/doc/5.reference/' in asset['path'] or '/extensions/' in asset['path'] or asset['path'].endswith('-help.pd') for asset in manifest['files'])
help_source=json.loads((root/'help-source.json').read_text(encoding='utf-8-sig'))
assert help_source['enabled'] is True, 'Official Pages selects all runtime help'
assert not (root/'help').exists() and not (root/'patches/extensions').exists(), 'Downstream site must not stage help files'
assert help_source['release']['catalog']['sha256']
assert set(help_source['release']['packs'])=={'vanilla','else','cyclone'}
for asset in manifest['files']:
    data=pack[asset['offset']:asset['offset']+asset['length']]
    assert len(data)==asset['length'] and hashlib.sha256(data).hexdigest()==asset['sha256'],asset['path']
print(f'PASS standalone Pages artifact: project-relative entry, two valid WASM modules, {len(manifest["examples"])} core entries (help is downloaded at runtime), {len(manifest["files"])} verified companions, and notices')
