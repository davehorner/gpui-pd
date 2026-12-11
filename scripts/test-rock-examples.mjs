// Complete arrangements through the real Pd WASM engine; no npm dependencies.
import {spawnSync} from 'node:child_process';
import {mkdir, readFile, writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
import createEngine from '../web/engine/pd-engine.js';
import {LiveEngine} from '../web/live-engine.js';
import {startupMessages} from '../web/music-library.js';

const fixture=spawnSync('cargo',['run','--quiet','--example','library-fixtures','--','--host-songs'],{cwd:new URL('..',import.meta.url),encoding:'utf8',maxBuffer:32*1024*1024});
if(fixture.status!==0)throw new Error(fixture.stderr||fixture.error);
const cases=JSON.parse(fixture.stdout).filter(f=>f.example.path.startsWith('music/'));
const arrangements=JSON.parse(await readFile(new URL('../vendor/1-visible-dave/vendor/e-midi/e_midi/puredata/arrangements.json',import.meta.url),'utf8'));
arrangements.push(JSON.parse(await readFile(new URL('../vendor/1-visible-dave/vendor/e-midi/e_midi/puredata/bachata.json',import.meta.url),'utf8')));
arrangements.push(JSON.parse(await readFile(new URL('../vendor/1-visible-dave/vendor/e-midi/e_midi/puredata/salsa.json',import.meta.url),'utf8')));
const manifest=JSON.parse(await readFile(new URL('../vendor/1-visible-dave/vendor/e-midi/e_midi/pd/editor/manifest.json',import.meta.url),'utf8'));
const pack=new Uint8Array(await readFile(new URL('../vendor/1-visible-dave/vendor/e-midi/e_midi/pd/editor/assets.bin',import.meta.url)));
const files=manifest.files.map(f=>({...f,bytes:pack.subarray(f.offset,f.offset+f.length)}));
const module=await WebAssembly.compile(await readFile(new URL('../web/engine/pd-engine.wasm',import.meta.url)));
const previewDirectory=process.argv[2];
if(previewDirectory)await mkdir(previewDirectory,{recursive:true});
for(const {example,document,directory} of cases){
  if(process.env.PD_MUSIC_TEST_ID&&example.id!==process.env.PD_MUSIC_TEST_ID)continue;
  const song=arrangements.find(s=>example.id===s.id+'-rock'||example.id===s.id);
  const events=[],prints=[],meterValues=new Map(),meterTrace=[];
  const engine=await createEngine({instantiateWasm(imports,ready){const i=new WebAssembly.Instance(module,imports);ready(i,module);return i.exports;},onPdPrint:t=>prints.push(t),onPdList:(name,values)=>{if(name.endsWith('-events'))events.push(values);},onPdFloat:(name,value)=>{
    if(name.startsWith('__gpui_out_')){meterValues.set(name,value);meterTrace.push([name,value]);}
  }});
  assert.equal(engine._gpui_pd_init(48000),0);engine.FS.mkdir('/patches');
  const live=new LiveEngine(engine);live.mount(files);document.directory=directory;
  assert.deepEqual(live.load(document).errors,[]);
  const root=engine._gpui_pd_dollarzero();live.api.bind(`${root}-events`);
  const bang=engine.cwrap('libpd_bang','number',['string']);
  const float=engine.cwrap('libpd_float','number',['string','number']);
  function start(){for(const m of startupMessages(example,document))bang(m.receiver);}
  const preview=[];
  function render(seconds,capture=false){
    let peak=0,energy=0;
    const blocks=Math.ceil(seconds*48000/64);
    for(let b=0;b<blocks;b++){
      const pointer=engine._gpui_pd_render()>>2;
      for(let i=0;i<128;i++){
        const v=engine.HEAPF32[pointer+i];assert.ok(Number.isFinite(v),`${example.id}: non-finite audio`);
        assert.ok(Math.abs(v)<=0.921,`${example.id}: limiter exceeded`);
        peak=Math.max(peak,Math.abs(v));energy+=v*v;
        if(capture&&b<Math.ceil(18*48000/64))preview.push(v);
      }
    }
    return {peak,rms:Math.sqrt(energy/(blocks*128))};
  }
  start();const audio=render(song.durationSeconds+1,Boolean(previewDirectory));
  assert.equal(events.length,song.events,`${example.id}: incomplete score`);
  assert.equal(events.filter(e=>e[0]===0).length,song.leadNotes,`${example.id}: upper part missing notes`);
  assert.equal(events.filter(e=>e[0]===1).length,song.rhythmNotes,`${example.id}: lower part missing notes`);
  for(const instrument of [0,1,2,3,4,5,6])assert.ok(events.some(e=>e[0]===instrument),`Missing instrument ${instrument}`);
  assert.ok(audio.rms>.035&&audio.peak>.2,`${example.id}: arrangement too quiet`);
  const meters=document.nodes.filter(n=>n.flags&4);
  if(song.metered){
    assert.equal(meters.length,2,'Visible stereo VU meters');
    for(const meter of meters){
      for(const suffix of ['', '_peak']){
        const trace=meterTrace.filter(([name])=>name===`__gpui_out_${meter.id}${suffix}`).map(([,v])=>v);
        assert.ok(trace.length>100,'Meter must receive real native Pd outlet updates');
        assert.ok(Math.max(...trace)>-25,'Meter must register the song');
        assert.ok(new Set(trace.map(v=>Math.round(v))).size>15,'Meter must follow dynamics');
      }
    }
  }
  assert.ok(render(2).peak<.0001,`${example.id}: hanging notes after the song`);
  events.length=0;start();render(7);assert.ok(events.some(e=>e[0]===0),'Restart must reach melody');
  bang(`${root}-stop`);const stopped=events.length;render(2);assert.equal(events.length,stopped,'STOP must cancel future notes');
  assert.ok(render(1).peak<.0001,'STOP must let tails finish');
  float(`${root}-tempo`,1.35);events.length=0;start();render(10);const fast=events.length;
  bang(`${root}-stop`);float(`${root}-tempo`,.65);events.length=0;start();render(10);
  assert.ok(fast>events.length*1.25,'Tempo control must change actual score scheduling');
  float(`${root}-master`,0);render(.1);assert.ok(render(.2).peak<.00001,'Master must mute both channels');
  if(song.metered){
    render(3);
    for(const meter of meters){
      assert.ok(meterValues.get(`__gpui_out_${meter.id}`)<=-99,'Post-master RMS must fall to silence');
      assert.ok(meterValues.get(`__gpui_out_${meter.id}_peak`)<=-99,'Peak must decay after muting');
    }
    // Named receive messages must reach both native VU outlets independently.
    const left=meters[0],right=meters[1],oldRight=meterValues.get(`__gpui_out_${right.id}`);
    float(`${root}-vu-L`,-18);
    engine.cwrap('libpd_start_message','number',['number'])(1);
    engine.cwrap('libpd_add_float',null,['number'])(-3);
    engine.cwrap('libpd_finish_message','number',['string','string'])(`${root}-vu-L`,'ft1');
    assert.equal(meterValues.get(`__gpui_out_${left.id}`),-18);
    assert.equal(meterValues.get(`__gpui_out_${left.id}_peak`),-3);
    assert.equal(meterValues.get(`__gpui_out_${right.id}`),oldRight,'Left meter must not overwrite right');
    const moved=structuredClone(document);moved.nodes.find(n=>n.id===left.id).x+=12;
    const address=engine._gpui_pd_object_address(left.id);
    assert.deepEqual(live.sync(moved).errors,[]);assert.equal(engine._gpui_pd_object_address(left.id),address,'Moving a meter must keep the live object');
    const replaced=structuredClone(moved);const meter=replaced.nodes.find(n=>n.id===left.id);
    meter.text=meter.text.replace(' 22 160 ', ' 24 160 ');meter.fragment=`#X obj ${meter.x} ${meter.y} ${meter.text};\n`;
    assert.deepEqual(live.sync(replaced).errors,[]);
    float(`${root}-vu-L`,-12);
    assert.equal(meterValues.get(`__gpui_out_${left.id}`),-12,'Recreated meter must reconnect feedback');
    const removed=structuredClone(replaced);removed.nodes=removed.nodes.filter(n=>n.id!==left.id);
    assert.deepEqual(live.sync(removed).errors,[]);assert.ok(!live.peakBindings.has(left.id),'Deleting a VU must release the peak binding');
  }
  assert.equal(engine._gpui_pd_dollarzero(),root,'Transport must keep the same live patch');
  assert.ok(!/error:|couldn't create|can't load|read failed|no such file/i.test(prints.join('')),prints.join(''));
  if(previewDirectory){
    const bytes=Buffer.alloc(44+preview.length*2);
    bytes.write('RIFF');bytes.writeUInt32LE(bytes.length-8,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);
    bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);
    bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(preview.length*2,40);
    preview.forEach((v,i)=>bytes.writeInt16LE(Math.round(Math.max(-1,Math.min(1,v))*32767),44+i*2));
    await writeFile(`${previewDirectory}/${song.id}-rock.wav`,bytes);
  }
  console.log(`PASS: ${example.title}: complete ${song.events}-event score, all original notes, seven band parts, restart/stop/tempo/master${song.metered?', stereo RMS/peak dynamics + decay + receive routing + live edits':''}; peak=${audio.peak.toFixed(3)} rms=${audio.rms.toFixed(3)}`);
}
