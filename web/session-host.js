// Module instances isolate worklets and Pd globals; their engine URL stays shared.
// wasm-bindgen copies this module into snippets; share the host registry across both URLs.
const registry=globalThis[Symbol.for("gpui-pd.session-host")]??= {primary:null,sessions:new Map()};
const sessions=registry.sessions;
export function registerSessionHost(api,options,url,snapshot){registry.primary={api,options,url,snapshot};}
export function createSession(id,pane){get(id).pane=pane;}
export async function snapshotSessionFolders(keys){const primary=registry.primary;const result=[];if(primary?.snapshot&&(!keys||keys.includes(0)))result.push(await primary.snapshot());for(const s of sessions.values())if(s.module&&(!keys||keys.includes(s.pane??s.id)))result.push({pane:s.pane??s.id,context:s.module.documentContext(),files:await s.module.snapshotFolderFiles()});return result;}
function get(id){let s=sessions.get(id);if(!s){s={id,module:null,volume:.4,muted:true,context:null};sessions.set(id,s);}return s;}
async function load(s){
  const primary=registry.primary;
  if(s.disposed)throw Error("Document session closed");
  if(!primary)throw Error('The primary Pd host is not attached yet');
  s.promise??=(async()=>{const url=new URL(primary.url);url.searchParams.set('pd-session',String(s.id));const module=await import(url.href);if(s.disposed){module.disposeEditorSession();throw Error("Document session closed");}module.attachEditor(primary.api,{...primary.options,session:true,pane:s.pane??s.id,mcpEnabled:false});module.setEditorVolume(s.volume);module.setEditorMute(s.muted);if(s.context)module.restoreDocumentContext(s.context);s.module=module;return module;})();
  return s.promise;
}
export function sessionDispatch(id,command,argument){const s=get(id);s.queue=(s.queue??Promise.resolve()).then(()=>load(s)).then(m=>s.disposed?undefined:m.editorHost.dispatch(command,argument)).catch(error=>{if(!s.disposed)queueMicrotask(()=>registry.primary?.api.editor_pane_command(s.pane??s.id,'event',`Session audio: ${error.message??error}`));});}
export function sessionLevels(id){return get(id).module?.readEditorLevels()??new Float32Array([0,1,-100,-100,-100,-100,get(id).volume]);}
export function sessionVolume(id,value){const s=get(id);s.volume=value;s.module?.setEditorVolume(value);}
export function sessionMute(id,value){const s=get(id);s.muted=value;s.module?.setEditorMute(value);}
export function sessionContext(id){const s=get(id);return s.module?.documentContext()??s.context??'null';}
export function restoreSessionContext(id,text){const s=get(id);s.context=text;if(text!=='null')s.module?.restoreDocumentContext(text);}
export function disposeSession(id){const s=sessions.get(id);if(s)s.disposed=true;s?.module?.disposeEditorSession();sessions.delete(id);}

// Before a worklet is ready, tab changes supersede earlier full documents.
export function queuePendingAudio(queue,message){
 if(message.type==='sync')for(let i=queue.length-1;i>=0;i--)if(queue[i].type==='sync')queue.splice(i,1);
 queue.push(message);
}
export function takePendingDocument(queue,fallback){
 let document=fallback;for(let i=queue.length-1;i>=0;i--)if(queue[i].type==='sync'){document=queue[i].document;break;}
 for(let i=queue.length-1;i>=0;i--)if(queue[i].type==='sync')queue.splice(i,1);
 return document;
}
