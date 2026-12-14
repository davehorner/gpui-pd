import {test} from 'node:test';
import assert from 'node:assert/strict';
import {fullscreenCommand} from '../web/fullscreen.js';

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
