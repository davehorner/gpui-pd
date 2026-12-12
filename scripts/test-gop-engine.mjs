import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import createEngine from '../web/engine/pd-engine.js';
import {LiveEngine} from '../crates/pd-runtime/web/live-engine.js';
const module=await WebAssembly.compile(await readFile(new URL('../web/engine/pd-engine.wasm',import.meta.url)));
const feedback=[];const engine=await createEngine({instantiateWasm(imports,ready){const i=new WebAssembly.Instance(module,imports);ready(i,module);return i.exports;},onPdFloat:(key,value)=>feedback.push([key,value])});
assert.equal(engine._gpui_pd_init(48000),0);engine.FS.mkdir('/patches');
for(const name of ['preset.pd','numset.pd','preset1.txt','output~.pd','runtime-view.pd'])engine.FS.writeFile(`/patches/${name}`,await readFile(new URL(`../crates/pd-runtime/tests/fixtures/synth/${name}`,import.meta.url)));
const nodes=['preset preset1 x','numset amp x'].map((text,index)=>({id:index+1,parent:0,index,kind:'obj',text,x:20,y:20+index*80,flags:0,data:null,fragment:`#X obj 20 ${20+index*80} ${text};\n`}));
const doc={source:'#N canvas 0 0 500 400 12;'+nodes.map(n=>n.fragment).join('')+'#A saved 100;',nodes,wires:[],canvases:[{id:0,extra:[]}],replace_document:false,restore_arrays:false};
const live=new LiveEngine(engine);assert.deepEqual(live.load(doc).errors,[]);
assert.equal(live.gops.length,2);const controls=live.gops.flatMap(v=>v.controls);
const id=needle=>controls.find(c=>c.source.includes(needle)).id;
const number=id('floatatom'),store=id(' store '),recall=id(' recall ');
const bang=engine.cwrap('libpd_bang','number',['string']),float=engine.cwrap('libpd_float','number',['string','number']);
const receiver=id=>`__gpui_in_${id}`;
float(receiver(number),31.5);bang(receiver(store));
assert.match(engine.FS.readFile('/patches/preset1.txt',{encoding:'utf8'}),/31\.5/);
float(receiver(number),17);feedback.length=0;bang(receiver(recall));
assert.ok(feedback.some(([key,value])=>key===`__gpui_out_${number}`&&value===31.5));
assert.deepEqual(live.sync(doc).errors,[]);assert.equal(live.gops.length,2);
assert.equal(live.document.source,doc.source,'runtime controls must not alter saved source');
console.log('PASS: actual WASM GOP controls store preset file, recall number feedback, survive live sync, and preserve source');

const outputNodes=['osc~ 220','output~'].map((text,index)=>({...nodes[index],text,fragment:`#X obj 20 ${20+index*80} ${text};\n`}));
const output={...doc,source:'#N canvas 0 0 500 400 12;'+outputNodes.map(n=>n.fragment).join('')+'#X connect 0 0 1 0;',nodes:outputNodes,wires:[{from:1,to:2,outlet:0,inlet:0}]};
live.load(output);engine._gpui_pd_music_level(0.55);
function energy(){let value=0;for(let block=0;block<128;block++){const p=engine._gpui_pd_render()>>2;for(const sample of engine.HEAPF32.subarray(p,p+128))value+=sample*sample;}return value;}
energy();const before=energy();live.refreshGops();const after=energy();assert.ok(before>0.1&&after/before>0.95&&after/before<1.05,`${before} -> ${after}`);
const data=new TextEncoder().encode('before');live.mount([{path:'/pd/preset1.txt',bytes:data,sha256:'f'.repeat(64)}]);engine.FS.writeFile('/pd/preset1.txt','after');let saved;live.changedCompanions(message=>saved=message);assert.equal(saved.text,'after');assert.equal(saved.sha256,'f'.repeat(64));saved=null;live.changedCompanions(message=>saved=message);assert.equal(saved,null);
const outputControls=live.gops.flatMap(view=>view.controls);
const volume=outputControls.find(c=>c.source.includes(' hsl '));const mute=outputControls.find(c=>c.source.includes(' tgl '));assert.ok(volume&&mute,JSON.stringify(outputControls));
assert.ok(feedback.some(([key,value])=>key===`__gpui_out_${volume.id}`&&Math.abs(value-0.55)<0.0001),'slider must show the live level rather than its saved zero position');
float(receiver(volume.id),0.2);energy();const quiet=energy();float(receiver(volume.id),0.8);live.api.gopValues();const numberId=outputControls.find(c=>c.source.includes("floatatom")).id;assert.ok(feedback.some(([key,value])=>key===`__gpui_out_${numberId}`&&Math.abs(value-0.8**4)<0.0001));energy();const loud=energy();assert.ok(loud>quiet*10,`${quiet} -> ${loud}`);
float(receiver(mute.id),1);energy();assert.ok(energy()<0.000001);float(receiver(mute.id),0);energy();assert.ok(energy()>0.1);
console.log('PASS: observing GOP output fields preserves audio; volume changes PCM, mute silences PCM, and unmute restores it; changed companions are reported for storage');

const source='#N canvas 0 0 600 500 12;#X obj 20 20 runtime-view;#N canvas 0 0 200 200 panel 0;#X obj 10 10 tgl 20 0 empty empty test 25 10 0 12 #ffffff #000000 #000000 0 1;#X coords 0 -1 1 1 100 70 1 0 0;#X restore 250 20 pd panel;';
const graphDoc={...doc,source,nodes:[
{id:1,parent:0,index:0,kind:'obj',text:'runtime-view',x:20,y:20,fragment:'#X obj 20 20 runtime-view;',flags:0},
{id:2,parent:0,index:1,kind:'restore',text:'pd panel',x:250,y:20,fragment:'#N canvas 0 0 200 200 panel 0;#X coords 0 -1 1 1 100 70 1 0 0;#X restore 250 20 pd panel;',flags:0},
{id:3,parent:2,index:0,kind:'obj',text:'tgl 20 0 empty empty test 25 10 0 12 #ffffff #000000 #000000 0 1',x:10,y:10,fragment:'#X obj 10 10 tgl 20 0 empty empty test 25 10 0 12 #ffffff #000000 #000000 0 1;',flags:1}
],wires:[],canvases:[{id:0,extra:[]},{id:2,extra:['#X coords 0 -1 1 1 100 70 1 0 0']}]};
live.load(graphDoc);
assert.ok(live.gops.some(v=>!v.abstraction&&v.controls.some(c=>c.source.includes(' tgl '))));
const abstraction=live.gops.find(v=>v.abstraction);const array=abstraction.controls.find(c=>c.flags&2).id;
const view=live.openView(1);assert.equal(view.nodes.length,3);assert.equal(view.wires.length,1);assert.ok(view.nodes.every(c=>!c.source.includes('__gpui_')));
const nested=live.openView(view.nodes.find(c=>c.source.startsWith('#N canvas')).id);assert.equal(nested.nodes.filter(c=>c.flags&2).length,1);
const listStart=engine.cwrap('libpd_start_message','number',['number']),addFloat=engine.cwrap('libpd_add_float',null,['number']),finishList=engine.cwrap('libpd_finish_list','number',['string']);
listStart(2);addFloat(2);addFloat(0.75);finishList(`__gpui_array_${array}`);
let samples;live.readArrays(message=>{if(message.key===String(array))samples=message.samples;});assert.equal(samples[2],0.75);
const toggle=view.nodes.find(c=>c.source.includes(' tgl ')).id;feedback.length=0;float(receiver(toggle),1);assert.ok(feedback.some(([key,value])=>key===`__gpui_out_${toggle}`&&value===1));
assert.equal(live.document.source,source);
console.log('PASS: actual WASM abstraction/subpatch views preserve live controls, nested arrays, source, and array edits');

// Edit one live abstraction instance, preserving its sibling's oscillator phase.
engine.FS.writeFile('/patches/voice.pd','#N canvas 0 0 300 250 12;#X obj 20 20 osc~ 220;#X obj 20 80 outlet~;#X connect 0 0 1 0;');
const voiceNodes=['voice','voice','dac~'].map((text,index)=>({id:index+1,parent:0,index,kind:'obj',text,x:20+index*100,y:20,flags:0,fragment:`#X obj ${20+index*100} 20 ${text};`}));
const voiceDoc={...doc,source:'#N canvas 0 0 500 400 12;'+voiceNodes.map(n=>n.fragment).join('')+'#X connect 0 0 2 0;#X connect 1 0 2 1;',nodes:voiceNodes,wires:[{from:1,to:3,outlet:0,inlet:0},{from:2,to:3,outlet:0,inlet:1}]};live.load(voiceDoc);
function simpleDocument(view){return {scope:view.owner,source:'',replace_document:false,restore_arrays:false,canvases:[{id:view.owner,extra:view.extra}],wires:view.wires,nodes:view.nodes.map((c,index)=>{const m=c.source.match(/^#X (\w+) (-?[\d.]+) (-?[\d.]+) ([\s\S]*?);/);assert.ok(m,c.source);return {id:c.id,parent:view.owner,index,kind:m[1],text:m[4],x:c.x,y:c.y,flags:c.flags,fragment:c.source};})};}
const voiceView=live.openView(1),original=simpleDocument(voiceView);live.adoptView(original);const identity=engine._gpui_pd_object_address(original.nodes[0].id),sibling=engine._gpui_pd_object_address(2);
const edited=structuredClone(original);edited.nodes.push({id:100,parent:1,index:2,kind:'obj',text:'*~ 0',x:20,y:50,flags:0,fragment:'#X obj 20 50 *~ 0;'});edited.wires=[{from:original.nodes[0].id,to:100,outlet:0,inlet:0},{from:100,to:original.nodes[1].id,outlet:0,inlet:0}];assert.deepEqual(live.syncView(edited).errors,[]);
let levels=[0,0];for(let block=0;block<64;block++){const p=engine._gpui_pd_render()>>2;for(let i=0;i<64;i++){levels[0]+=engine.HEAPF32[p+i*2]**2;levels[1]+=engine.HEAPF32[p+i*2+1]**2;}}assert.ok(levels[0]<1e-9&&levels[1]>100,JSON.stringify(levels));assert.equal(engine._gpui_pd_object_address(original.nodes[0].id),identity);assert.equal(engine._gpui_pd_object_address(2),sibling);
assert.deepEqual(live.syncView(original).errors,[]);let difference=0;for(let block=0;block<64;block++){const p=engine._gpui_pd_render()>>2;for(let i=0;i<64;i++)difference+=Math.abs(engine.HEAPF32[p+i*2]-engine.HEAPF32[p+i*2+1]);}assert.ok(difference<0.001,`oscillator phase changed: ${difference}`);assert.equal(live.document.source,voiceDoc.source);
// Move/replace/delete existing runtime IDs, then undo; these are not root IDs.
const changed=structuredClone(original);changed.nodes[0]={...changed.nodes[0],text:'osc~ 440',fragment:'#X obj 40 30 osc~ 440;',x:40,y:30};assert.deepEqual(live.syncView(changed).errors,[]);assert.equal(live.openView(1).nodes.find(n=>n.id===original.nodes[0].id).x,40);assert.deepEqual(live.syncView(original).errors,[]);
console.log('PASS: WASM scoped add/rewire/move/replace/delete/undo preserves parent routing, sibling state, oscillator identity and phase without reloading');
