// Only load editor audio/library support when the Pd workspace is opened.
let loading;
let active=true;
let loadedHost,muted=false,volume=1;
const pendingCommands=[];
export function pdEditorDocumentContext(){return loadedHost?.documentContext()??globalThis.pdHost?.documentContext?.()??"null";}
export function restorePdEditorDocumentContext(text){if(text!=="null"){if(loadedHost)loadedHost.restoreDocumentContext(text);else globalThis.pdHost?.restoreDocumentContext?.(text);}}
export function pdEditorLevels(){return loadedHost?.readEditorLevels()??new Float32Array([0,muted?1:0,-100,-100,-100,-100,volume]);}
export function mutePdEditor(value){muted=value;loadedHost?.setEditorMute(value);}
export function volumePdEditor(value){volume=value;loadedHost?.setEditorVolume(value);}
export function setPdEditorActive(value){active=value;if(loading)void loading.then(host=>host?.setEditorActive(value));}
export function preparePdEditorHost(libraries='[]',embeddedManifest='',embeddedAssets){
    globalThis.pdHost??={dispatch(command,argument){pendingCommands.push([command,argument]);}};
    const embedded=embeddedManifest?[{manifest:JSON.parse(embeddedManifest),bytes:new Uint8Array(embeddedAssets)}]:[];
    loading??=(async()=>{
        if(!globalThis.wasmBindings)await new Promise(resolve=>addEventListener('TrunkApplicationStarted',resolve,{once:true}));
        const api=globalThis.wasmBindings;
        const host=await import(new URL('pd-editor/web/editor-host.js',document.baseURI));
        host.attachEditor({editor_command:api.pd_editor_command,editor_pane_command:api.pd_editor_pane_command??api.editor_pane_command??((key,command,argument)=>api.pd_editor_command("pane-event",JSON.stringify({key,command,argument}))),editor_canvas_focused:api.pd_editor_canvas_focused},{libraries:JSON.parse(libraries),embedded});
        loadedHost=host;host.setEditorMute(muted);host.setEditorVolume(volume);
        host.setEditorActive(active);
        for(const [command,argument] of pendingCommands.splice(0))globalThis.pdHost.dispatch(command,argument);
        return host;
    })().catch(error=>{loading=null;console.error('Pd editor host:',error);});
    return loading;
}
