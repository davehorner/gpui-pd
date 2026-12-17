"""Stage the real browser host/worklet and upstream fixtures, without npm."""
from pathlib import Path
import shutil,subprocess
root=Path(__file__).resolve().parent.parent;out=root/'target/upstream-browser-audit';out.mkdir(parents=True,exist_ok=True)
fixtures=subprocess.check_output(['cargo','run','--quiet','--example','library-fixtures'],cwd=root)
(out/'fixtures.json').write_bytes(fixtures)
for name in ['group.js','arrangement.js','patch-folder.js','editor-host.js','session-host.js','engine-module-cache.js','startup.js','download-status.js','canvas-pan.js','mcp-bridge.js','screenshot.js','help-audition.js','music-library.js','pd-worklet.js','live-engine.js']:
    target=out/'web'/name;target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(root/'web'/name,target)
shutil.copytree(root/'web/engine',out/'web/engine',dirs_exist_ok=True)
shutil.copytree(root/'crates/pd-runtime/web',out/'crates/pd-runtime/web',dirs_exist_ok=True)
shutil.copytree(root/'public/library',out/'library',dirs_exist_ok=True)
shutil.copyfile(root/'scripts/upstream-browser-audit.mjs',out/'audit.js')
(out/'index.html').write_text('''<!doctype html><meta charset="utf-8"><title>Upstream Pd playback verification</title>
<style>body{background:#101c2c;color:#e4efff;font:16px system-ui;margin:30px}button{font:inherit;padding:12px}pre{white-space:pre-wrap}progress{width:220px}label{display:block}</style>
<h1>Upstream Pd playback verification</h1><button id="run">Run all examples</button>
<p id="status">Ready. Uses real AudioContext, AudioWorklet, Pd WASM and bundled assets.</p>
<label>L <progress id="left" max="100"></progress></label><label>R <progress id="right" max="100"></progress></label>
<pre id="results"></pre><script type="module" src="audit.js"></script>''',encoding='utf-8')
print(out)
