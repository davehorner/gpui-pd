// Single fingers keep the existing pan/control behavior. Two fingers only zoom.
// Coalesce pointer events: browsers send a separate move for each contact.
export function createCanvasTouchPan({view,pan,cancel,schedule=globalThis.requestAnimationFrame?.bind(globalThis)??(fn=>{fn();return null;}),unschedule=globalThis.cancelAnimationFrame?.bind(globalThis)??(()=>{})}) {
  const touches=new Map();let active=false,basis,frame=null,pendingScale,lastScale=1;
  const center=()=>{const points=[...touches.values()];return points.reduce((p,t)=>[p[0]+t.x/points.length,p[1]+t.y/points.length],[0,0]);};
  const distance=()=>{const [a,b]=touches.values();return b?Math.hypot(a.x-b.x,a.y-b.y):0;};
  // Use the starting view, avoiding drift when contacts arrive one at a time
  // and an intermediate zoom is clamped by the scroll container.
  const flush=()=>{
    frame=null;const scale=pendingScale;pendingScale=undefined;
    if(scale===undefined||!basis||Math.abs(scale-lastScale)<0.002)return;
    lastScale=scale;
    pan([0,0],scale,[basis.center[0]-basis.origin[0],basis.center[1]-basis.origin[1]],{zoom:basis.zoom,offset:basis.offset});
  };
  const finishFrame=()=>{if(frame!==null){unschedule(frame);frame=null;}flush();};
  const rebase=()=>{finishFrame();basis={...view(),center:center(),distance:distance()};lastScale=1;};
  const release=t=>{try{t.target?.releasePointerCapture?.(t.id);}catch{}};
  return (event,phase)=>{
    if(event?.pointerType!=='touch'||event.gpuiPanCancel)return false;
    const id=event.pointerId;
    if(phase===0){
      const rect=view();if(!rect)return false;
      const [x,y]=rect.origin,[w,h]=rect.viewport;
      if(event.clientX<x||event.clientX>=x+w||event.clientY<y||event.clientY>=y+h)return false;
      touches.set(id,{id,x:event.clientX,y:event.clientY,target:event.target});
      if(touches.size>=2&&!active){
        active=true;cancel([...touches.values()]);
        for(const t of touches.values()){try{t.target?.setPointerCapture?.(t.id);}catch{}}
      }
      if(active)rebase();
    }else if(touches.has(id)){
      const t=touches.get(id);
      if(phase===1){
        t.x=event.clientX;t.y=event.clientY;
        if(active&&touches.size>=2){pendingScale=basis.distance>1?distance()/basis.distance:1;if(frame===null)frame=schedule(flush);}
      }else{
        finishFrame();
        release(t);touches.delete(id);
        if(touches.size>=2)rebase();
      }
    }else return false;
    const consumed=active;
    if(!touches.size){active=false;basis=undefined;}
    return consumed;
  };
}
