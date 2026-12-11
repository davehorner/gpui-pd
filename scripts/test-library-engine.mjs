import {spawnSync} from 'node:child_process';
import {readFile} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
import createEngine from '../web/engine/pd-engine.js';
import {LiveEngine} from '../web/live-engine.js';
import {startupMessages} from '../web/music-library.js';
const result=spawnSync('cargo',['run','--quiet','--example','library-fixtures'],{cwd:new URL('..',import.meta.url),encoding:'utf8',maxBuffer:32*1024*1024});
if(result.status!==0)throw new Error(result.stderr||result.error||'Library fixtures failed');
const fixtures=JSON.parse(result.stdout),manifest=JSON.parse(await readFile(new URL('../public/library/manifest.json',import.meta.url),'utf8'));
const assets=new Uint8Array(await readFile(new URL('../public/library/assets.bin',import.meta.url)));
const files=manifest.files.map(file=>({...file,bytes:assets.subarray(file.offset,file.offset+file.length)}));
for(const file of files)assert.equal(createHash('sha256').update(file.bytes).digest('hex'),file.sha256,'Unmodified upstream asset checksum');
const module=await WebAssembly.compile(await readFile(new URL('../web/engine/pd-engine.wasm',import.meta.url)));
for(const {example,document,directory} of fixtures){
  const prints=[];
  const engine=await createEngine({instantiateWasm(imports,ready){const i=new WebAssembly.Instance(module,imports);ready(i,module);return i.exports;},onPdPrint:text=>prints.push(text)});
  assert.equal(engine._gpui_pd_init(48000),0);engine.FS.mkdir('/patches');const live=new LiveEngine(engine);live.mount(files);
  document.directory=directory;const loaded=live.load(document);assert.deepEqual(loaded.errors,[],example.id);
  const level=engine._gpui_pd_music_level(0.55);if(!example.path.startsWith('music/'))assert.ok(level>0,`${example.id}: upstream output~ volume control missing`);
  const bang=engine.cwrap('libpd_bang','number',['string']),float=engine.cwrap('libpd_float','number',['string','number']);
  for(const message of startupMessages(example,document)){if(message.selector==='bang')bang(message.receiver);else float(message.receiver,message.values[0]);}
  let peak=0,energy=0;
  for(let block=0;block<1500;block++){const ptr=engine._gpui_pd_render()>>2;for(let i=0;i<128;i++){const sample=engine.HEAPF32[ptr+i];assert.ok(Number.isFinite(sample),`${example.id}: invalid audio`);peak=Math.max(peak,Math.abs(sample));energy+=sample*sample;}}
  assert.ok(peak>0.00001,`${example.id}: silence (peak=${peak}); ${prints.join('')}`);
  assert.ok(peak<2,`${example.id}: unexpected output level ${peak}`);
  assert.ok(!/couldn't create|can't load|read failed|no such file/i.test(prints.join('')),`${example.id}: missing dependency: ${prints.join('')}`);
  const root=engine._gpui_pd_dollarzero();const addresses=document.nodes.map(n=>[n.id,engine._gpui_pd_object_address(n.id)]);
  const edited=structuredClone(document);const id=Math.max(...edited.nodes.map(n=>n.id))+1;
  edited.nodes.push({id,parent:0,index:edited.nodes.filter(n=>n.parent===0).length,kind:'text',text:'live music edit',x:20,y:20,fragment:'#X text 20 20 live music edit;\n',flags:0,data:null});
  assert.deepEqual(live.sync(edited).errors,[]);assert.deepEqual(live.sync(document).errors,[]);
  assert.equal(engine._gpui_pd_dollarzero(),root);for(const[id,address]of addresses)assert.equal(engine._gpui_pd_object_address(id),address);
  console.log(`PASS: ${example.title}: actual upstream audio, assets/abstractions, live editing; peak=${peak.toFixed(4)}, rms=${Math.sqrt(energy/(1500*128)).toFixed(4)}`);
}
