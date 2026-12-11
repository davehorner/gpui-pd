import {readFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
import createEngine from '../web/engine/pd-engine.js';
import {LiveEngine} from '../web/live-engine.js';
const module=await WebAssembly.compile(await readFile(new URL('../web/engine/pd-engine.wasm',import.meta.url)));
async function instance(){
  const feedback=[];
  const e=await createEngine({instantiateWasm(imports,ready){const i=new WebAssembly.Instance(module,imports);ready(i,module);return i.exports;},onPdPrint:console.log,onPdFloat:(name,value)=>feedback.push([name,value])});
  assert.equal(e._gpui_pd_init(48000),0);e.FS.mkdir('/patches');return {e,live:new LiveEngine(e),feedback};
}
function node(id,text,kind='obj',parent=0,index=id-1){return {id,text,kind,parent,index,x:20,y:id*30,flags:kind==='array'?2:kind==='floatatom'?1:0,data:null,fragment:`#X ${kind} ${kind==='array'?'':`20 ${id*30} `}${text};\n`};}
const wire=(from,to,outlet=0,inlet=0)=>({from,to,outlet,inlet});
const base={source:`#N canvas 0 0 800 600 12;
#X obj 20 30 osc~ 237;
#X obj 20 60 *~ 0.05;
#X obj 20 90 dac~;
#X obj 20 120 f 0;
#X obj 20 150 + 1;
#X obj 20 180 r tick;
#X obj 20 210 s count;
#X connect 0 0 1 0;
#X connect 1 0 2 0;
#X connect 1 0 2 1;
#X connect 5 0 3 0;
#X connect 3 0 4 0;
#X connect 4 0 3 1;
#X connect 3 0 6 0;
`,nodes:[node(1,'osc~ 237'),node(2,'*~ 0.05'),node(3,'dac~'),node(4,'f 0'),node(5,'+ 1'),node(6,'r tick'),node(7,'s count')],wires:[wire(1,2),wire(2,3),wire(2,3,0,1),wire(6,4),wire(4,5),wire(5,4,0,1),wire(4,7)],canvases:[{id:0,extra:[]}],restore_arrays:false,replace_document:false};
const a=await instance(),b=await instance();a.live.load(structuredClone(base));b.live.load(structuredClone(base));
const address=id=>a.e._gpui_pd_object_address(id),osc=address(1),counter=address(4),dollar=a.e._gpui_pd_dollarzero();
const compare=()=>{const ap=a.e._gpui_pd_render()>>2,bp=b.e._gpui_pd_render()>>2;assert.deepEqual([...a.e.HEAPF32.slice(ap,ap+128)],[...b.e.HEAPF32.slice(bp,bp+128)],'Unchanged oscillator phase must survive live edits');};
for(let i=0;i<11;i++)compare();
const bang=a.e.cwrap('libpd_bang','number',['string']);const binding=a.live.api.bind('count');
for(let i=0;i<5;i++)bang('tick');assert.deepEqual(a.feedback.at(-1),['count',4]);
let doc=structuredClone(base);doc.nodes.push(node(8,'live comment','text'));a.live.sync(doc);compare();
assert.equal(address(1),osc);assert.equal(address(4),counter);assert.equal(a.e._gpui_pd_dollarzero(),dollar);
bang('tick');assert.deepEqual(a.feedback.at(-1),['count',5]);
doc=structuredClone(doc);doc.nodes[0].x=180;doc.nodes[7].text='changed';doc.nodes[7].fragment='#X text 20 240 changed;\n';a.live.sync(doc);compare();
doc=structuredClone(doc);doc.nodes=doc.nodes.filter(n=>n.id!==8);a.live.sync(doc);compare();
// New nested canvases are built incrementally, without reopening their parent.
doc=structuredClone(doc);const sub=node(9,'pd live','restore');sub.fragment='#N canvas 0 0 400 300 live 0;\n#X restore 200 200 pd live;\n';
doc.nodes.push(sub,node(10,'inlet','obj',9,0),node(11,'+ 2','obj',9,1),node(12,'outlet','obj',9,2),node(13,'0 0 0 0 - - - 0','floatatom',0,8));
doc.wires.push(wire(10,11),wire(11,12),wire(9,13));doc.canvases.push({id:9,extra:[]});a.live.sync(doc);compare();
const subAddress=address(9);doc=structuredClone(doc);doc.nodes.find(n=>n.id===9).text='pd renamed';a.live.sync(doc);assert.equal(address(9),subAddress);compare();
const sendFloat=a.e.cwrap('libpd_float','number',['string','number']);
sendFloat('__gpui_in_13',37);assert.deepEqual(a.feedback.at(-1),['__gpui_out_13',37]);
// Live array creation, resize, rename and undo data restoration use direct IDs.
doc=structuredClone(doc);const array=node(14,'live_array 4 float 3','array',9,3);array.data=[0.25,-0.25,0.75,-0.75];array.fragment='#X array live_array 4 float 3;\n#A 0 0.25 -0.25 0.75 -0.75;\n';doc.nodes.splice(doc.nodes.findIndex(n=>n.id===13),0,array);a.live.sync(doc);
let samples; a.live.readArrays(message=>samples=[...message.samples]);assert.deepEqual(samples,array.data);
const startMessage=a.e.cwrap('libpd_start_message','number',['number']);
const addFloat=a.e.cwrap('libpd_add_float',null,['number']);
const finishList=a.e.cwrap('libpd_finish_list','number',['string']);
startMessage(2);addFloat(1);addFloat(0.5);finishList('__gpui_array_14');
a.live.readArrays(message=>samples=[...message.samples]);assert.equal(samples[1],0.5);
const arrayAddress=address(14);doc=structuredClone(doc);doc.nodes.find(n=>n.id===14).text='renamed_array 8 float 3';a.live.sync(doc);assert.equal(a.live.api.arraySize(14),8);assert.equal(address(14),arrayAddress);compare();
doc=structuredClone(doc);doc.restore_arrays=true;doc.nodes.find(n=>n.id===14).data=[1,2,3,4,5,6,7,8];a.live.sync(doc);a.live.readArrays(message=>samples=[...message.samples]);assert.deepEqual(samples,[1,2,3,4,5,6,7,8]);doc.restore_arrays=false;
// Rewire and delete inside a subpatch; stale control IDs disappear safely.
doc=structuredClone(doc);doc.wires=doc.wires.filter(w=>w.from!==11&&w.to!==11);doc.wires.push(wire(10,12));doc.nodes=doc.nodes.filter(n=>n.id!==11);a.live.sync(doc);assert.equal(address(11),0);compare();
doc=structuredClone(doc);doc.nodes=doc.nodes.filter(n=>n.id!==9&&n.parent!==9);doc.wires=doc.wires.filter(w=>![9,10,12,14].includes(w.from)&&![9,10,12,14].includes(w.to));doc.canvases=doc.canvases.filter(c=>c.id!==9);a.live.sync(doc);assert.equal(address(9),0);compare();
doc=structuredClone(doc);doc.wires.push(wire(1,3,99,0));assert.equal(a.live.sync(doc).errors.length,1);compare();assert.equal(address(1),osc);assert.equal(address(4),counter);bang('tick');assert.deepEqual(a.feedback.at(-1),['count',6]);a.e._libpd_unbind(binding);
// Pasting a selected oscillator/multiplier group creates new objects and only
// its internal cord. Moving/cutting/undoing that group leaves the original DSP.
doc=structuredClone(doc);doc.wires=doc.wires.filter(w=>w.outlet!==99);
const copied=doc.nodes.filter(n=>[1,2].includes(n.id)).map(n=>({...structuredClone(n),id:n.id+20,x:n.x+10,y:n.y+10,index:doc.nodes.length+n.id-1}));
doc.nodes.push(...copied);doc.wires.push(wire(21,22));
const pasted=structuredClone(doc);a.live.sync(doc);compare();
assert.notEqual(address(21),osc);assert.equal(address(1),osc);
doc=structuredClone(doc);for(const n of doc.nodes)if([21,22].includes(n.id)){n.x+=10;n.y+=10;}a.live.sync(doc);compare();
doc=structuredClone(doc);doc.nodes=doc.nodes.filter(n=>![21,22].includes(n.id));doc.wires=doc.wires.filter(w=>w.from!==21);a.live.sync(doc);compare();
a.live.sync(pasted);compare();assert.equal(address(1),osc);assert.equal(address(4),counter);
console.log('PASS: live create/delete/move/replace/rewire, nested canvases, stable widget IDs, arrays/undo, group paste/cut/undo, counter state, identical oscillator PCM and unchanged root identity');

