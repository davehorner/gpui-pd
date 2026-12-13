// Exercise the real keyboard-enabled WASM engine without npm dependencies.
import {readFile} from 'node:fs/promises';
import {pathToFileURL} from 'node:url';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';
const site=resolve(process.argv[2]??'target/chord-bank-web');
const createEngine=(await import(pathToFileURL(`${site}/web/engine/pd-engine.js`))).default;
const module=await WebAssembly.compile(await readFile(`${site}/web/engine/pd-engine.wasm`));
let prints='';
const e=await createEngine({instantiateWasm(imports,ready){const i=new WebAssembly.Instance(module,imports);ready(i,module);return i.exports;},onPdPrint:text=>prints+=text});
const wrap=(n,r,args)=>e.cwrap(n,r,args);assert.equal(wrap('gpui_pd_init','number',['number'])(48000),0);prints='';
const manifest=JSON.parse(await readFile(`${site}/library/manifest.json`));const pack=await readFile(`${site}/library/assets.bin`);
for(const f of manifest.files){e.FS.mkdirTree(f.path.slice(0,f.path.lastIndexOf('/')));e.FS.writeFile(f.path,pack.subarray(f.offset,f.offset+f.length));}
wrap('libpd_add_to_search_path',null,['string'])('/pd/extra');
let source=e.FS.readFile('/pd/chord-bank/01-chord-bank.pd',{encoding:'utf8'});
// Test-only startup: the original root toggle is node 0, root has 43 nodes.
source+='\n#X obj 10 10 loadbang;\n#X msg 10 40 1;\n#X connect 43 0 44 0;\n#X connect 44 0 0 0;\n';
e.FS.writeFile('/pd/chord-bank/main.pd',source);assert.equal(wrap('gpui_pd_open_at','number',['string'])('/pd/chord-bank'),64);
assert.equal(wrap('gpui_pd_register','number',['number','number','number'])(1,0,4),0);assert.equal(wrap('gpui_pd_bridge','number',['number','number'])(1,65),0);
const pointer=e._malloc(128*4);let sum=[0,0],maxNotes=0,released=false;
for(let block=0;block<2250;block++){
  const output=e._gpui_pd_render();for(let i=0;i<128;i++){const v=e.HEAPF32[(output>>2)+i];assert(Number.isFinite(v));sum[i%2]+=v*v;}
  assert.equal(wrap('gpui_pd_array_read','number',['number','number','number'])(1,pointer,128),0);
  const notes=Array.from(e.HEAPF32.subarray(pointer>>2,(pointer>>2)+128)).filter(v=>v!==0).length;maxNotes=Math.max(maxNotes,notes);if(block>1550&&notes===0)released=true;
}
e._free(pointer);assert(sum[0]>0.01&&sum[1]>0.01,`silent audio ${sum}`);assert(maxNotes>=3,`missing chord highlights ${maxNotes}`);assert(released,'note-off states did not clear');assert(!prints.includes('error:')&&!prints.includes("couldn't create"),prints);
for(let reload=0;reload<3;reload++){
  assert.equal(wrap('gpui_pd_open_at','number',['string'])('/pd/chord-bank'),64);
  for(let block=0;block<80;block++)e._gpui_pd_render();
}
assert.equal(wrap('gpui_pd_register','number',['number','number','number'])(2,0,37),0);
assert.equal(wrap('gpui_pd_bridge','number',['number','number'])(2,1),0);
wrap('libpd_start_message','number',['number'])(1);wrap('libpd_add_symbol',null,['string'])('test.wav');
wrap('libpd_finish_message','number',['string','string'])('__gpui_in_2','open');
assert(prints.includes('recording is not enabled in this browser prototype'),prints);
console.log(JSON.stringify({pass:true,stereoEnergy:sum,maxSimultaneousKeys:maxNotes,noteOffCleared:released,reloads:3,recording:'explicitly unavailable; safely rejected'}));
