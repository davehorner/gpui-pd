import {test} from 'node:test';
import assert from 'node:assert/strict';
import {fullscreenCommand,installWindowFullscreen} from '../web/fullscreen.js';

test('Android fullscreen queries and applies both transitions without browser gestures',async()=>{
 let enabled=false;const calls=[];
 const host={PdDeviceWindow:{state:()=>JSON.stringify({enabled,backend:'android'}),setFullscreen:value=>{calls.push(value);enabled=value;}}};
 assert.equal(JSON.parse(await fullscreenCommand('',host)).enabled,false);
 assert.equal(JSON.parse(await fullscreenCommand('true',host)).enabled,true);
 assert.equal(JSON.parse(await fullscreenCommand('{"enabled":false}',host)).enabled,false);
 await assert.rejects(fullscreenCommand('{"enabled":"yes"}',host));
 assert.deepEqual(calls,[true,false]);
});
test('browser gesture failures propagate instead of claiming fullscreen',async()=>{
 const host={document:{fullscreenElement:null,documentElement:{requestFullscreen:async()=>{throw Error('user gesture required');}}}};
 await assert.rejects(fullscreenCommand('true',host),/gesture/);
 assert.equal(JSON.parse(await fullscreenCommand('',host)).enabled,false);
});

test('window fullscreen uses the rendered hit area and excludes holds, drags and cancellation',()=>{
 const handlers=new Map(),target={addEventListener:(name,fn)=>handlers.set(name,fn),removeEventListener:name=>handlers.delete(name)};
 let bounds=[100,10,28,28],calls=0;
 const remove=installWindowFullscreen(target,()=>bounds,()=>calls++);
 const event=(x,y,time)=>({button:0,pointerId:1,clientX:x,clientY:y,timeStamp:time});
 const click=(a,b)=>{handlers.get('pointerdown')(a);handlers.get('pointerup')(b);};
 click(event(110,20,0),event(110,20,100));assert.equal(calls,1);
 click(event(110,20,0),event(110,20,3100));assert.equal(calls,1);
 click(event(110,20,0),event(118,20,100));assert.equal(calls,1);
 handlers.get('pointerdown')(event(110,20,0));handlers.get('pointercancel')();handlers.get('pointerup')(event(110,20,100));assert.equal(calls,1);
 bounds=[200,20,56,56];
 click(event(110,20,0),event(110,20,100));assert.equal(calls,1);
 click(event(240,60,0),event(240,60,100));assert.equal(calls,2);
 remove();assert.equal(handlers.size,0);
});

test('plain fullscreen hides controls and controlled fullscreen enables them',async()=>{
 let visible=true;
 const controls={get:()=>visible,set:v=>{visible=v;}};
 const host={document:{fullscreenElement:null,documentElement:{requestFullscreen:async()=>{host.document.fullscreenElement={};}},exitFullscreen:async()=>{host.document.fullscreenElement=null;}}};
 assert.equal(JSON.parse(await fullscreenCommand('true',host,controls)).fullscreen_controls,false);
 assert.equal(JSON.parse(await fullscreenCommand('{"enabled":true,"fullscreen_controls":true}',host,controls)).fullscreen_controls,true);
 assert.equal(JSON.parse(await fullscreenCommand('',host,controls)).fullscreen_controls,true);
 assert.equal(JSON.parse(await fullscreenCommand('true',host,controls)).fullscreen_controls,false);
 await assert.rejects(fullscreenCommand('{"enabled":true,"fullscreen_controls":"yes"}',host,controls));
});
