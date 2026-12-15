// Keep fullscreen requests inside the trusted event, before GPUI's queued click.
export function installWindowFullscreen(target,rect,toggle){
 let down;
 const inside=(event,b)=>b&&event.clientX>=b[0]&&event.clientY>=b[1]&&event.clientX<b[0]+b[2]&&event.clientY<b[1]+b[3];
 const start=event=>{down=event.button===0&&inside(event,rect())?{id:event.pointerId,x:event.clientX,y:event.clientY,time:event.timeStamp}:null;};
 const end=event=>{const press=down;down=null;if(press&&press.id===event.pointerId&&event.timeStamp-press.time<3000&&Math.hypot(event.clientX-press.x,event.clientY-press.y)<4&&inside(event,rect()))toggle();};
 const cancel=()=>{down=null;};
 target.addEventListener('pointerdown',start,true);target.addEventListener('pointerup',end,true);target.addEventListener('pointercancel',cancel,true);
 return ()=>{target.removeEventListener('pointerdown',start,true);target.removeEventListener('pointerup',end,true);target.removeEventListener('pointercancel',cancel,true);};
}

// Native Android immersive mode does not require a browser user gesture.
export async function fullscreenCommand(argument='', host=globalThis, controls=null){
 const value=argument===''?undefined:JSON.parse(argument);
 const enabled=value===undefined?undefined:typeof value==='boolean'?value:value?.enabled;
 if(value!==undefined&&typeof enabled!=='boolean')throw Error('fullscreen expects true, false, or {enabled:boolean}');
 const visible=typeof value==='object'&&value!==null?value.fullscreen_controls:undefined;
 if(visible!==undefined&&typeof visible!=='boolean')throw Error('fullscreen_controls must be boolean');
 if(enabled!==undefined)controls?.set(visible??false);
 const state=value=>JSON.stringify({...value,fullscreen_controls:controls?.get()??false});
 const bridge=host.PdDeviceWindow;
 if(bridge){
  if(enabled!==undefined){bridge.setFullscreen(enabled);for(let n=0;n<100;n++){const state=JSON.parse(bridge.state());if(state.enabled===enabled)return JSON.stringify({...state,fullscreen_controls:controls?.get()??false});await new Promise(r=>setTimeout(r,20));}throw Error('Android fullscreen change timed out');}
  return state(JSON.parse(bridge.state()));
 }
 const doc=host.document;
 if(enabled===true&&!doc.fullscreenElement)await doc.documentElement.requestFullscreen();
 if(enabled===false&&doc.fullscreenElement)await doc.exitFullscreen();
 return state({enabled:!!doc.fullscreenElement,backend:'browser'});
}
