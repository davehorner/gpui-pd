// Native Android immersive mode does not require a browser user gesture.
export async function fullscreenCommand(argument='', host=globalThis){
 const value=argument===''?undefined:JSON.parse(argument);
 const enabled=value===undefined?undefined:typeof value==='boolean'?value:value?.enabled;
 if(value!==undefined&&typeof enabled!=='boolean')throw Error('fullscreen expects true, false, or {enabled:boolean}');
 const bridge=host.PdDeviceWindow;
 if(bridge){
  if(enabled!==undefined){bridge.setFullscreen(enabled);for(let n=0;n<100;n++){const state=JSON.parse(bridge.state());if(state.enabled===enabled)return JSON.stringify(state);await new Promise(r=>setTimeout(r,20));}throw Error('Android fullscreen change timed out');}
  return bridge.state();
 }
 const doc=host.document;
 if(enabled===true&&!doc.fullscreenElement)await doc.documentElement.requestFullscreen();
 if(enabled===false&&doc.fullscreenElement)await doc.exitFullscreen();
 return JSON.stringify({enabled:!!doc.fullscreenElement,backend:'browser'});
}
