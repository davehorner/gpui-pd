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
for(const {example,document,directory,comments} of fixtures){
  const prints=[],feedback=[];
  const engine=await createEngine({instantiateWasm(imports,ready){const i=new WebAssembly.Instance(module,imports);ready(i,module);return i.exports;},onPdPrint:text=>prints.push(text),onPdFloat:(key,value)=>feedback.push([key,value])});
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
  const view=live.openView(0);for(const comment of comments){assert.equal(view.nodes.find(n=>n.id===comment.id).display,comment.display,`${example.id}: upstream comment text`);if(comment.columns)assert.ok(comment.lines.every(line=>Array.from(line).length<=comment.columns));}
  if(['shaker','poly-synth','shepard','sample-loop','smooth-loop','scratch-sampler','delay-loop'].includes(example.id)){
    const output=live.gops.find(v=>document.nodes.find(n=>n.id===v.owner)?.text==='output~');assert.ok(output,`${example.id}: output GOP`);
    const volume=output.controls.find(c=>c.source.includes(' hsl ')),mute=output.controls.find(c=>c.source.includes(' tgl '));assert.ok(volume&&mute);
    function renderEnergy(blocks=500){let energy=0;for(let block=0;block<blocks;block++){const p=engine._gpui_pd_render()>>2;for(const sample of engine.HEAPF32.subarray(p,p+128)){assert.ok(Number.isFinite(sample));energy+=sample*sample;}}return energy;}
    function retrigger(){for(const m of startupMessages(example,document)){if(m.selector==='bang')bang(m.receiver);else float(m.receiver,m.values[0]);}}
    float(`__gpui_in_${volume.id}`,0.2);retrigger();renderEnergy();const quiet=renderEnergy();float(`__gpui_in_${volume.id}`,0.8);retrigger();renderEnergy();const loud=renderEnergy();assert.ok(loud>quiet*8,`${example.id}: actual output volume ${quiet} -> ${loud}`);
    float(`__gpui_in_${mute.id}`,1);renderEnergy();assert.ok(renderEnergy()<1e-9,`${example.id}: actual output mute`);float(`__gpui_in_${mute.id}`,0);retrigger();renderEnergy();assert.ok(renderEnergy()>1e-7,`${example.id}: actual output unmute`);
    if(['sample-loop','smooth-loop','scratch-sampler'].includes(example.id)){const arrays=[];live.readArrays(m=>arrays.push(m));assert.ok(arrays.some(a=>a.samples.length>=48000&&a.samples.some(v=>Math.abs(v)>0.01)),`${example.id}: companion sample must populate live array`);}
    if(example.id==='poly-synth'){
      const preset=live.gops.find(v=>document.nodes.find(n=>n.id===v.owner)?.text==='preset preset1 x');const parameter=live.gops.find(v=>document.nodes.find(n=>n.id===v.owner)?.text==='numset amp x');const number=parameter.controls.find(c=>c.source.includes('floatatom')),store=preset.controls.find(c=>c.source.includes(' store ')),recall=preset.controls.find(c=>c.source.includes(' recall '));assert.ok(number&&store&&recall);
      float(`__gpui_in_${number.id}`,62);bang(`__gpui_in_${store.id}`);assert.match(engine.FS.readFile(`${directory}/preset1.txt`,{encoding:'utf8'}),/62/);float(`__gpui_in_${number.id}`,12);feedback.length=0;bang(`__gpui_in_${recall.id}`);assert.ok(feedback.some(([key,value])=>key===`__gpui_out_${number.id}`&&value===62),'Poly Synth real Store/Recall');
      console.log('PASS: Poly Synth: actual patch preset Store/Recall restores its amp parameter');
    }
    console.log(`PASS: ${example.title}: actual output~ volume/mute/unmute${example.id.includes('loop')||example.id==='scratch-sampler'?', live sample/graph arrays':''}`);
  }
  const root=engine._gpui_pd_dollarzero();const addresses=document.nodes.map(n=>[n.id,engine._gpui_pd_object_address(n.id)]);
  const edited=structuredClone(document);const id=Math.max(...edited.nodes.map(n=>n.id))+1;
  edited.nodes.push({id,parent:0,index:edited.nodes.filter(n=>n.parent===0).length,kind:'text',text:'live music edit',x:20,y:20,fragment:'#X text 20 20 live music edit;\n',flags:0,data:null});
  assert.deepEqual(live.sync(edited).errors,[]);assert.deepEqual(live.sync(document).errors,[]);
  assert.equal(engine._gpui_pd_dollarzero(),root);for(const[id,address]of addresses)assert.equal(engine._gpui_pd_object_address(id),address);
  console.log(`PASS: ${example.title}: actual upstream audio, assets/abstractions, live editing; peak=${peak.toFixed(4)}, rms=${Math.sqrt(energy/(1500*128)).toFixed(4)}`);
}
