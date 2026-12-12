import {spawnSync} from 'node:child_process';
import {readFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
import createEngine from '../web/engine/pd-engine.js';
import {LiveEngine} from '../web/live-engine.js';
const fixture=spawnSync('cargo',['run','--offline','--quiet','--example','library-fixtures','--','--editor-demo'],{cwd:new URL('..',import.meta.url),encoding:'utf8',maxBuffer:8*1024*1024});
assert.equal(fixture.status,0,fixture.stderr);const doc=JSON.parse(fixture.stdout);
const module=await WebAssembly.compile(await readFile(new URL('../web/engine/pd-engine.wasm',import.meta.url)));
const engine=await createEngine({instantiateWasm(imports,ready){const instance=new WebAssembly.Instance(module,imports);ready(instance,module);return instance.exports;}});
assert.equal(engine._gpui_pd_init(48000),0);engine.FS.mkdir('/patches');
const live=new LiveEngine(engine);assert.deepEqual(live.load(doc).errors,[]);
const bang=engine.cwrap('libpd_bang','number',['string']),float=engine.cwrap('libpd_float','number',['string','number']);
function render(){let energy=0;for(let b=0;b<80;b++){const p=engine._gpui_pd_render()>>2;for(const v of engine.HEAPF32.subarray(p,p+128)){assert.ok(Number.isFinite(v));energy+=v*v;}}return energy;}
let previous;
for(let shape=0;shape<6;shape++){
  if(shape)bang('__gpui_in_3');assert.ok(render()>0,'demo must play without manually enabling gate');
  let samples;live.readArrays(message=>{samples=[...message.samples];});
  assert.equal(samples.length,256);assert.ok(samples.some(v=>Math.abs(v)>0.5));
  if(previous)assert.notDeepEqual(samples,previous,'trigger must change plotted waveform');previous=samples;
}
float('__gpui_in_4',0);assert.equal(render(),0,'gate mutes');
console.log('PASS: actual WASM demo plays immediately, trigger changes all five waveform plots, gate mutes');
