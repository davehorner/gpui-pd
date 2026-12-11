// Standalone application entry; the host is also usable by embedded editors.
import {attachEditor} from './editor-host.js';
try {
  const wasm=await import('./wasm/gpui_pd.js');await wasm.default();
  attachEditor(wasm);wasm.run();
  const boot=document.getElementById('boot');
  const observer=new MutationObserver(()=>{if(document.querySelector('canvas')){boot?.remove();observer.disconnect();}});
  observer.observe(document.body,{childList:true,subtree:true});
}catch(error){document.getElementById('boot').textContent=`Editor failed to start:\n${error.stack??error}\nRun scripts/build-web.ps1 and serve dist/.`;}
