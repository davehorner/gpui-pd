// Browser host for the upstream Pd engine and Rust UI. No package manager,
// bundler, runtime dependency or third-party Pd WASM bundle is used.
import {startupMessages} from './music-library.js';
export class ScriptSchedule {
  constructor(setTimer=setTimeout,clearTimer=clearTimeout){this.setTimer=setTimer;this.clearTimer=clearTimer;this.generation=0;this.pending=new Set();}
  cancel(){this.generation++;for(const timer of this.pending)this.clearTimer.call(globalThis,timer);this.pending.clear();return this.generation;}
  schedule(delay,callback){const generation=this.generation;let timer=this.setTimer.call(globalThis,()=>{this.pending.delete(timer);if(generation===this.generation)callback();},delay);this.pending.add(timer);return timer;}
}
const scriptSchedule=new ScriptSchedule();
let wasm, context, node, pending, busy=false, engineLoaded=false, revision=0;
let libraryPromise,libraryMounted=false,currentExample=null,patchDirectory='/patches',suppressSync=false;
let extraLibraries=[];
let embeddedLibraries=[];
let outputGain,outputMuted=false,outputVolume=1,outputLevels={rms:[-100,-100],peak:[-100,-100]};
export function setEditorMute(muted){outputMuted=muted;if(outputGain)outputGain.gain.value=muted?0:outputVolume;}
export function setEditorVolume(value){outputVolume=Math.max(0,Math.min(1,value));if(outputGain)outputGain.gain.value=outputMuted?0:outputVolume;}
export function readEditorLevels(){
  const running=context?.state==='running'&&engineLoaded;
  const db=outputVolume>0?20*Math.log10(outputVolume):-100;
  const levels=running&&!outputMuted&&outputVolume>0?{rms:outputLevels.rms.map(v=>Math.max(-100,v+db)),peak:outputLevels.peak.map(v=>Math.max(-100,v+db))}:{rms:[-100,-100],peak:[-100,-100]};
  return new Float32Array([running?1:0,outputMuted?1:0,...levels.rms,...levels.peak,outputVolume]);
}
let outgoing=[];
let initialExample=null;
let editorActive=true, dspRequested=false;
function resumeAudio(){
  if(context&&editorActive&&dspRequested)void context.resume().then(()=>{if(context.state==='running'&&engineLoaded)log('DSP on');}).catch(error=>log(`Audio: ${error.message??error}`));
}
export function setEditorActive(active){
  editorActive=active;
  if(!active)dspRequested=false;
  if(!active&&context)void context.suspend().then(()=>{wasm.editor_command('meters-reset','');log('DSP off');});
}
function presetKey(file){return `gpui-pd-file-v1:${globalThis.location?.pathname??new URL(globalThis.location?.href??'https://local/').pathname}:${file.sha256}:${file.path}`;}
function restorePresets(files){return files.map(file=>{
  if(file.path.endsWith('.txt')&&file.sha256){try{const saved=globalThis.localStorage?.getItem(presetKey(file));if(saved!==null&&saved!==undefined&&saved.length<=131072)return {...file,bytes:new TextEncoder().encode(saved)};}catch{}}
  return file;
});}
function post(message){if(message.type==='sync'){if(suppressSync)return;message.document={...message.document,directory:patchDirectory};}if(engineLoaded)node.port.postMessage(message);else outgoing.push(message);}
function flush(){for(const message of outgoing)node.port.postMessage(message);outgoing=[];}
const log=text=>{console.log(text);queueMicrotask(()=>{try{wasm?.editor_command('event',String(text));}catch(error){console.error(error);}});};
function waitFor(type){
  return new Promise((resolve,reject)=>{
    const timer=setTimeout(()=>{pending=null;reject(new Error(`Timed out waiting for Pd ${type}`));},20000);
    pending={type,resolve:()=>{clearTimeout(timer);pending=null;resolve();},reject:error=>{clearTimeout(timer);pending=null;reject(error);}};
  });
}
async function initAudio(){
  if(context)return;
  context=new AudioContext();resumeAudio();
  try {
    const url=new URL('./engine/pd-engine.wasm',import.meta.url);
    const response=await fetch(url);if(!response.ok)throw new Error(`Pd WASM: HTTP ${response.status}`);
    const wasmModule=await WebAssembly.compile(await response.arrayBuffer());
    await context.audioWorklet.addModule(new URL('./pd-worklet.js',import.meta.url));
    const ready=waitFor('ready');
    libraryMounted=false;node=new AudioWorkletNode(context,'upstream-pure-data',{numberOfInputs:0,numberOfOutputs:1,outputChannelCount:[2],processorOptions:{wasmModule}});
    node.port.onmessage=({data})=>{
      if(data.type==='error'){log(`Pd error: ${data.text}`);pending?.reject(new Error(data.text));}
      else if(data.type==='run-patch-script')wasm.editor_command('run-patch-script',data.name);
      else if(data.type==='print')log(data.text);
      else if(data.type==='synced'){for(const error of data.stats.errors)log(error);}
      else if(data.type==='feedback'&&data.receiver.startsWith('__gpui_out_')){
        queueMicrotask(()=>{try{wasm.editor_command('feedback',JSON.stringify([data.receiver.slice('__gpui_out_'.length),data.value]));}catch(error){log(error);}});
      } else if(data.type==='companion-file'){
        if(data.path?.startsWith('/pd/')&&data.path.endsWith('.txt')&&!data.path.split('/').includes('..')&&/^[0-9a-f]{64}$/.test(data.sha256)&&typeof data.text==='string'&&data.text.length<=131072){try{globalThis.localStorage?.setItem(presetKey(data),data.text);}catch(error){log(`Preset storage: ${error.message??error}`);}}
      } else if(data.type==='view'){
        queueMicrotask(()=>{try{wasm.editor_command(data.refresh?'view-update':'view-feedback',JSON.stringify(data.view));}catch(error){log(error);}});
      } else if(data.type==='gop'){
        queueMicrotask(()=>{try{wasm.editor_command('gop-feedback',JSON.stringify(data.views));}catch(error){log(error);}});
      } else if(data.type==='output-levels'){outputLevels={rms:data.rms,peak:data.peak};
      } else if(data.type==='meters'){
        queueMicrotask(()=>{if(context?.state!=='running')return;try{wasm.editor_command('meter-feedback',JSON.stringify(data.values));}catch(error){log(error);}});
      } else if(data.type==='array'){
        queueMicrotask(()=>{try{wasm.editor_command('array-feedback',JSON.stringify([data.key,Array.from(data.samples)]));}catch(error){log(error);}});
      } else if(data.type===pending?.type)pending.resolve();
    };
    node.onprocessorerror=()=>{log('Pd AudioWorklet stopped unexpectedly. Reload the page to restart.');pending?.reject(new Error('AudioWorklet failed'));};
    await ready;outputGain=context.createGain();outputGain.gain.value=outputMuted?0:outputVolume;node.connect(outputGain);outputGain.connect(context.destination);
  } catch(error){await context.close();context=null;node=null;throw error;}
}
async function loadPatch(document){
  const loaded=waitFor('loaded');
  node.port.postMessage({type:'load',document:{...document,directory:patchDirectory}});await loaded;engineLoaded=true;flush();
}
async function musicLibrary(){
  if(!libraryPromise)libraryPromise=(async()=>{
    const base=new URL('../library/',import.meta.url);
    const response=await fetch(new URL('manifest.json',base));if(!response.ok)throw new Error('Music library manifest is unavailable');
    const manifest=await response.json();const assets=await fetch(new URL('assets.bin',base));if(!assets.ok)throw new Error('Music library assets are unavailable');
    const bytes=new Uint8Array(await assets.arrayBuffer());
    const files=manifest.files.map(file=>({...file,bytes:bytes.subarray(file.offset,file.offset+file.length)}));
    for(const base of extraLibraries){
      const response=await fetch(new URL('manifest.json',base));if(!response.ok)throw new Error('Host song manifest is unavailable');
      const extra=await response.json();const assets=await fetch(new URL('assets.bin',base));if(!assets.ok)throw new Error('Host song assets are unavailable');
      const bytes=new Uint8Array(await assets.arrayBuffer());
      manifest.examples.push(...extra.examples);files.push(...extra.files.map(file=>({...file,bytes:bytes.subarray(file.offset,file.offset+file.length)})));
    }
    for(const {manifest:extra,bytes} of embeddedLibraries){
      manifest.examples.push(...extra.examples);
      files.push(...extra.files.map(file=>({...file,bytes:bytes.subarray(file.offset,file.offset+file.length)})));
    }
    return {manifest,files};
  })().catch(error=>{libraryPromise=null;throw error;});
  return libraryPromise;
}
function playExample(document){
  node.port.postMessage({type:'music-level',value:0.55});
  for(const message of startupMessages(currentExample,document))post(message);
}
async function openExample(id){
  if(busy){log('A patch is loading; please wait.');return;}busy=true;
  dspRequested=true;
  try{
    log('Loading Pd example…');await initAudio();await context.suspend();
    const library=await musicLibrary();const example=library.manifest.examples.find(example=>example.path===id||example.path.split('/').at(-1)===id||example.id===id);if(!example)throw new Error('Unknown music example');
    if(!libraryMounted){const mounted=waitFor('assets-ready');node.port.postMessage({type:'assets',files:restorePresets(library.files)});await mounted;libraryMounted=true;}
    const file=library.files.find(file=>file.path==='/pd/'+example.path);if(!file)throw new Error('Example source is unavailable');
    patchDirectory='/pd/'+example.path.slice(0,example.path.lastIndexOf('/'));currentExample=example;
    outgoing=[];engineLoaded=false;suppressSync=true;
    let document;
    try{
      wasm.editor_command('load',new TextDecoder().decode(file.bytes));
      wasm.editor_command('sample-info',JSON.stringify({id:example.id,name:example.path.split('/').at(-1),description:example.description}));
      document=JSON.parse(wasm.editor_command('live-document',''));
      wasm.editor_command('engine-loaded','');
    }finally{suppressSync=false;}
    await loadPatch(document);playExample(document);resumeAudio();
    if(globalThis.location&&globalThis.history){
      const url=new URL(location.href);url.searchParams.set('example',example.path.split('/').at(-1));
      history.replaceState(history.state,'',url);
    }
    log(`${example.title} — ${example.description}`);
    log(example.source??(library.manifest.repository?`Source: ${library.manifest.repository}/blob/${library.manifest.revision}/${example.path}`:'Host-provided Pd example'));
  }catch(error){log(`Music example: ${error.message??error}`);}finally{busy=false;suppressSync=false;}
}
function send(receiver,selector,values=[]){
  if(!node)throw new Error('Start DSP before using a control');
  post({type:'message',receiver,selector,values});
}
// Preserve touch movement over Pd sliders and arrays; surrounding space still scrolls.
const capturedTouches=new Map();let lastTouch;
for(const [eventName,phase]of [['pointerdown',0],['pointermove',1],['pointerup',2],['pointercancel',3]])document.addEventListener(eventName,event=>{
  if(event?.pointerType!=='touch')return;
  if(phase===0&&wasm?.editor_control_hit?.(event.clientX,event.clientY)){
    resumeAudio();
    const now=event.timeStamp;const clicks=lastTouch&&now-lastTouch.time<400&&Math.hypot(event.clientX-lastTouch.x,event.clientY-lastTouch.y)<12?2:1;
    capturedTouches.set(event.pointerId,clicks);lastTouch=clicks===2?null:{time:now,x:event.clientX,y:event.clientY};event.target.setPointerCapture?.(event.pointerId);
  }
  const clicks=capturedTouches.get(event.pointerId);if(!clicks)return;
  event.preventDefault();event.stopImmediatePropagation();wasm.editor_pointer(phase,event.clientX,event.clientY,clicks);
  if(phase>=2){capturedTouches.delete(event.pointerId);event.target.releasePointerCapture?.(event.pointerId);}
},{capture:true,passive:false});
globalThis.pdHost={
  levels:readEditorLevels,mute:setEditorMute,volume:setEditorVolume,
  dispatch(command,argument){
    if(command==='test-assets'){const bundle=JSON.parse(argument);embeddedLibraries=embeddedLibraries.filter(library=>!library.manifest.examples.some(example=>example.id==='test-gop-arrays'));embeddedLibraries.push({manifest:bundle.manifest,bytes:Uint8Array.from(bundle.bytes)});libraryPromise=null;libraryMounted=false;return;}
    if(command==='example'){initialExample=null;void openExample(argument);return;}
    if(command==='start'&&initialExample){const example=initialExample;initialExample=null;void openExample(example);return;}
    if(command==='play-example'){
      if(!currentExample||!node||busy){log('Choose a music example first.');return;}
      dspRequested=true;
      queueMicrotask(()=>{try{playExample(JSON.parse(wasm.editor_command('live-document','')));void context.resume().then(()=>log('DSP on')).catch(error=>log(`Playback: ${error.message??error}`));}catch(error){log(`Playback: ${error.message??error}`);}});return;
    }
    if(command==='view-adopt'){post({type:'view-adopt',document:JSON.parse(argument)});return;}
    if(command==='sync'){post({type:'sync',document:JSON.parse(argument),revision:++revision});return;}
    if(command==='stop')scriptSchedule.cancel();
    if(command==='script'){
      const run=scriptSchedule.cancel();
      const guarded=`if (!globalThis.pd.scriptRunActive(${run})) throw new Error("Script cancelled");\n${argument}`;
      const url=URL.createObjectURL(new Blob([guarded],{type:'text/javascript'}));
      import(url).then(()=>{if(run===scriptSchedule.generation)log('JavaScript completed.');}).catch(e=>{if(run===scriptSchedule.generation)log(`JavaScript: ${e.message??e}`);}).finally(()=>URL.revokeObjectURL(url));return;
    }
    if(command==='view-refresh'){post({type:'view',id:Number(argument),refresh:true});return;}
    if(command==='view'){post({type:'view',id:Number(argument)});return;}
    if(command==='message'){const m=JSON.parse(argument);try{send(m.receiver,m.selector,m.values);}catch(e){log(e.message);}return;}
    if(command==='save'){
      queueMicrotask(()=>{const url=URL.createObjectURL(new Blob([argument],{type:'text/plain'}));const a=document.createElement('a');a.href=url;a.download=wasm.editor_command('title','');a.click();setTimeout(()=>URL.revokeObjectURL(url),1000);});return;
    }
    if(command==='open'){
      const input=document.createElement('input');input.type='file';input.accept='.pd';
      input.onchange=async()=>{try{if(input.files[0]){currentExample=null;patchDirectory='/patches';wasm.editor_command('load',await input.files[0].text());wasm.editor_command('document-name',input.files[0].name);log(`Opened ${input.files[0].name}.`);}}catch(e){log(`Open failed: ${e.message??e}`);}};input.click();return;
    }
    if(busy){log('Pd is loading; please wait.');return;}busy=true;
    (async()=>{try{
      if(command==='resume'){dspRequested=true;await initAudio();resumeAudio();}
      else if(command==='start'){dspRequested=true;const document=JSON.parse(argument);await initAudio();if(!engineLoaded)await loadPatch(document);else post({type:'sync',document,revision:++revision});resumeAudio();}
      else if(command==='stop'){dspRequested=false;if(context)await context.suspend();wasm.editor_command('meters-reset','');log('DSP off');}
      else throw new Error(`Unknown host command: ${command}`);
    }catch(e){log(`Audio error: ${e.message??e}`);}finally{busy=false;}})();
  }
};
export function attachEditor(api,{libraries=[],embedded=[]}={}) {
  wasm=api;
  initialExample=globalThis.location?new URL(location.href).searchParams.get('example'):null;
  // Browsers may suspend automatic startup until the first user gesture.
  for(const type of ['pointerdown','keydown'])document.addEventListener(type,resumeAudio,{capture:true});
  extraLibraries=libraries.map(base=>new URL(base,document.baseURI));
  embeddedLibraries=embedded;
  const command=(name,arg='')=>wasm.editor_command(name,arg);
  const canvasClipboard=()=>wasm.editor_canvas_focused()&&command('editing')==='true';
  for(const type of ['copy','cut','paste'])document.addEventListener(type,event=>{
    if(!canvasClipboard()||!event.clipboardData)return;
    try {
      if(type==='paste')command('paste',event.clipboardData.getData('text/plain'));
      else {const source=command(type);if(!source)return;event.clipboardData.setData('text/plain',source);}
      event.preventDefault();event.stopImmediatePropagation();
    }catch(error){event.preventDefault();event.stopImmediatePropagation();log(`Clipboard: ${error.message??error}`);}
  },true);
  globalThis.pd=Object.freeze({command,
    scriptRunActive:run=>run===scriptSchedule.generation,
    scheduleMessage:(delay,receiver,selector,values=[])=>scriptSchedule.schedule(delay,()=>send(receiver,selector,values)),
    start:()=>pdHost.dispatch('start',command('live-document')),stop:()=>pdHost.dispatch('stop',''),
    meters:()=>JSON.parse(command('meters')),
    source:()=>command('source'),snapshot:()=>JSON.parse(command('snapshot')),current:()=>JSON.parse(command('current')),
    load:source=>{currentExample=null;return command('load',source);},enter:index=>command('enter',String(index)),parent:()=>command('parent'),
    examples:async()=>(await musicLibrary()).manifest.examples,openExample,playExample:()=>pdHost.dispatch('play-example',''),
    navigate:id=>command('navigate',String(id)),
    add:(text,x=300,y=150,kind='obj')=>Number(command('add',JSON.stringify({text,x,y,kind}))),
    connect:(from,outlet,to,inlet)=>command('connect',JSON.stringify({from,outlet,to,inlet})),disconnect:index=>command('disconnect',String(index)),
    undo:()=>command('undo'),redo:()=>command('redo'),print:value=>log(typeof value==='string'?value:JSON.stringify(value)),
    select:indices=>command('select',JSON.stringify(indices)),selection:()=>JSON.parse(command('selection')),
    selectAll:()=>command('select-all'),copy:()=>command('copy'),cut:()=>command('cut'),
    paste:source=>command('paste',source??''),duplicate:()=>command('duplicate'),delete:()=>command('delete'),
    nudge:(x,y)=>command('nudge',JSON.stringify([x,y])),
    connectSelection:()=>command('connect-selection'),triggerize:()=>command('triggerize'),tidy:()=>command('tidy'),
    sendFloat:(receiver,value)=>{if(!Number.isFinite(value))throw new Error('Expected finite number');send(receiver,'float',[value]);},
    sendBang:receiver=>send(receiver,'bang'),sendMessage:send,
  });
  setInterval(()=>{if(node&&!busy&&context?.state==='running')node.port.postMessage({type:'arrays'});},250);
}

