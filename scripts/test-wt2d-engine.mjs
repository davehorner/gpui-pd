import assert from 'node:assert/strict';
import {readFile,readdir} from 'node:fs/promises';
import {resolve,join,relative} from 'node:path';
import {pathToFileURL} from 'node:url';
import {LiveEngine} from '../crates/pd-runtime/web/live-engine.js';
const dir=resolve(process.argv[2]??'web/engine');
const {default:create}=await import(pathToFileURL(join(dir,'pd-engine.js')));
const module=await WebAssembly.compile(await readFile(join(dir,'pd-engine.wasm')));let logs=[];
const e=await create({instantiateWasm(imports,ready){const i=new WebAssembly.Instance(module,imports);ready(i,module);return i.exports;},print:()=>{},printErr:()=>{},onPdPrint:s=>logs.push(s)});
assert.equal(e._gpui_pd_init(48000),0);const live=new LiveEngine(e);live.mount([]);
const open=e.cwrap('gpui_pd_open_at','number',['string']);
function render(blocks=100){let peak=0;for(let b=0;b<blocks;b++){let p=e._gpui_pd_render()>>2;for(let s of e.HEAPF32.subarray(p,p+128)){assert(Number.isFinite(s));peak=Math.max(peak,Math.abs(s));}}return peak;}
function clean(){let errors=logs.join('').split('\n').filter(s=>/couldn't create|error:/.test(s));assert.deepEqual(errors,[]);}
// Exercise real sfload + wavetable decoding and Hz/MIDI two-dimensional oscillators.
const wave=Buffer.alloc(44+6*256*2);wave.write('RIFF');wave.writeUInt32LE(wave.length-8,4);wave.write('WAVEfmt ',8);wave.writeUInt32LE(16,16);wave.writeUInt16LE(1,20);wave.writeUInt16LE(1,22);wave.writeUInt32LE(48000,24);wave.writeUInt32LE(96000,28);wave.writeUInt16LE(2,32);wave.writeUInt16LE(16,34);wave.write('data',36);wave.writeUInt32LE(wave.length-44,40);for(let f=0;f<6;f++)for(let i=0;i<256;i++)wave.writeInt16LE(Math.round(Math.sin(i/256*Math.PI*2)*(f+1)*3000),44+(f*256+i)*2);
live.mount([{path:'/pd/wt2d/wave.wav',bytes:wave}]);
for(let name of ['wt2d~ -n 3 2 wave 440','wt2d~ -midi -n 3 2 wave 69']){
 logs=[];e.FS.writeFile('/pd/wt2d/main.pd',`#N canvas 0 0 500 300 12;#X obj 0 0 array define wave 1;#X obj 0 30 loadbang;#X msg 0 60 load wave.wav;#X obj 0 90 sfload wave;#X obj 0 120 print loaded;#X obj 200 20 ${name};#X obj 200 60 dac~;#X connect 1 0 2 0;#X connect 2 0 3 0;#X connect 3 0 4 0;#X connect 5 0 6 0;`);
 assert.equal(open('/pd/wt2d'),64);let peak=render();clean();assert(peak>.05);assert(logs.join('').includes('loaded: 1536 48000 1 32'));console.log(JSON.stringify({name,peak}));
}

logs=[];
const text='slider2d 166 166 0 1 1 0 1 211 211 211 0 0 0 1 1 0 0 0 empty empty';
live.load({directory:'/pd/slider-test',source:`#N canvas 0 0 400 300 12;#X obj 20 20 ${text};#X obj 20 220 print xy;#X connect 0 0 1 0;`,nodes:[{id:1,parent:0,index:0,kind:'obj',text,x:20,y:20,flags:65,fragment:`#X obj 20 20 ${text};`},{id:2,parent:0,index:1,kind:'obj',text:'print xy',x:20,y:220,flags:0,fragment:'#X obj 20 220 print xy;'}],wires:[{from:1,to:2,outlet:0,inlet:0}],canvases:[{id:0,extra:[]}],restore_arrays:false});
const start=e.cwrap('libpd_start_message','number',['number']),add=e.cwrap('libpd_add_float',null,['number']),finish=e.cwrap('libpd_finish_message','number',['string','string']);
start(3);for(let v of [0,83,41.5])add(v);finish('__gpui_in_1','_gpui_pointer');
assert(logs.join('').includes('xy: 0.5 0.75'));
let state;live.readArrays(m=>{if(m.key==='1')state=[...m.samples];});
assert.deepEqual(state,[0.5,0.25,1,1,0xd3d3d3,0]);clean();
console.log('PASS sfload WAV decoding, Hz/MIDI 2D wavetable audio, slider input and live crosshair feedback');

logs=[];
const circle='else/circle 200 -1 1 -1 1 1 229 227 225 229 227 225 102 110 111 1 1 0 0 0 empty empty 1';
live.load({directory:'/pd/circle-test',source:`#N canvas 0 0 400 300 12;#X obj 20 20 ${circle};#X obj 20 240 print circle-xy;#X connect 0 0 1 0;`,nodes:[{id:1,parent:0,index:0,kind:'obj',text:circle,x:20,y:20,flags:65,fragment:`#X obj 20 20 ${circle};`},{id:2,parent:0,index:1,kind:'obj',text:'print circle-xy',x:20,y:240,flags:0,fragment:'#X obj 20 240 print circle-xy;'}],wires:[{from:1,to:2,outlet:0,inlet:0}],canvases:[{id:0,extra:[]}],restore_arrays:false});
start(3);for(let v of [0,200,200])add(v);finish('__gpui_in_1','_gpui_pointer');
live.readArrays(m=>{if(m.key==='1')state=[...m.samples];});assert.equal(state.length,9);assert(Math.abs(state[0]-.8535534)<1e-5);assert(Math.abs(state[1]-.8535534)<1e-5);
start(1);add(2);finish('__gpui_in_1','mode');live.readArrays(m=>{if(m.key==='1')state=[...m.samples];});assert.equal(state[6],2);clean();
live.load({directory:'/pd/empty',source:'#N canvas 0 0 400 300 12;',nodes:[],wires:[],canvases:[{id:0,extra:[]}],restore_arrays:false});clean();
console.log('PASS circle clipping, display modes, live state and safe document switching');
