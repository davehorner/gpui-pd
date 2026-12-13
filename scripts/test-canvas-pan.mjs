import test from 'node:test';
import assert from 'node:assert/strict';
import {createCanvasTouchPan} from '../web/canvas-pan.js';

function fixture(){
  const frames=new Map(),changes=[],cancellations=[];let id=0;
  const handle=createCanvasTouchPan({
    view:()=>({origin:[10,20],viewport:[500,500],zoom:1,offset:[-100,-50]}),
    pan:(delta,scale,anchor)=>changes.push({delta,scale,anchor}),
    cancel:touches=>cancellations.push(touches.length),
    schedule:fn=>{frames.set(++id,fn);return id;},unschedule:id=>frames.delete(id),
  });
  return {handle,changes,cancellations,frames,tick(){const callbacks=[...frames.values()];frames.clear();for(const fn of callbacks)fn();}};
}
const e=(id,x,y=50)=>({pointerId:id,pointerType:'touch',clientX:x,clientY:y});

test('single contact keeps existing behavior; two contacts translating do not pan or zoom',()=>{
  const f=fixture();assert.equal(f.handle(e(1,50),0),false);
  assert.equal(f.handle(e(2,150),0),true);
  f.handle(e(1,70,60),1);f.handle(e(2,170,60),1);
  assert.equal(f.frames.size,1);f.tick();assert.deepEqual(f.changes,[]);
  assert.deepEqual(f.cancellations,[2]);
  assert.equal(f.handle(e(1,70,60),2),true);
  assert.equal(f.handle(e(2,200,80),1),true);
  assert.equal(f.handle(e(2,200,80),2),true);
  assert.equal(f.handle(e(3,50),0),false);
});

test('many pointer moves produce one anchored zoom per animation frame',()=>{
  const f=fixture();f.handle(e(1,50),0);f.handle(e(2,150),0);
  for(let x=160;x<=250;x+=10)f.handle(e(2,x),1);
  assert.equal(f.frames.size,1);assert.equal(f.changes.length,0);f.tick();
  assert.deepEqual(f.changes,[{delta:[0,0],scale:2,anchor:[90,30]}]);
  f.handle(e(2,250),1);f.tick();assert.equal(f.changes.length,1);
});

test('lifting contacts flushes final zoom and leaves no scheduled work',()=>{
  const f=fixture();f.handle(e(1,50),0);f.handle(e(2,150),0);
  f.handle(e(2,200),1);f.handle(e(2,200),2);f.handle(e(1,50),2);
  assert.equal(f.changes.length,1);assert.equal(f.changes[0].scale,1.5);
  assert.equal(f.frames.size,0);f.tick();assert.equal(f.changes.length,1);
  assert.equal(f.handle(e(3,50),0),false);
});
