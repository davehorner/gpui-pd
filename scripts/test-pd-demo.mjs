// Run the demo's e_midi browser transport and actual Pd WASM worklet together.
// Only the browser audio device/graph is simulated; patches and DSP are real.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
const root=new URL('../',import.meta.url),base=new URL('crates/pd-runtime/web/',root);
const assets=new URL('vendor/1-visible-dave/vendor/e-midi/e_midi/puredata/',root);
const manifest=JSON.parse(await readFile(new URL('manifest.json',assets)));
const catalog={assetHash:manifest.assetHash,songs:manifest.songs,files:await Promise.all(manifest.files.filter(f=>/\.(pd|txt)$/.test(f.name)).map(async f=>({name:f.name,text:await readFile(new URL(f.name,assets),'utf8')}))),
  midiPatch:await readFile(new URL('crates/pd-runtime/patches/midi.pd',root),'utf8'),voicePatch:await readFile(new URL('crates/pd-runtime/patches/emidi-voice.pd',root),'utf8')};
const requests=[];
globalThis.fetch=async url=>{
  const name=fileURLToPath(url);requests.push(name);
  assert.ok(!/[\\/]songs[\\/]|pd-songs|\.(pd|txt|json|bin)$/.test(name),'song content must come from embedded bytes, not fetch: '+name);
  const bytes=await readFile(url);
  return {ok:true,arrayBuffer:async()=>bytes.buffer.slice(bytes.byteOffset,bytes.byteOffset+bytes.byteLength),text:async()=>bytes.toString()};
};
globalThis.document={baseURI:new URL('index.html',base).href.replace('/web/index.html','/index.html'),hidden:false,addEventListener(){}};
// Use a document-relative pd-runtime/ URL, just as the staged demo does.
const source=await readFile(new URL('vendor/1-visible-dave/vendor/e-midi/e_midi/src/browser_audio.js',root),'utf8');
const audioSource=source.replace("new URL('pd-runtime/',globalThis.document?.baseURI??import.meta.url)",JSON.stringify(base.href));
let Processor,worklet,ctx,tick,delivered=0;
globalThis.sampleRate=48000;globalThis.currentFrame=0;globalThis.currentTime=0;
globalThis.AudioWorkletProcessor=class{constructor(){this.port={postMessage:data=>queueMicrotask(()=>worklet.port.onmessage?.({data}))};}};
globalThis.registerProcessor=(_name,implementation)=>{Processor=implementation;};
globalThis.AudioWorkletNode=class{
  constructor(_ctx,_name,options){
    worklet=this;this.port={postMessage:data=>this.processor.port.onmessage({data}),close(){}};
    this.processor=new Processor(options);
  }
  connect(){} disconnect(){}
};
function param(){return {initial:1,events:[],get value(){let value=this.initial,last=0;for(const e of this.events){if(e.time>ctx.currentTime){if(e.ramp)value+=(e.value-value)*Math.max(0,(ctx.currentTime-last)/(e.time-last));break;}value=e.value;last=e.time;}return value;},setValueAtTime(value,time){this.events.push({value,time});this.events.sort((a,b)=>a.time-b.time);},setTargetAtTime(value,time){this.setValueAtTime(value,time);},cancelScheduledValues(time){this.events=this.events.filter(e=>e.time<time);},linearRampToValueAtTime(value,time){this.events.push({value,time,ramp:true});this.events.sort((a,b)=>a.time-b.time);}};}
function node(){return {gain:param(),connect(){},disconnect(){}};}
const output=[new Float32Array(128),new Float32Array(128)];
globalThis.AudioContext=class{
  constructor(){ctx=this;this.currentTime=0;this.state='suspended';this.destination={};this.gains=[];this.analyserIndex=0;this.audioWorklet={addModule:async url=>{await import(url);}};}
  createGain(){const n=node();this.gains.push(n);return n;}
  createDynamicsCompressor(){return node();} createChannelSplitter(){return node();}
  createAnalyser(){const channel=this.analyserIndex++;return {getFloatTimeDomainData:data=>{const gain=this.gains.reduce((v,n)=>v*n.gain.value,1);for(let i=0;i<data.length;i++)data[i]=output[channel][i%128]*gain;}};}
  async resume(){this.state='running';} async suspend(){this.state='suspended';}
};
globalThis.setInterval=f=>{tick=f;return 1;};globalThis.clearInterval=()=>{tick=undefined;};
const audio=await import('data:text/javascript;base64,'+Buffer.from(audioSource).toString('base64'));
const settle=()=>new Promise(resolve=>setTimeout(resolve,1));
async function ready(){const deadline=Date.now()+15000;while(Date.now()<deadline){await settle();if(audio.pdStatus().ready)return;if(audio.pdStatus().error)throw new Error(audio.pdStatus().error);if(/Audio:|Pd:/.test(audio.readState()[1]))throw new Error(audio.readState()[1]);}throw new Error('Pd never became ready: '+audio.readState()[1]);}
function render(seconds){
  let energy=0,peak=0;const blocks=Math.ceil(seconds*48000/128);
  for(let b=0;b<blocks;b++){
    if(b%8===0)tick?.();
    worklet.processor.process([], [output]);
    const gain=ctx.gains.reduce((v,n)=>v*n.gain.value,1);
    for(const channel of output)for(const sample of channel){assert.ok(Number.isFinite(sample));energy+=(sample*gain)**2;peak=Math.max(peak,Math.abs(sample*gain));}
    currentFrame+=128;currentTime=currentFrame/48000;ctx.currentTime=currentTime;
  }
  return {peak,rms:Math.sqrt(energy/(blocks*256))};
}
// Decode the actual embedded SMF timeline, preserving channel/part identity.
function timeline(bytes){
  const data=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength),events=[];let tempo=500000,division=data.getUint16(12),p=14;
  const vlq=()=>{let n=0,b;do{b=bytes[p++];n=n*128+(b&127);}while(b&128);return n;};
  while(p<bytes.length){assert.equal(Buffer.from(bytes.subarray(p,p+4)).toString(),'MTrk');const end=p+8+data.getUint32(p+4);p+=8;let time=0,status=0;const active=new Map(),programs=Array(16).fill(0);
    while(p<end){time+=vlq();let type=bytes[p++];if(type<128){p--;type=status;}else status=type;
      if(type===255){const meta=bytes[p++],n=vlq();if(meta===81)tempo=bytes[p]*65536+bytes[p+1]*256+bytes[p+2];p+=n;continue;}
      if(type===240||type===247){p+=vlq();continue;}
      const channel=type&15,kind=type>>4,a=bytes[p++],b=kind===12||kind===13?0:bytes[p++];
      if(kind===12)programs[channel]=a;
      if(kind===9&&b){if(!active.has(a))active.set(a,[]);active.get(a).push({time,velocity:b,program:programs[channel]});}
      else if(kind===8||(kind===9&&!b)){const start=active.get(a)?.shift();if(start){events.push([start.time*tempo/division/1e6,(time-start.time)*tempo/division/1e6,channel,a,start.velocity,start.program,channel]);}}
    }p=end;
  }
  return events.sort((a,b)=>a[0]-b[0]);
}
for(const song of manifest.songs){
  const events=timeline(await readFile(new URL(song.timeline,assets)));
  assert.ok(events[0][0]<.005,song.id+': count-in must be absent');
  if(song.id.includes('stage'))assert.ok(events.filter(e=>e[2]===6).every(e=>e[0]>.005),song.id+': opening crash must be absent');
  assert.equal(new Set(events.map(e=>e[2])).size,7);
  audio.loadSong(new Float32Array(events.flatMap(e=>e.slice(0,6))),song.durationSeconds);
  audio.configurePdSong(song.id,manifest.assetHash,catalog);audio.togglePlayback();await ready();
  for(let i=0;i<30&&!audio.readState()[1].startsWith('Playing');i++)await settle();
  assert.match(audio.readState()[1],/^Playing/);
  const scheduler=worklet.processor.scheduler,original=scheduler.api.note;
  scheduler.api.note=n=>{delivered++;original(n);};const before=delivered;
  const first=render(2);assert.ok(first.peak>.03,song.id+': no Pd output');
  assert.ok(audio.readLevels().every(v=>v>-80),song.id+': both RMS and peak meters must move');
  const position=audio.heardPosition();audio.setMuted(true);
  assert.equal(render(.5).peak,0,song.id+': mute must silence output');
  assert.deepEqual(audio.readLevels(),[-100,-100,-100,-100]);
  assert.ok(audio.heardPosition()>position+.45,'Mute must preserve transport');
  audio.setMuted(false);assert.ok(render(.5).peak>.03,'Unmute must restore audio');
  const rest=render(song.durationSeconds-3+.1);assert.ok(rest.rms>.005,song.id+': incomplete arrangement');
  assert.match(audio.readState()[1],/^Finished/);
  assert.equal(delivered-before,events.length,song.id+': transport must deliver every note exactly once');
  scheduler.api.note=original;
  // Host deadline remains authoritative; loading must not add a count-in.
  audio.enableNetworkAudio();await settle();
  const networkNotes=new Float32Array(events.flat());
  audio.scheduleNetworkSong(networkNotes,song.durationSeconds,audio.networkNow()+500,[0,1,2,3,4,5,6],new Float32Array([0,song.durationSeconds]));
  assert.equal(render(.4).peak,0,song.id+': no sound before host deadline');
  assert.ok(render(.5).peak>.03,song.id+': shared deadline must start Pd');
  assert.ok(Math.abs(audio.heardPosition()-.4)<.02,song.id+': transport position diverged');
  audio.stopNetworkAudio();render(2);
  const lateAt=audio.networkNow()-250;
  audio.scheduleNetworkSong(networkNotes,song.durationSeconds,lateAt,[0,1,2,3,4,5,6],new Float32Array([0,song.durationSeconds]),20);
  assert.ok(Math.abs(audio.heardPosition()-20.25)<.02,song.id+': late join must catch up to host position');
  assert.ok(render(1).peak>.01,song.id+': late join must restore audio');
  for(let i=0;i<8;i++){audio.observeNetworkDrift(30);render(.1);}
  assert.ok(Math.abs(audio.heardPosition()-22.05)<.03,song.id+': bounded drift correction must retain host position');
  audio.stopNetworkAudio();render(2);
  console.log('PASS',song.id,events.length,'notes; full song, stereo meters, mute, zero count-in, host deadline, late join, drift');
}
// Rapid selection must finish on the newest patch; failed loads remain retryable.
for(const song of manifest.songs)audio.configurePdSong(song.id,manifest.assetHash,catalog);
for(let i=0;i<2000;i++){await settle();if(worklet.processor.receiver&&audio.pdStatus().ready&&worklet.processor.engine.FS.readFile('/emidi/songs/main.pd',{encoding:'utf8'})===(await readFile(new URL(manifest.songs.at(-1).patch,assets),'utf8')))break;if(i===1999)throw new Error('Rapid selection loaded the wrong patch');}
audio.configurePdSong(manifest.songs[0].id,'wrong-build',catalog);
for(let i=0;!audio.pdStatus().error.includes('do not match');i++){assert.ok(i<2000,'catalog mismatch was not rejected');await settle();}
assert.equal(audio.pdStatus().ready,false);
audio.configurePdSong('missing-song',manifest.assetHash,catalog);
for(let i=0;!audio.pdStatus().error.includes('not bundled');i++){assert.ok(i<2000,'unknown song was not rejected');await settle();}
audio.configurePdSong(manifest.songs[0].id,manifest.assetHash,catalog);await ready();
assert.equal(audio.pdStatus().error,'','a valid embedded selection must recover after a failed load');
audio.configurePdSong('');assert.equal(ctx.gains.at(-1).gain.value,0,'MIDI selection must disconnect Pd tails');
console.log('PASS rapid Pd song selection and return to MIDI');
console.log('PASS embedded catalog mismatch, unknown song and retry recovery');
const standalone='#N canvas 0 0 400 300 12;\n#X obj 20 20 osc~ 330;\n#X obj 20 60 *~ 0.3;\n#X obj 20 100 dac~;\n#X connect 0 0 1 0;\n#X connect 1 0 2 0;\n#X connect 1 0 2 1;\n';
const assigned={...catalog,assetHash:'assigned-1',songs:[{id:'assigned-pd',patch:'assigned.pd',autonomous:true}],files:[{name:'assigned.pd',text:standalone},{name:'sample.bin',bytes:new Uint8Array([0,255,4,128])}]};
audio.loadSong(new Float32Array(),Infinity);audio.configurePdSong('assigned-pd','assigned-1',assigned);await ready();
assert.equal(render(.05).peak,0,'assigning an autonomous patch must not bypass Play');
audio.togglePlayback();await ready();for(let i=0;i<30&&!audio.readState()[1].startsWith('Playing');i++)await settle();
assert.ok(render(.2).peak>.05,'a standalone Pd patch must generate audio without MIDI notes');
assert.deepEqual(Array.from(worklet.processor.engine.FS.readFile('/emidi/songs/sample.bin')),[0,255,4,128]);
audio.togglePlayback();const paused=audio.heardPosition();assert.equal(render(.2).peak,0);assert.equal(audio.heardPosition(),paused);
audio.togglePlayback();for(let i=0;i<30&&!audio.readState()[1].startsWith('Playing');i++)await settle();assert.ok(render(.2).peak>.05);
audio.setMuted(true);assert.equal(render(.1).peak,0);audio.setMuted(false);audio.setVolume(0);assert.equal(render(.1).peak,0);audio.setVolume(.4);assert.ok(render(.1).peak>.05);
audio.togglePlayback();audio.configurePdSong('');
console.log('PASS standalone Pd assignment: no MIDI notes, binary support files, pause/resume, volume and mute');
// A nested entry must actually use both its sibling abstraction and WAV bytes.
const companionFiles=await Promise.all(['clocked-tone.pd','voice.pd','gain.wav'].map(async name=>({name:'sync-test/'+name,bytes:new Uint8Array(await readFile(new URL('sync-test/'+name,assets)))})));
const nested={...catalog,assetHash:'nested-assignment',songs:[{id:'nested',patch:'sync-test/clocked-tone.pd',autonomous:true}],files:companionFiles};
audio.loadSong(new Float32Array(),Infinity);audio.configurePdSong('nested','nested-assignment',nested);await ready();
audio.enableNetworkAudio();await settle();
audio.scheduleNetworkSong(new Float32Array(),Infinity,audio.networkNow()+500,[],new Float32Array([0,Infinity]));
assert.equal(render(.4).peak,0,'nested assigned patch must wait for the shared deadline');
assert.ok(render(.4).peak>.02,'nested abstraction must read its sibling WAV and generate audio');
assert.deepEqual(Array.from(worklet.processor.engine.FS.readFile('/emidi/songs/sync-test/gain.wav')),Array.from(companionFiles[2].bytes));
audio.stopNetworkAudio();
audio.scheduleNetworkSong(new Float32Array(),Infinity,audio.networkNow(),[],new Float32Array([0,Infinity]),3);
assert.equal(render(.1).peak,0,'late joining standalone Pd must replay silently until its DSP catches up');
assert.ok(render(1.5).peak>.02,'late joining standalone Pd must become audible after catching up');
assert.ok(Math.abs(worklet.processor.elapsed/48000-audio.heardPosition())<.01,'actual Pd DSP time must match the host transport');
const elapsed=worklet.processor.elapsed;audio.stopNetworkAudio();assert.equal(render(.1).peak,0);assert.equal(worklet.processor.elapsed,elapsed,'pause must freeze autonomous Pd DSP');
console.log('PASS nested assigned Pd: sibling abstraction and WAV consumed, shared deadline, silent late join, DSP clock alignment and pause');
assert.equal(requests.length,1,'the shared engine WASM is fetched once; all song content is embedded');
console.log('PASS no song requests; one shared engine download');
