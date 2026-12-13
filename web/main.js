// Standalone application entry; the host is also usable by embedded editors.
import {attachEditor,openEditorExample} from './editor-host.js';
import {createHelpLibrary} from './help-library.js';
import {waitForWorkspace,parseHelpRoute,resolveHelpExample} from './startup.js';
import {installDownloadStatus,fetchWithProgress,reportDownload} from './download-status.js';
const boot=document.getElementById('boot');
installDownloadStatus();
performance.mark('pd:entry');
try {
  let wasm;
  const infoReady=fetch(new URL('../build-info.json',import.meta.url)).then(r=>r.json()).catch(()=>({assets:[]}));
  const wasmReady=Promise.all([import('./wasm/gpui_pd.js'),infoReady]).then(async([module,info])=>{
    const asset=info.assets?.find(asset=>asset.file==='web/wasm/gpui_pd_bg.wasm');
    await module.default({module_or_path:fetchWithProgress(new URL('./wasm/gpui_pd_bg.wasm',import.meta.url),{label:'Downloading editor',totalBytes:asset?.bytes??0})});performance.mark('pd:wasm-ready');return module;
  });
  const coreReady=fetch(new URL('../library/manifest.json',import.meta.url)).then(response=>{if(!response.ok)throw Error('The example catalog could not be loaded.');return response.json();});
  const helpReady=fetch(new URL('../help-source.json',import.meta.url)).then(response=>{if(!response.ok)throw Error('Help settings could not be loaded.');return response.json();}).then(settings=>createHelpLibrary({...settings,onMetadata:metadata=>wasm.editor_command('help-metadata',JSON.stringify(metadata))}));
  const [module,core,help]=await Promise.all([wasmReady,coreReady,helpReady]);wasm=module;
  performance.mark('pd:catalogs-ready');
  if(boot)boot.textContent='Starting the editor…';
  reportDownload({id:'editor-startup',label:'Starting editor',phase:'prepare'});
  wasm.configure_library(JSON.stringify([...core.examples,...help.examples]),JSON.stringify(help.metadata));
  attachEditor(wasm,{help});wasm.run();
  await waitForWorkspace(wasm);
  performance.mark('pd:workspace-ready');
  requestAnimationFrame(()=>requestAnimationFrame(()=>performance.mark('pd:first-frame')));
  reportDownload({id:'editor-startup',phase:'done'});
  boot?.remove();
  const route=parseHelpRoute(location.href);
  if(route.catalog||route.help){
    if(route.catalog||route.play){
      wasm.editor_command('help',JSON.stringify({action:'filter',...route.filters}));
      wasm.editor_command('help',JSON.stringify({action:'duration',seconds:route.duration}));
    }
    if(route.play){
      const catalogExamples=route.example?JSON.parse(wasm.mcp_editor_command('editor','examples','')):[];
      const example=route.example?catalogExamples.find(e=>e.id===route.example||e.path===route.example||e.path.split('/').at(-1)===route.example):null;
      if(route.example&&!example)throw Error('Unknown catalog example: '+route.example);
      const id=route.help?resolveHelpExample(help.examples,route.help).id:example?.id;
      wasm.editor_command('help',JSON.stringify({action:'play',id}));
      if(route.paused)wasm.editor_command('help',JSON.stringify({action:'pause'}));
    }else if(route.help){await openEditorExample(resolveHelpExample(help.examples,route.help).id);}
    else wasm.editor_command('help',JSON.stringify({action:'catalog'}));
  }else if(!new URL(location.href).searchParams.has('example')&&core.examples.length){
    const index=crypto.getRandomValues(new Uint32Array(1))[0]%core.examples.length;
    await openEditorExample(core.examples[index].id);
    performance.mark('pd:example-ready');
  }
}catch(error){
  console.error('Editor startup failed:',error);
  const message=document.getElementById('boot')??document.body.appendChild(Object.assign(document.createElement('div'),{id:'boot'}));
  message.textContent='The editor could not start. Please try again.';
  const retry=document.createElement('button');retry.textContent='Retry';retry.onclick=()=>location.reload();message.appendChild(retry);
}
