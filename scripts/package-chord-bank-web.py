"""Assemble a local static Chord Bank prototype from built UI and keyboard engine."""
from pathlib import Path
import argparse, hashlib, json, shutil

root=Path(__file__).resolve().parent.parent
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--project',type=Path,default=root.parent/'gpui-pd-chord-bank')
p.add_argument('--output',type=Path,default=root/'target/chord-bank-web')
a=p.parse_args();site=a.output.resolve();project=a.project.resolve()
(site/'web').mkdir(parents=True,exist_ok=True);(site/'library').mkdir(exist_ok=True)
assert (site/'web/engine/pd-engine.wasm').is_file(), 'Build --else-keyboard engine into this site first'
assert (site/'web/wasm/gpui_pd_bg.wasm').is_file(), 'Build and bind the GPUI WASM UI first'
for name in ['group.js','arrangement.js','patch-folder.js','editor-host.js','session-host.js','engine-module-cache.js','startup.js','download-status.js','canvas-pan.js','mcp-bridge.js','fullscreen.js','user-pointer.js','screenshot.js','help-audition.js','pd-worklet.js','music-library.js']:
    shutil.copyfile(root/'web'/name,site/'web'/name)
shutil.copyfile(root/'crates/pd-runtime/web/live-engine.js',site/'web/live-engine.js')
shutil.copytree(root/'public/licenses',site/'licenses',dirs_exist_ok=True)
pack=bytearray();files=[]
for path,data in [('chord-bank/01-chord-bank.pd',(project/'patch/01-chord-bank.pd').read_bytes()),('chord-bank/pad.pd',(project/'patch/pad.pd').read_bytes()),('extra/rev3~.pd',(root/'crates/pd-engine-sys/vendor/pure-data/extra/rev3~.pd').read_bytes())]:
    files.append(dict(path='/pd/'+path,offset=len(pack),length=len(data),sha256=hashlib.sha256(data).hexdigest()));pack.extend(data)
example=dict(id='chord-bank/main',title='Chord Bank',category='Chord Bank',path='chord-bank/01-chord-bank.pd',description='',startup=[])
(site/'library/assets.bin').write_bytes(pack)
(site/'library/manifest.json').write_text(json.dumps(dict(files=files,examples=[example]),indent=2),encoding='utf-8')
(site/'index.html').write_text('''<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Chord Bank</title>
<style>html,body{margin:0;width:100%;height:100%;overflow:hidden;background:white}canvas{display:block;width:100%;height:100%}#boot{position:absolute;z-index:10;padding:16px;font:14px system-ui;white-space:pre-wrap}#enable-audio{position:fixed;right:12px;top:8px;z-index:20;padding:8px 14px;border:1px solid #ccc;border-radius:7px;background:white;cursor:pointer}</style></head>
<body><div id="boot">Loading Chord Bank...</div><button id="enable-audio" disabled>Loading...</button><script type="module" src="./web/main.js"></script></body></html>''',encoding='utf-8')
(site/'web/main.js').write_text('''import {attachEditor,openEditorExample} from './editor-host.js';
const boot=document.getElementById('boot'), enable=document.getElementById('enable-audio');
try{
  const url=new URL(location.href);url.searchParams.set('example','01-chord-bank.pd');history.replaceState(history.state,'',url);
  const wasm=await import('./wasm/gpui_pd.js');await wasm.default();attachEditor(wasm);wasm.run();
  const deadline=performance.now()+20000;
  while(true){try{wasm.editor_command('chrome',JSON.stringify({menu_visible:false,sidebar_visible:false}));break;}catch(error){if(performance.now()>deadline)throw error;await new Promise(r=>setTimeout(r,30));}}
  await openEditorExample('chord-bank/main');
  globalThis.chordBank={wasm,command:(name,arg='')=>wasm.editor_command(name,arg)};
  boot.remove();enable.textContent='Play / enable sound';enable.disabled=false;
  enable.onclick=()=>{pd.start();const toggle=JSON.parse(wasm.editor_command('controls','')).find(c=>c.path.length===0&&c.text.startsWith('tgl '));wasm.editor_command('interact',JSON.stringify({id:toggle.id,action:'value',value:1}));enable.remove();};
  setInterval(()=>{const levels=pdHost.levels();document.documentElement.dataset.pdRunning=String(levels[0]);document.documentElement.dataset.pdPeak=String(Math.max(Number(document.documentElement.dataset.pdPeak??-100),levels[4],levels[5]));document.documentElement.dataset.pdConsoleErrors=String(JSON.parse(wasm.editor_command('console','')).filter(line=>line.includes('error:')||line.includes("couldn't create")).length);},250);
}catch(error){boot.textContent=`Chord Bank failed: ${error.stack??error}`;enable.textContent='Reload to retry';enable.disabled=false;enable.onclick=()=>location.reload();}
''',encoding='utf-8')
(site/'.nojekyll').touch()
for source,destination in [(project/'web/index.html',site/'index.html'),(project/'web/main.js',site/'web/main.js')]:
    if source.is_file():shutil.copyfile(source,destination)
print('Static local site:',site)
print('Patch pack bytes:',len(pack))
