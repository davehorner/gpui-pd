import './document-speech.js';
import {folderFiles,zipFolder,saveZip} from './patch-folder.js';
import {arrangementZip,readArrangementZip,mountArrangement,replaceArrangementAssets} from './arrangement.js';
import {registerSessionHost,snapshotSessionFolders,queuePendingAudio,takePendingDocument} from './session-host.js';
import {encodeGroup,decodeGroup,groupZip,readGroupZip} from './group.js';
import {engineModule} from './engine-module-cache.js';
import {createHelpLibrary} from './help-library.js';
import {saveBrowserAudition} from './help-audition.js';
import {fetchWithProgress} from './download-status.js';
import {helpRouteUrl,parseHelpRoute,exampleLinkValue} from './startup.js';
// Browser host for the upstream Pd engine and Rust UI. No package manager,
// bundler, runtime dependency or third-party Pd WASM bundle is used.
import {connectMcpBridge,connectMcpFromLocation} from './mcp-bridge.js';
import {startupMessages} from './music-library.js';
import {captureEditorScreenshot} from './screenshot.js';
import {fullscreenCommand,installWindowFullscreen} from './fullscreen.js';
import {installUserPointer} from './user-pointer.js';
import {createCanvasTouchPan} from './canvas-pan.js';
export class ScriptSchedule {
  constructor(setTimer=setTimeout,clearTimer=clearTimeout){this.setTimer=setTimer;this.clearTimer=clearTimer;this.generation=0;this.pending=new Set();}
  cancel(){this.generation++;for(const timer of this.pending)this.clearTimer.call(globalThis,timer);this.pending.clear();return this.generation;}
  schedule(delay,callback){const generation=this.generation;let timer=this.setTimer.call(globalThis,()=>{this.pending.delete(timer);if(generation===this.generation)callback();},delay);this.pending.add(timer);return timer;}
}
const scriptSchedule=new ScriptSchedule();
const scriptRuns=globalThis[Symbol.for("gpui-pd.script-runs")]??=new Map();
const scriptScope=crypto.randomUUID();scriptRuns.set(scriptScope,scriptSchedule);
let sessionDisposed=false;
let wasm, context, node, pending, busy=false, engineLoaded=false, revision=0;
let removeUserPointer,removeWindowFullscreen;
const windowModeTargets=new Map();
let queuedExample=null;
function drainExample(){
  if(!busy&&queuedExample){const request=queuedExample;queuedExample=null;void openExample(request.id).then(request.resolve,request.reject);}
}
let playbackProfile=null,profileApplied=null;
let libraryPromise,libraryMounted=false,currentExample=null,patchDirectory='/patches',suppressSync=false;
let extraLibraries=[];
const folderSnapshots=new Map();let folderSnapshotId=0;
let embeddedLibraries=[];
let helpLibrary=null;
let helpLoading;
function requestHelp(){
  if(helpLibrary)return Promise.resolve();
  return helpLoading??=(async()=>{
    const response=await fetch(new URL('../help-source.json',import.meta.url));
    if(!response.ok)throw Error('Help settings are unavailable');
    const settings=await response.json();
    const help=await createHelpLibrary({...settings,onMetadata:metadata=>wasm.editor_command('help-metadata',JSON.stringify(metadata))});
    helpLibrary=help;
    if(libraryPromise){const library=await libraryPromise;library.manifest.examples.push(...help.examples);}
    wasm.editor_command('help-examples',JSON.stringify(help.examples));
    wasm.editor_command('help-metadata',JSON.stringify(help.metadata));
  })().catch(error=>{helpLoading=null;wasm.editor_command('event',`Help unavailable: ${error.message}. Open Help or search again to retry.`);});
}


let helpReturnExample=null,currentExampleLink=null;
export function documentContext(){return JSON.stringify({patchDirectory,currentExample});}
export function restoreDocumentContext(text){const state=JSON.parse(text);patchDirectory=state.patchDirectory;currentExample=state.currentExample;}
let helpPlaylistRoute=null;
function updateHelpRoute(visible){
  if(!globalThis.location||!globalThis.history)return;
  const url=new URL(location.href);
  if(visible){
    helpReturnExample=url.searchParams.get('example')??helpReturnExample;
    helpPlaylistRoute=null;
    const route=parseHelpRoute(url.href);
    history.replaceState(history.state,'',helpRouteUrl(url.href,{catalog:true,filters:route.filters,duration:route.duration}));return;
  }else{
    if(!url.searchParams.has('help')&&!url.searchParams.has('catalog'))return;
    for(const key of ['help','search','catalog','play','paused','duration'])url.searchParams.delete(key);
    helpPlaylistRoute=null;
    const example=currentExampleLink??helpReturnExample;
    if(example)url.searchParams.set('example',example);
  }
  history.replaceState(history.state,'',new URL(url.href.replace(/([?&])help=(?=&|#|$)/,'$1help')));
}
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
  const audio=context;
  if(audio&&audio.state!=='closed'&&editorActive&&dspRequested)void audio.resume().then(()=>{if(context===audio&&audio.state==='running'&&engineLoaded)log('DSP on');}).catch(error=>{if(context===audio&&audio.state!=='closed')log(`Audio: ${error.message??error}`);});
}
function suspendAudio(){
  const audio=context;
  if(audio&&audio.state!=='closed')void audio.suspend().then(()=>{if(context===audio){wasm?.editor_command('meters-reset','');log('DSP off');}}).catch(error=>{if(context===audio&&audio.state!=='closed')log(`Audio: ${error.message??error}`);});
}
export function setEditorActive(active){
  editorActive=active;
  if(!active)dspRequested=false;
  if(!active)suspendAudio();
}
function presetKey(file){return `gpui-pd-file-v1:${globalThis.location?.pathname??new URL(globalThis.location?.href??'https://local/').pathname}:${file.sha256}:${file.path}`;}
function restorePresets(files){return files.map(file=>{
  if(file.path.endsWith('.txt')&&file.sha256){try{const saved=globalThis.localStorage?.getItem(presetKey(file));if(saved!==null&&saved!==undefined&&saved.length<=131072)return {...file,bytes:new TextEncoder().encode(saved)};}catch{}}
  return file;
});}
function post(message){if(message.type==='sync'){if(suppressSync)return;message.document={...message.document,directory:patchDirectory};}if(engineLoaded)node.port.postMessage(message);else queuePendingAudio(outgoing,message);}
function flush(){for(const message of outgoing)node.port.postMessage(message);outgoing=[];}
const log=text=>{console.log(text);queueMicrotask(()=>{try{wasm?.editor_command('event',String(text));}catch(error){console.error(error);}});};
const scriptLog=text=>{console.log(text);queueMicrotask(()=>{try{wasm?.editor_command('script-event',String(text));}catch(error){console.error(error);}});};
function waitFor(type){
  return new Promise((resolve,reject)=>{
    const timer=setTimeout(()=>{pending=null;reject(new Error(`Timed out waiting for Pd ${type}`));},20000);
    pending={type,resolve:()=>{clearTimeout(timer);pending=null;resolve();},reject:error=>{clearTimeout(timer);pending=null;reject(error);}};
  });
}
async function initAudio(){
  if(context?.state==='closed'){context=null;node=null;engineLoaded=false;libraryMounted=false;}
  if(context)return;
  context=new AudioContext();resumeAudio();
  try {
    const {wasmModule,workletUrl}=await engineModule();
    if(!context.audioWorklet)throw new Error('AudioWorklet unavailable');
    await context.audioWorklet.addModule(workletUrl);
    const ready=waitFor('ready');
    libraryMounted=false;node=new AudioWorkletNode(context,'upstream-pure-data',{numberOfInputs:0,numberOfOutputs:1,outputChannelCount:[2],processorOptions:{wasmModule}});
    node.port.onmessage=({data})=>{if(sessionDisposed)return;
      if(data.type==='folder-snapshot'){const request=folderSnapshots.get(data.id);if(request){folderSnapshots.delete(data.id);clearTimeout(request.timer);if(data.error)request.reject(Error(data.error));else request.resolve(data.files);}}
      else if(data.type==='help-capture'){void saveBrowserAudition(data.report,data.capture);}
      else if(data.type==='session-loaded')confirmSessionGraph(data);
      else if(data.type==='error'){globalThis.visibleDaveCheck?.('audio','Audio error · PD graph failed');log(`Pd error: ${data.text}`);pending?.reject(new Error(data.text));}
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
    await ready;globalThis.visibleDaveCheck?.('audio','PD worklet ready');outputGain=context.createGain();outputGain.gain.value=outputMuted?0:outputVolume;node.connect(outputGain);outputGain.connect(context.destination);
  } catch(error){globalThis.visibleDaveCheck?.('audio','Audio error · PD worklet failed to start');const audio=context;context=null;node=null;engineLoaded=false;libraryMounted=false;await audio?.close().catch(()=>{});throw error;}
}
let sessionLayout,followingGeneration,followingLoad,latestPlayback,sessionDocument=false;
let sessionGraph,sessionRevision=0;
function commitSessionGraph(){
  if(!sessionDocument||!engineLoaded||!node||busy)return;
  const document=JSON.parse(wasm.editor_command('live-document',''));
  if(document.scope)return;
  const layout=wasm.playbackLayout(document);
  if(!layout||layout[0]===sessionGraph)return;
  // Re-open structural revisions from the committed editor source. A sync
  // queued during example startup can otherwise leave the old DSP graph live.
  sessionLayout=null;
  const request=++sessionRevision;
  node.port.postMessage({type:'session-load',request,layout,document:{...document,directory:'/patches'}});
}
function confirmSessionGraph(data){
  if(!sessionDocument||data.request!==sessionRevision)return;
  sessionLayout=data.layout;
  sessionGraph=sessionLayout[0];
  globalThis.visibleDaveCheck?.('graph','Worklet · '+data.nodes+' nodes · '+data.wires+' wires');
  sendPlayback();
}
async function followPlayback(packet){
  latestPlayback={...packet,received:performance.now()};
  if(followingLoad)return;
  // A new selection can arrive while the library or the previous patch loads.
  // Re-read the latest checkpoint before opening and after each awaited load.
  followingLoad=true;
  try {
    while(latestPlayback){
      const {frame}=latestPlayback;
      if(!frame.example || (engineLoaded && currentExample?.id===frame.example &&
          followingGeneration===frame.generation))break;
      if(!frame.running || (engineLoaded&&!currentExample&&!sessionDocument))return;
      const library=await musicLibrary();
      if(!latestPlayback) return;
      const next=latestPlayback.frame;
      if(next.example!==frame.example || next.generation!==frame.generation || !next.running)continue;
      const example=library.manifest.examples.find(e=>e.id===frame.example);
      if(!example||!library.files.some(file=>file.path==='/pd/'+example.path))return;
      await openExample(example.id);
      if(!latestPlayback || !engineLoaded || currentExample?.id!==example.id)return;
      followingGeneration=frame.generation;
    }
  } finally {followingLoad=false;}
  sendPlayback();
}
function sendPlayback(){
  const current=latestPlayback;
  if(!current||!engineLoaded||!sessionLayout||current.frame.layout!==sessionLayout[0]||
     (current.frame.example??null)!==(currentExample?.id??null))return;
  const slots=sessionLayout[1];
  const events=[...current.frame.baseline,...current.frame.events]
    .filter(e=>slots[e.slot]!=null).map(e=>({...e,receiver:'__gpui_in_'+slots[e.slot]}));
  node.port.postMessage({type:'session-playback',events,generation:current.frame.generation,
    running:current.frame.running,ms:current.frame.ms+(current.frame.running?current.age+performance.now()-current.received:0)});
}
async function loadPatch(document){
  document=takePendingDocument(outgoing,document);
  const loaded=waitFor('loaded');
  node.port.postMessage({type:'load',document:{...document,directory:patchDirectory}});await loaded;engineLoaded=true;flush();
  sessionLayout=wasm.playbackLayout(document);
  wasm.sessionFeedReady(true);
}
async function musicLibrary(){
  if(!libraryPromise)libraryPromise=(async()=>{
    const base=new URL('../library/',import.meta.url);
    const response=await fetch(new URL('manifest.json',base));if(!response.ok)throw new Error('Music library manifest is unavailable');
    const manifest=await response.json();const totalBytes=manifest.files.reduce((end,file)=>Math.max(end,file.offset+file.length),0);const assets=await fetchWithProgress(new URL('assets.bin',base),{label:'Loading bundled examples',totalBytes});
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
    if(helpLibrary){manifest.examples.push(...helpLibrary.examples);files.push(...helpLibrary.files);}
    return {manifest,files};
  })().catch(error=>{libraryPromise=null;throw error;});
  return libraryPromise;
}
function playExample(document){
  node.port.postMessage({type:'music-level',value:0.55});
  for(const message of startupMessages(currentExample,document))post(message);
}
async function openExample(id){
  // Startup/audio initialization can still be in flight when a deep link or
  // selection arrives. Retain the latest selection instead of discarding it.
  if(busy)return new Promise((resolve,reject)=>{queuedExample?.resolve();queuedExample={id,resolve,reject};});
  busy=true;
  dspRequested=true;
  try{
    await initAudio();await context.suspend();
    let library=await musicLibrary();const example=library.manifest.examples.find(example=>example.path===id||example.path.split('/').at(-1)===id||example.id===id);if(!example)throw new Error('Unknown music example');
    const candidate=library.files.find(file=>file.path==='/pd/'+example.path);
    if(helpLibrary&&await helpLibrary.ensure(example,{source:candidate?new TextDecoder().decode(candidate.bytes):'',files:library.files})){
      // The core/host assets are already resident. Merge the newly verified help
      // files without fetching those assets again (including while offline).
      library.files=[...new Map([...library.files,...helpLibrary.files].map(file=>[file.path,file])).values()];
      libraryMounted=false;
    }
    if(!libraryMounted){const mounted=waitFor('assets-ready');node.port.postMessage({type:'assets',files:restorePresets(library.files)});await mounted;libraryMounted=true;}
    const file=library.files.find(file=>file.path==='/pd/'+example.path);if(!file)throw new Error('Example source is unavailable');
    sessionDocument=false;sessionGraph=undefined;sessionRevision++;globalThis.visibleDaveCheck?.('graph','Bundled example');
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
    if(!new URL(import.meta.url).searchParams.has('pd-session')&&globalThis.location&&globalThis.history){
      currentExampleLink=exampleLinkValue(example,library.manifest.examples);
      const isHelp=(example.category??'').startsWith('Help');
      let url;
      if(helpPlaylistRoute&&(helpPlaylistRoute.help===example.id||[example.id,example.path,example.path.split('/').at(-1)].includes(helpPlaylistRoute.example)))url=helpRouteUrl(location.href,helpPlaylistRoute);
      else if(isHelp){helpPlaylistRoute=null;url=helpRouteUrl(location.href,{help:example.id});}
      else{helpPlaylistRoute=null;url=helpRouteUrl(location.href,{});url.searchParams.set('example',currentExampleLink);}
      history.replaceState(history.state,'',url);
    }
  }catch(error){log(`Music example: ${error.message??error}`);}finally{busy=false;suppressSync=false;drainExample();}
}
// Embedded app startup can race the initial editor document's audio setup.
// Explicit callers can await it rather than dropping their example request.
export async function openEditorExample(id){
  const deadline=Date.now()+30000;
  while(busy){if(Date.now()>deadline)throw new Error('Timed out waiting for editor startup');await new Promise(resolve=>setTimeout(resolve,20));}
  if(engineLoaded&&currentExample&&[currentExample.id,currentExample.path,currentExample.path.split('/').at(-1)].includes(id))return;
  await openExample(id);
  if(!engineLoaded||!currentExample||![currentExample.id,currentExample.path,currentExample.path.split('/').at(-1)].includes(id))throw new Error('The requested Pd example did not load');
}
function send(receiver,selector,values=[]){
  if(!node&&!dspRequested)throw new Error('Start DSP before using a control');
  post({type:'message',receiver,selector,values});
}
// Preserve touch movement over Pd sliders and arrays; surrounding space still scrolls.
const capturedTouches=new Map();let lastTouch;
const touchCanvasRect=()=>document.querySelector?.('canvas')?.getBoundingClientRect?.()??{left:0,top:0};
const touchPan=createCanvasTouchPan({
  view:()=>{try{const view=JSON.parse(wasm?.editor_command('canvas-view',''));const rect=touchCanvasRect();return {...view,origin:[view.origin[0]+rect.left,view.origin[1]+rect.top]};}catch{return null;}},
  pan:(delta,scale,anchor,basis)=>wasm.editor_command('canvas-gesture',JSON.stringify({delta,scale,anchor,basis})),
  cancel:touches=>{
    wasm.editor_pointer?.(3,0,0,1);capturedTouches.clear();lastTouch=null;
    // Cancel GPUI's single-finger recognizer before owning both contacts.
    if(globalThis.PointerEvent)for(const touch of touches){const event=new PointerEvent('pointercancel',{pointerId:touch.id,pointerType:'touch',clientX:touch.x,clientY:touch.y,bubbles:true,cancelable:true});event.gpuiPanCancel=true;touch.target?.dispatchEvent?.(event);}
  },
});
for(const [eventName,phase]of [['pointerdown',0],['pointermove',1],['pointerup',2],['pointercancel',3]])document.addEventListener(eventName,event=>{
  if(event?.pointerType!=='touch'||event.gpuiPanCancel)return;
  if(touchPan(event,phase)){event.preventDefault();event.stopImmediatePropagation();return;}
  const rect=touchCanvasRect(),x=event.clientX-rect.left,y=event.clientY-rect.top;
  if(phase===0&&wasm?.editor_control_hit?.(x,y)){
    resumeAudio();
    const now=event.timeStamp;const clicks=lastTouch&&now-lastTouch.time<400&&Math.hypot(event.clientX-lastTouch.x,event.clientY-lastTouch.y)<12?2:1;
    capturedTouches.set(event.pointerId,clicks);lastTouch=clicks===2?null:{time:now,x:event.clientX,y:event.clientY};event.target.setPointerCapture?.(event.pointerId);
  }
  const clicks=capturedTouches.get(event.pointerId);if(!clicks)return;
  event.preventDefault();event.stopImmediatePropagation();wasm.editor_pointer(phase,x,y,clicks);
  if(phase>=2){capturedTouches.delete(event.pointerId);event.target.releasePointerCapture?.(event.pointerId);}
},{capture:true,passive:false});
export async function snapshotFolderFiles(){
 if(!node||!engineLoaded)return [];
 const id=++folderSnapshotId;return new Promise((resolve,reject)=>{const timer=setTimeout(()=>{folderSnapshots.delete(id);reject(Error('Timed out reading companion files'));},20000);folderSnapshots.set(id,{resolve,reject,timer});node.port.postMessage({type:'folder-snapshot',id,directory:patchDirectory});});
}
async function collectWorkspaceAssets(arrangement){
 const exported=structuredClone(arrangement),library=await musicLibrary(),all=restorePresets(library.files);const runtime=await snapshotSessionFolders(arrangement.panes.map(p=>p.key));const groups=new Map();let next=Math.max(-1,...exported.folders.map(f=>f.id))+1;
 const equal=(a,b)=>a.size===b.size&&[...a].every(([path,bytes])=>{const other=b.get(path);return other&&bytes.length===other.length&&bytes.every((v,i)=>v===other[i]);});
 for(const folder of [...exported.folders]){if(!folder.context)continue;const context=JSON.parse(folder.context);if(!context?.patchDirectory)continue;const prefix=context.patchDirectory.replace(/\/$/,'')+'/';const base=new Map();
  for(const file of all)if(file.path.startsWith(prefix))base.set(file.path.slice(prefix.length),file.bytes);groups.set(folder.id,base);const variants=[{id:folder.id,files:base}];
  for(const session of runtime){if(JSON.parse(session.context??'null')?.patchDirectory!==context.patchDirectory)continue;const files=new Map(base);
   for(const file of session.files){if(!file.path.startsWith(prefix))continue;const path=file.path.slice(prefix.length);if(path==='main.pd')continue;files.set(path,file.bytes);}
   let variant=variants.find(v=>equal(v.files,files));if(!variant){variant={id:next++,files};variants.push(variant);groups.set(variant.id,files);exported.folders.push({id:variant.id,context:null});}
   const pane=exported.panes.find(p=>p.key===session.pane);if(pane)for(const d of pane.documents)if(d.folder===folder.id)d.folder=variant.id;
  }
 }
 const used=new Set(exported.panes.flatMap(p=>p.documents.map(d=>d.folder)));exported.folders=exported.folders.filter(f=>used.has(f.id));const assets=[];
 for(const[id,files]of groups)if(used.has(id))for(const[path,bytes]of files)assets.push({path:id+'/'+path,bytes});
 return {exported,assets};
}
export async function saveArrangementArchive(arrangement){
 const {exported,assets}=await collectWorkspaceAssets(arrangement); const result=await saveZip(arrangementZip(exported,assets),'arrangement.pdarr.zip');log(`Saved arrangement: ${result.name??'arrangement.pdarr.zip'} (${exported.panes.reduce((n,p)=>n+p.documents.length,0)} documents)`);return result;
}
export async function openArrangementArchive(bytes,{replace=false}={}){
 const bundle=readArrangementZip(bytes);bytes=null;const command=wasm.workspace_command??wasm.editor_command;
 if(!replace){const current=JSON.parse(command('arrangement',JSON.stringify({action:'snapshot'})));if(current.panes.some(p=>p.documents.some(d=>d.dirty))&&!globalThis.confirm('Replace current arrangement? Changes not saved in an arrangement will be lost.'))return {cancelled:true};}
 const root='/pd/arrangements/'+crypto.randomUUID();const mounted=mountArrangement(bundle,root,true);const pack=[];let length=0;const manifest={examples:[],files:mounted.files.map(file=>{const entry={path:file.path,offset:length,length:file.bytes.length};length+=file.bytes.length;pack.push(file.bytes);return entry;})};const data=new Uint8Array(length);let at=0;for(const part of pack){data.set(part,at);at+=part.length;}
 // Session hosts share this embedded-library list; new worklets see imported assets immediately.
 const library=await musicLibrary();const rollback=replaceArrangementAssets(embeddedLibraries,library,{manifest,bytes:data},mounted.files);libraryMounted=false;
 try{command('arrangement',JSON.stringify({action:'import',arrangement:mounted.arrangement,replace:true}));}catch(error){rollback();throw error;}return {restoring:true,documents:mounted.arrangement.panes.reduce((n,p)=>n+p.documents.length,0)};
}
export async function saveGroupArchive(snapshot){
 const {exported,assets}=await collectWorkspaceAssets(snapshot.workspace);
 const delivered=(await musicLibrary()).files.filter(f=>!/^\/pd\/(arrangements|groups)\//.test(f.path));
 const encoded=await encodeGroup({...snapshot,workspace:exported},assets,delivered);
 const result=await saveZip(groupZip(encoded),'Group.pd-group.zip');log(`Saved Group: ${result.name??'Group.pd-group.zip'}`);return result;
}
export async function openGroupArchive(bytes,{replace=false}={}){
 const archive=readGroupZip(bytes);bytes=null;const library=await musicLibrary();
 const decoded=await decodeGroup(archive.manifest,archive.blobs,library.files.filter(f=>!/^\/pd\/(arrangements|groups)\//.test(f.path)));
 const command=wasm.workspace_command??wasm.editor_command;
 if(!replace){const current=JSON.parse(command('session',''));if(current.documents.some(d=>d.name.endsWith(' *'))&&!globalThis.confirm('Open Group? Replace the open documents and unsaved changes?'))return {cancelled:true};}
 const root='/pd/groups/'+crypto.randomUUID();
 const mounted=mountArrangement({arrangement:decoded.workspace,files:new Map(decoded.files.map(f=>['arrangement/assets/'+f.path,f.bytes]))},root,true);
 const pack=[];let length=0;const manifest={examples:[],files:mounted.files.map(f=>{const r={path:f.path,offset:length,length:f.bytes.length};length+=f.bytes.length;pack.push(f.bytes);return r;})};
 const data=new Uint8Array(length);let at=0;for(const b of pack){data.set(b,at);at+=b.length;}
 const rollback=replaceArrangementAssets(embeddedLibraries,library,{manifest,bytes:data},mounted.files);libraryMounted=false;
 try{command('group',JSON.stringify({action:'import',workspace:mounted.arrangement,bases:decoded.bases,id:decoded.id,name:decoded.name,replace:true}));}catch(error){rollback();throw error;}
 return {restoring:true,id:decoded.id};
}
export const editorHost={
  documentContext,restoreDocumentContext,levels:readEditorLevels,mute:setEditorMute,volume:setEditorVolume,
  dispatch(command,argument){
    if(sessionDisposed)return;
    if(command==='session-document'){
      sessionDocument=true;
      queueMicrotask(()=>{try{commitSessionGraph();}catch(e){log(String(e));}});
      // A session can replace a stopped editor or join after an empty canvas.
      dspRequested=true;
      resumeAudio();
      return;
    }
    if(command==='session-local'){
      sessionDocument=false;sessionGraph=undefined;sessionRevision++;latestPlayback=null;
      return;
    }
    if(command==='session-detach'){
      followingGeneration=undefined;latestPlayback=null;
      node?.port.postMessage({type:'session-detach'});return;
    }
    if(command==='session-playback'){void followPlayback(JSON.parse(argument)).catch(e=>log(String(e)));return;}
    if(command==='release-session'){wasm.sessionFeedReady(false);if(node){node.port.onmessage=null;node.disconnect();}void context?.close();node=null;context=null;engineLoaded=false;outgoing=[];return;}
    if(command==='group-save'){return saveGroupArchive(JSON.parse(argument)).catch(error=>{log(`error: Save Group: ${error.message??error}`);throw error;});}
    if(command==='arrangement-save'){return saveArrangementArchive(JSON.parse(argument)).catch(error=>{log(`error: Save Arrangement: ${error.message??error}`);throw error;});}
    if(command==='group-open'||command==='arrangement-open'){
      const openArchive=command==='group-open'?openGroupArchive:openArrangementArchive;
      if(globalThis.PdDeviceWindow?.openArrangement){
        if(globalThis.__gpuiPdArrangementPicking)throw Error('An arrangement picker is already open');globalThis.__gpuiPdArrangementPicking=true;
        const chunks=[];globalThis.__gpuiPdArrangementReceive=message=>{try{
          if(message.part){const binary=atob(message.part);chunks.push(Uint8Array.from(binary,c=>c.charCodeAt(0)));return;}
          globalThis.__gpuiPdArrangementPicking=false;delete globalThis.__gpuiPdArrangementReceive;
          if(message.error)throw Error(message.error);if(message.cancelled)return;
          if(message.done){const length=chunks.reduce((n,c)=>n+c.length,0),bytes=new Uint8Array(length);let at=0;for(const c of chunks){bytes.set(c,at);at+=c.length;}chunks.length=0;void openArchive(bytes).catch(error=>log(`error: Open Arrangement: ${error.message??error}`));}
        }catch(error){globalThis.__gpuiPdArrangementPicking=false;log(`error: Open Arrangement: ${error.message??error}`);}};
        globalThis.PdDeviceWindow.openArrangement();return;
      }
      const input=document.createElement('input');input.type='file';input.accept='.pdarr,.zip';input.hidden=true;document.body.append(input);input.addEventListener('cancel',()=>input.remove(),{once:true});input.onchange=async()=>{try{if(input.files[0])await openArchive(await input.files[0].arrayBuffer());}catch(error){log(`error: Open Arrangement: ${error.message??error}`);}finally{input.remove();}};input.click();return;
    }
    if(command==='playback-profile'){
      playbackProfile=JSON.parse(argument);
      if(!playbackProfile.id&&['Session.pd','patch.pd'].includes(playbackProfile.name)){
        sessionDocument=playbackProfile.name==='Session.pd';sessionGraph=undefined;sessionRevision++;currentExample=null;profileApplied=null;followingGeneration=undefined;latestPlayback=null;
      }
      return;
    }
    if(command==='window-mode-target'){const target=JSON.parse(argument);windowModeTargets.set(target.id,target);return;}
    if(command==='help-load'){void requestHelp();return;}
    if(command==='help-catalog-view'){updateHelpRoute(argument==='true');return;}
    if(command==='help-playlist-route'){
      helpPlaylistRoute={...JSON.parse(argument),catalog:true,play:true};
      if(globalThis.location&&globalThis.history)history.replaceState(history.state,'',helpRouteUrl(location.href,helpPlaylistRoute));return;
    }
    if(command==='help-audition-begin'){const value=JSON.parse(argument);post({type:'help-capture-begin',seconds:value.seconds});return;}
    if(command==='help-audition-save'){const report=JSON.parse(argument);if(node&&engineLoaded)post({type:'help-capture-finish',report});else void saveBrowserAudition(report,null);return;}
    if(command==='test-assets'){const bundle=JSON.parse(argument);embeddedLibraries.splice(0,embeddedLibraries.length,...embeddedLibraries.filter(library=>!library.manifest.examples.some(example=>example.id==='test-gop-arrays')));embeddedLibraries.push({manifest:bundle.manifest,bytes:Uint8Array.from(bundle.bytes)});libraryPromise=null;libraryMounted=false;return;}
    if(command==='example'){initialExample=null;return openExample(argument);}
    if(command==='start'&&initialExample){const example=initialExample;initialExample=null;void openExample(example);return;}
    if(command==='play-example'){
      if(!currentExample||!node||busy){log('Choose a music example first.');return;}
      dspRequested=true;
      queueMicrotask(()=>{try{playExample(JSON.parse(wasm.editor_command('live-document','')));void context.resume().then(()=>log('DSP on')).catch(error=>log(`Playback: ${error.message??error}`));}catch(error){log(`Playback: ${error.message??error}`);}});return;
    }
    if(command==='view-adopt'){post({type:'view-adopt',document:JSON.parse(argument)});return;}
    if(command==='sync'){
      const document=JSON.parse(argument);
      post({type:'sync',document,revision:++revision});
      // A bundled loadbang can create controls after the initial worklet load.
      if(engineLoaded&&!suppressSync&&!document.scope){
        const previous=sessionLayout;
        sessionLayout=wasm.playbackLayout(document);
        if(!followingLoad&&previous?.[0]!==sessionLayout?.[0])sendPlayback();
      }
      return;
    }
    if(command==='stop'){
      scriptSchedule.cancel();dspRequested=false;
      suspendAudio();
      return;
    }
    if(command==='script'){
      const run=scriptSchedule.cancel();
      const guarded=`const console=Object.freeze(Object.fromEntries(["log","info","warn","error"].map(name=>[name,(...values)=>globalThis.pd.print(values.map(v=>typeof v==='string'?v:JSON.stringify(v)).join(' '))])));\nif (globalThis[Symbol.for("gpui-pd.script-runs")]?.get(${JSON.stringify(scriptScope)})?.generation!==${run}) throw new Error("Script cancelled");\n${argument}`;
      const url=URL.createObjectURL(new Blob([guarded],{type:'text/javascript'}));
      import(url).catch(e=>{if(run===scriptSchedule.generation)scriptLog(`JavaScript: ${e.message??e}`);}).finally(()=>URL.revokeObjectURL(url));return;
    }
    if(command==='view-refresh'){post({type:'view',id:Number(argument),refresh:true});return;}
    if(command==='view'){post({type:'view',id:Number(argument)});return;}
    if(command==='message'){const m=typeof argument==='string'?JSON.parse(argument):argument;try{send(m.receiver,m.selector,m.values);}catch(e){log(e.message);}return;}
    if(command==='assist-asset'){
      const request=JSON.parse(argument);
      void musicLibrary().then(({files})=>{
        const file=files.find(f=>f.path==='/pd/app/'+request.file);
        if(!file)throw Error('Bundled assist asset is unavailable');
        const recording=JSON.parse(new TextDecoder().decode(file.bytes));
        wasm.editor_command('assist',JSON.stringify({action:'load',recording}));
        if(request.play)wasm.editor_command('assist',JSON.stringify({action:'play'}));
      }).catch(error=>wasm.editor_command('status',JSON.stringify({text:'Assist: '+(error.message??error)})));
      return;
    }
    if(command==='assist-save'){
      queueMicrotask(()=>{const url=URL.createObjectURL(new Blob([argument],{type:'application/json'}));const a=document.createElement('a');a.href=url;a.download='tour.assist.json';a.click();setTimeout(()=>URL.revokeObjectURL(url),1000);});return;
    }
    if(command==='assist-open'){
      const input=document.createElement('input');input.type='file';input.accept='.json';
      input.onchange=async()=>{try{if(input.files[0])wasm.editor_command('assist',JSON.stringify({action:'load',recording:JSON.parse(await input.files[0].text())}));}catch(e){log(`Open assist failed: ${e.message??e}`);}};input.click();return;
    }
    if(command==='save-patch-folder'){
      const request=JSON.parse(argument),directory=patchDirectory;
      return (async()=>{try{
        const library=await musicLibrary();let runtime=[];
        if(node&&engineLoaded){const id=++folderSnapshotId;runtime=await new Promise((resolve,reject)=>{const timer=setTimeout(()=>{folderSnapshots.delete(id);reject(Error('Timed out reading patch companion files'));},20000);folderSnapshots.set(id,{resolve,reject,timer});node.port.postMessage({type:'folder-snapshot',id,directory});});}
        const files=folderFiles(restorePresets(library.files),directory,request.name,request.source,runtime);
        const folder=request.name.replace(/\.pd$/i,'')||'patch';const result=await saveZip(zipFolder(files,folder),folder+'.zip');
        log(`${result.pending?'Choose where to save patch folder':'Saved patch folder'}: ${result.name??folder+'.zip'} (${files.length} files)`);
        return {files:files.length,...result};
      }catch(error){log(`error: Save Patch Folder: ${error.message??error}`);throw error;}})();
    }
    if(command==='save'){
      queueMicrotask(()=>{const url=URL.createObjectURL(new Blob([argument],{type:'text/plain'}));const a=document.createElement('a');a.href=url;a.download=wasm.editor_command('title','');a.click();setTimeout(()=>URL.revokeObjectURL(url),1000);});return;
    }
    if(command==='open'){
      const input=document.createElement('input');input.type='file';input.accept='.pd';
      input.onchange=async()=>{try{if(input.files[0]){wasm.editor_command('documents',JSON.stringify({action:'open',source:await input.files[0].text(),name:input.files[0].name,context:JSON.stringify({patchDirectory:'/patches',currentExample:null})}));log(`Opened ${input.files[0].name}.`);}}catch(e){log(`Open failed: ${e.message??e}`);}};input.click();return;
    }
    if(busy){log('Pd is loading; please wait.');return;}busy=true;
    return (async()=>{try{
      if(command==='resume'){dspRequested=true;await initAudio();resumeAudio();}
      else if(command==='start'){
        dspRequested=true;const document=JSON.parse(argument);await initAudio();
        const library=await musicLibrary();
        if(!libraryMounted){const mounted=waitFor('assets-ready');node.port.postMessage({type:'assets',files:restorePresets(library.files)});await mounted;libraryMounted=true;}
        const example=playbackProfile&&library.manifest.examples.find(e=>e.id===playbackProfile.id||e.path.split('/').at(-1)===playbackProfile.name);
        if(!engineLoaded)await loadPatch(document);else post({type:'sync',document,revision:++revision});
        if(example&&profileApplied!==example.id){currentExample=example;playExample(document);profileApplied=example.id;}
        resumeAudio();
      }
      else throw new Error(`Unknown host command: ${command}`);
    }catch(e){log(`Audio error: ${e.message??e}`);throw e;}finally{busy=false;drainExample();if(sessionDocument)commitSessionGraph();}})();
  }
};
function windowFullscreenCommand(argument=''){
 return fullscreenCommand(argument,globalThis,{
  get:()=>JSON.parse(wasm.editor_command('chrome','')).fullscreen_controls,
  set:value=>wasm.editor_command('chrome',JSON.stringify({fullscreen_controls:value}))
 });
}
export function attachEditor(api,{libraries=[],embedded=[],help=null,mcpEnabled=true,session=false,pane=0}={}) {
  const localCommands=new Set(['event','script-event','meters-reset','engine-loaded','meter-feedback','feedback','array-feedback','gop-feedback','load','sample-info','view-update','view-feedback','live-document','run-patch-script']);
  wasm={...api,playbackLayout:doc=>session?null:JSON.parse(api.editor_command('session-playback-layout',JSON.stringify(doc))||'null'),sessionFeedReady:loaded=>{
    if(!session)api.editor_command('session-feed-ready',loaded?'1':'0');
  },workspace_command:api.editor_command,editor_command:(command,argument='')=>api.editor_pane_command&&(session||localCommands.has(command))?api.editor_pane_command(pane,command,argument):api.editor_command(command,argument)};
  extraLibraries=libraries.map(base=>new URL(base,document.baseURI));embeddedLibraries=embedded;helpLibrary=help;
  if(session){for(const type of ['pointerdown','keydown'])document.addEventListener(type,resumeAudio,{capture:true});return;}
  registerSessionHost(api,{libraries,embedded,help},import.meta.url,async()=>({pane:0,context:documentContext(),files:await snapshotFolderFiles()}));globalThis.pdHost=editorHost;
  removeWindowFullscreen?.();
  const removeModes=[0,1,2,3].map(id=>installWindowFullscreen(document,()=>{
    const target=windowModeTargets.get(id);if(!target)return null;
    try{if(JSON.parse(wasm.editor_command('fullwindow','')).control_menu!=='fullwindow-maximize')return null;}catch{return null;}
    const canvas=document.querySelector('canvas');if(!canvas)return null;const bounds=canvas.getBoundingClientRect(),[vw,vh]=target.viewport,[x,y,w,h]=target.rect;
    return [bounds.left+x*bounds.width/vw,bounds.top+y*bounds.height/vh,w*bounds.width/vw,h*bounds.height/vh];
  },()=>{
    const target=windowModeTargets.get(id);
    if(target.fullscreen)void windowFullscreenCommand(JSON.stringify({enabled:true,fullscreen_controls:target.controls})).catch(error=>log(`Fullscreen: ${error.message??error}`));
    else void windowFullscreenCommand('false').then(()=>wasm.editor_command('chrome',JSON.stringify({fullwindow:true,fullwindow_controls:target.controls}))).catch(error=>log(`Fullwindow: ${error.message??error}`));
  }));
  removeWindowFullscreen=()=>removeModes.forEach(remove=>remove());

  removeUserPointer?.();removeUserPointer=installUserPointer(wasm);
  mcpAllowed=mcpEnabled;
  wasm.configure_mcp?.(mcpAllowed);
  mcpBridge?.disconnect();mcpBridge=mcpAllowed?connectMcpFromLocation(mcpCommand,globalThis.location,mcpStatus):null;
  initialExample=globalThis.location&&!['help','catalog'].some(key=>new URL(location.href).searchParams.has(key))?new URL(location.href).searchParams.get('example'):null;
  // Browsers may suspend automatic startup until the first user gesture.
  for(const type of ['pointerdown','keydown'])document.addEventListener(type,resumeAudio,{capture:true});
  extraLibraries=libraries.map(base=>new URL(base,document.baseURI));
  embeddedLibraries=embedded;helpLibrary=help;
  const command=(name,arg='')=>name==='fullscreen'?windowFullscreenCommand(arg):api.editor_command(name,arg);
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
    fullwindow:options=>JSON.parse(command('fullwindow',options===undefined?'':JSON.stringify(options))),
    fullscreen_controls:async (enabled=true)=>JSON.parse(await command("fullscreen",JSON.stringify({enabled,fullscreen_controls:true}))),
    fullscreen:async enabled=>JSON.parse(await command('fullscreen',enabled===undefined?'':JSON.stringify(enabled))),
    chrome:options=>JSON.parse(command('chrome',options===undefined?'':JSON.stringify(options))),
    sidebar:options=>JSON.parse(command('sidebar',options===undefined?'':JSON.stringify(typeof options==='boolean'?{visible:options}:options))),
    status:()=>JSON.parse(command('status')),
    sourceLine:line=>JSON.parse(command('source-line',line===undefined?'state':String(line))),
    assist:options=>JSON.parse(command('assist',options===undefined?'':JSON.stringify(options))),
    group:(options={})=>{const result=command("group",JSON.stringify(options));try{return JSON.parse(result);}catch{return result;}},
    saveGroup:()=>command("group",JSON.stringify({action:"save"})),
    exportGroup:()=>command("group",JSON.stringify({action:"export"})),
    openGroup:()=>command("group",JSON.stringify({action:"open"})),
    openGroupBytes:(bytes,options={})=>openGroupArchive(bytes,options),
    arrangement:(options={})=>{const result=command('arrangement',JSON.stringify(options));try{return JSON.parse(result);}catch{return result;}},
    saveArrangement:()=>command('arrangement',JSON.stringify({action:'save'})),
    openArrangement:()=>command('arrangement',JSON.stringify({action:'open'})),
    openArrangementBytes:(bytes,options={})=>openArrangementArchive(bytes,options),
    savePatchFolder:(options={})=>command('save-patch-folder',JSON.stringify(options)),
    documentSpeech:(document,options={})=>JSON.parse(command('document-command',JSON.stringify({document,action:'speech',argument:JSON.stringify(options)}))),
    speech:options=>JSON.parse(command('speech',options===undefined?'':JSON.stringify(options))), stopAssistant:()=>command('assistant-stop'),
    reference:options=>JSON.parse(command('agent-reference',options===undefined?'':JSON.stringify(options))),
    fit:()=>JSON.parse(command('canvas-view','fit')), unfit:()=>JSON.parse(command('canvas-view','unfit')), canvasView:()=>JSON.parse(command('canvas-view','')),
    setStatus:(text,options={})=>JSON.parse(command('status',JSON.stringify({...options,text,progress:options.progress??null}))),
    dock:options=>JSON.parse(command('dock',options===undefined?'':JSON.stringify(options))),
    scheduleCommand:(delay,name,argument='')=>{if(!Number.isInteger(delay)||delay<0||delay>60000||!['sidebar','status','chrome','dock','menu','catalog','help','canvas-view','agent-pointer','session'].includes(name))throw Error('Expected a UI command and delay 0..60000 ms');return scriptSchedule.schedule(delay,()=>command(name,typeof argument==='string'?argument:JSON.stringify(argument)));},
    scriptRunActive:run=>run===scriptSchedule.generation,
    scheduleMessage:(delay,receiver,selector,values=[])=>scriptSchedule.schedule(delay,()=>send(receiver,selector,values)),
    start:()=>command('start'),stop:()=>command('stop'),
    meters:()=>JSON.parse(command('meters')),
    source:()=>command('source'),snapshot:()=>JSON.parse(command('snapshot')),current:()=>JSON.parse(command('current')),
    menu:(options={})=>JSON.parse(command('menu',JSON.stringify(options))),
    catalog:(options={})=>JSON.parse(command('catalog',JSON.stringify(options))),
    help:(options={})=>JSON.parse(command('help',JSON.stringify(options))),
    scratch:(options={})=>JSON.parse(command('session',JSON.stringify({...options,action:'scratch'}))),
    session:options=>JSON.parse(command('session',options===undefined?'':JSON.stringify(options))),
    splitView:options=>JSON.parse(command('split-view',options===undefined?'':JSON.stringify(options))),
    documents:options=>JSON.parse(command('documents',options===undefined?'':JSON.stringify(options))),
    load:source=>{currentExample=null;return command('document-open',source);},enter:index=>command('enter',String(index)),parent:()=>command('parent'),
    examples:async()=>(await musicLibrary()).manifest.examples,openExample,playExample:()=>editorHost.dispatch('play-example',''),
    navigate:id=>command('navigate',String(id)),
    add:(text,x=300,y=150,kind='obj')=>Number(command('add',JSON.stringify({text,x,y,kind}))),
    connect:(from,outlet,to,inlet)=>command('connect',JSON.stringify({from,outlet,to,inlet})),disconnect:index=>command('disconnect',String(index)),
    undo:()=>command('undo'),redo:()=>command('redo'),print:value=>scriptLog(typeof value==='string'?value:JSON.stringify(value)),
    select:indices=>command('select',JSON.stringify(indices)),selection:()=>JSON.parse(command('selection')),
    selectAll:()=>command('select-all'),copy:()=>command('copy'),cut:()=>command('cut'),
    paste:source=>command('paste',source??''),duplicate:()=>command('duplicate'),delete:()=>command('delete'),
    nudge:(x,y)=>command('nudge',JSON.stringify([x,y])),
    connectSelection:()=>command('connect-selection'),triggerize:()=>command('triggerize'),tidy:()=>command('tidy'),
    sendFloat:(receiver,value)=>{if(!Number.isFinite(value))throw new Error('Expected finite number');command('message',JSON.stringify({receiver,selector:'float',values:[value]}));},
    sendBang:receiver=>command('message',JSON.stringify({receiver,selector:'bang',values:[]})),sendMessage:(receiver,selector,values=[])=>command('message',JSON.stringify({receiver,selector,values})),
  });
  setInterval(()=>{if(node&&!busy&&context?.state==='running')node.port.postMessage({type:'arrays'});},250);
}


let mcpBridge,mcpAllowed=true;
async function mcpCommand(action,argument=''){
  if(action==='assistant-guarded'){
    const guarded=JSON.parse(argument);
    if(!Number.isSafeInteger(guarded.request_id)||typeof guarded.action!=='string'||typeof guarded.argument!=='string'||guarded.action==='assistant-guarded')throw Error('Invalid assistant request');
    const inbox=JSON.parse(wasm.mcp_editor_command('editor','assistant',JSON.stringify({action:'poll'})));
    if(!inbox.requests.some(r=>r.id===guarded.request_id&&r.status==='waiting'))throw Error('Assistant request cancelled or completed');
    return mcpCommand(guarded.action,guarded.argument);
  }

  if(!wasm)throw new Error('Editor is still starting');
  switch(action){
    case 'screenshot':return captureEditorScreenshot(wasm,argument);
    case 'fullscreen':return windowFullscreenCommand(argument);
    case 'fullscreen_controls':return windowFullscreenCommand(argument===''?'':JSON.stringify({enabled:JSON.parse(argument),fullscreen_controls:true}));
    case 'examples':return JSON.stringify((await musicLibrary()).manifest.examples);
    case 'example':return (wasm.workspace_command??wasm.editor_command)('example',argument);
    case 'message':await editorHost.dispatch('message',argument);return 'sent';
    case 'levels':return globalThis.pd.command('levels');
    case 'volume':{const value=Number(argument);if(!argument.trim()||!Number.isFinite(value)||value<0||value>1)throw new Error('Volume must be 0..1');globalThis.pd.command('volume',String(value));return '';}
    case 'mute':if(!['true','false'].includes(argument))throw new Error('Mute must be true or false');globalThis.pd.command('mute',argument);return '';
    case 'load':currentExample=null;return wasm.editor_command('document-open',argument);
    default:return globalThis.pd.command(action,argument);
  }
}
/** Explicitly authorize this browser tab to connect to a local MCP relay. */
function mcpStatus(status){try{wasm?.mcp_editor_command('editor','mcp-connection',status==='disconnected'?'Bridge disconnected':'Bridge connected');}catch{}}
export function connectEditorMcp(options){if(!mcpAllowed)throw new Error('MCP is disabled for this app build');mcpBridge?.disconnect();mcpBridge=connectMcpBridge({...options,execute:mcpCommand,onStatus:status=>{mcpStatus(status);options.onStatus?.(status);}});return mcpBridge;}
export function disconnectEditorMcp(){mcpBridge?.disconnect();mcpBridge=null;wasm?.mcp_editor_command('editor','mcp-connection','');}

export function screenshotEditor(argument=''){if(!wasm)throw new Error('Editor is still starting');return captureEditorScreenshot(wasm,argument);}

export function disposeEditorSession(){scriptRuns.delete(scriptScope);sessionDisposed=true;outgoing=[];currentExample=null;playbackProfile=null;outputGain?.disconnect();outputGain=null;capturedTouches.clear();for(const request of folderSnapshots.values()){clearTimeout(request.timer);request.reject(Error("Document session closed"));}folderSnapshots.clear();libraryPromise=null;embeddedLibraries=[];if(node)node.port.onmessage=null;scriptSchedule.cancel();node?.disconnect();void context?.close();node=null;context=null;for(const type of ['pointerdown','keydown'])document.removeEventListener(type,resumeAudio,{capture:true});}
