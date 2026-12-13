// Standalone application entry; the host is also usable by embedded editors.
import {attachEditor} from './editor-host.js';
import {createHelpLibrary} from './help-library.js';
try {
  const wasm=await import('./wasm/gpui_pd.js');await wasm.default();
  const settings=await fetch(new URL('../help-source.json',import.meta.url));
  const help=await createHelpLibrary({...await settings.json(),onMetadata:metadata=>wasm.editor_command('help-metadata',JSON.stringify(metadata))});
  if(help.examples.length){const core=await (await fetch(new URL('../library/manifest.json',import.meta.url))).json();wasm.configure_library(JSON.stringify([...core.examples,...help.examples]),JSON.stringify(help.metadata));}
  attachEditor(wasm,{help});wasm.run();
  if(!new URL(location.href).searchParams.has("example"))wasm.mcp_editor_command("editor","help",JSON.stringify({action:"random"}));
  const boot=document.getElementById('boot');
  const observer=new MutationObserver(()=>{if(document.querySelector('canvas')){boot?.remove();observer.disconnect();}});
  observer.observe(document.body,{childList:true,subtree:true});
}catch(error){document.getElementById('boot').textContent=`Editor failed to start:\n${error.stack??error}\nRun scripts/build-web.ps1 and serve dist/.`;}
