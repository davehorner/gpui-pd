import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';

test('embedded host leaves application ownership to its caller and stops hidden auditions',async()=>{
    const events=[];let context,processor,gain;
    const assets=process.env.PD_EDITOR_ASSETS_DIR?pathToFileURL(resolve(process.env.PD_EDITOR_ASSETS_DIR)+'/'):null;
    globalThis.document={addEventListener(){}};
    globalThis.AudioContext=class{
        constructor(){context=this;this.state='suspended';this.destination={};this.audioWorklet={addModule:async()=>{}};}
        async resume(){this.state='running';}async suspend(){this.state='suspended';}async close(){this.state='closed';}
        createGain(){gain={gain:{value:1},connect(){}};return gain;}
    };
    globalThis.AudioWorkletNode=class{
        constructor(){processor=this;this.port={postMessage:message=>{if(message.type==='load')queueMicrotask(()=>this.port.onmessage({data:{type:'loaded'}}));}};queueMicrotask(()=>this.port.onmessage({data:{type:'ready'}}));}
        connect(){}
    };
    globalThis.fetch=async url=>({ok:true,arrayBuffer:async()=>{
        if(assets)assert.equal(url.href,new URL('pd-runtime/engine/pd-engine.wasm',assets).href,'editor fetches the same runtime as music playback');
        const data=await readFile(assets?url:new URL('../crates/pd-runtime/web/engine/pd-engine.wasm',import.meta.url));return data.buffer.slice(data.byteOffset,data.byteOffset+data.byteLength);
    }});
    const host=await import(assets?new URL('pd-editor/web/editor-host.js',assets):new URL('../web/editor-host.js',import.meta.url));
    const interval=globalThis.setInterval;globalThis.setInterval=()=>0;
    host.attachEditor({run(){throw new Error('Embedded host must not start another GPUI app');},editor_canvas_focused:()=>false,editor_command:(name,arg)=>{events.push([name,arg]);return '';}});
    globalThis.setInterval=interval;
    assert.equal(context,undefined,'audio remains lazy');
    const until=async(predicate)=>{for(let i=0;i<100;i++){if(predicate())return;await new Promise(resolve=>setTimeout(resolve,5));}assert.fail('audio lifecycle did not settle');};
    pdHost.dispatch('start','{}');await until(()=>events.some(e=>e[1]==='DSP on'));
    assert.equal(context.state,'running');
    processor.port.onmessage({data:{type:'output-levels',rms:[-6,-12],peak:[-3,-9]}});
    assert.deepEqual(Array.from(host.readEditorLevels()),[1,0,-6,-12,-3,-9,1]);
    host.setEditorMute(true);assert.equal(gain.gain.value,0);assert.equal(context.state,'running');
    assert.deepEqual(Array.from(host.readEditorLevels()),[1,1,-100,-100,-100,-100,1]);
    host.setEditorMute(false);assert.equal(gain.gain.value,1);
    assert.deepEqual(Array.from(host.readEditorLevels()),[1,0,-6,-12,-3,-9,1]);
    host.setEditorVolume(.5);assert.equal(gain.gain.value,.5);assert.equal(context.state,'running');
    assert.ok(Math.abs(host.readEditorLevels()[2]+12.0206)<.001);
    host.setEditorMute(true);host.setEditorVolume(.3);assert.equal(gain.gain.value,0);
    host.setEditorMute(false);assert.equal(gain.gain.value,.3);
    host.setEditorActive(false);await until(()=>events.some(e=>e[0]==='meters-reset'));
    assert.equal(context.state,'suspended');
    host.setEditorActive(true);assert.equal(context.state,'suspended','returning to Pd must not restart audio');
    pdHost.dispatch('start','{}');await until(()=>context.state==='running');
    host.setEditorActive(false);await until(()=>context.state==='suspended');
});
