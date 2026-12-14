// Capture trusted input over the editor window. Replayed/synthetic input is ignored.
export function installUserPointer(wasm,host=globalThis){
 let last=-Infinity;
 const send=(event,visible=true)=>{
  if(event&&event.isTrusted!==true)return;
  if(!wasm)return;
  const now=host.performance.now();
  if(event?.type==='pointermove'&&now-last<30)return;
  let state;try{state=JSON.parse(wasm.editor_command('assist',''));}catch{return;}
  if(!state.recording)return;
  last=now;
  const value=visible?{x:event.clientX,y:event.clientY,width:host.innerWidth,height:host.innerHeight,
   visible:true,pressed:!!event.buttons,kind:event.pointerType??'mouse'}:{visible:false};
  if(visible&&(value.x<0||value.y<0||value.x>value.width||value.y>value.height))value.visible=false;
  wasm.editor_command('user-pointer',JSON.stringify(value));
 };
 const events=['pointermove','pointerdown','pointerup','pointercancel'];
 const handlers=events.map(type=>[type,event=>send(event,type!=='pointercancel'&&!(type==='pointerup'&&event.pointerType!=='mouse'))]);
 handlers.push(['pointerout',event=>{if(!event.relatedTarget)send(event,false);}],['blur',event=>send(event,false)]);
 for(const [type,fn]of handlers)host.addEventListener(type,fn,{capture:true,passive:true});
 return()=>{for(const [type,fn]of handlers)host.removeEventListener(type,fn,true);};
}
