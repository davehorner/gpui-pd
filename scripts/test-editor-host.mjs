import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';

test('embedded host leaves application ownership to its caller and stops hidden auditions',async()=>{
    const events=[],pointerEvents=[],listeners=new Map(),savedFiles=new Map(),windowListeners=new Map();let context,processor,gain;
    globalThis.addEventListener=(type,fn)=>windowListeners.set(type,fn);
    globalThis.removeEventListener=type=>windowListeners.delete(type);
    globalThis.localStorage={getItem:key=>savedFiles.get(key)??null,setItem:(key,value)=>savedFiles.set(key,value)};
    savedFiles.set(`gpui-pd-file-v1:/:${'f'.repeat(64)}:/pd/preset1.txt`,'amp-in 19;');
    const assets=process.env.PD_EDITOR_ASSETS_DIR?pathToFileURL(resolve(process.env.PD_EDITOR_ASSETS_DIR)+'/'):null;
    globalThis.location={href:'https://example.test/?pd&example=1.poly.synth.pd&keep=1#pairing-fragment'};
    globalThis.history={state:{},replaceState(_state,_title,url){location.href=url.href;}};
    const documentHandlers=new Map();
    globalThis.document={addEventListener(type,fn){let callbacks=documentHandlers.get(type);if(!callbacks){callbacks=new Set();documentHandlers.set(type,callbacks);}callbacks.add(fn);listeners.set(type,event=>{for(const callback of callbacks)callback(event);});},removeEventListener(type,fn){documentHandlers.get(type)?.delete(fn);}};
    globalThis.AudioContext=class{
        constructor(){context??=this;this.state='suspended';this.destination={};this.audioWorklet={addModule:async()=>{}};}
        async resume(){this.state='running';}async suspend(){this.state='suspended';}async close(){this.state='closed';}
        createGain(){gain={gain:{value:1},connect(){}};return gain;}
    };
    globalThis.AudioWorkletNode=class{
        constructor(){processor=this;this.port={postMessage:message=>{if(message.type==='assets')this.assetFiles=message.files;if(['load','assets'].includes(message.type))queueMicrotask(()=>this.port.onmessage({data:{type:message.type==='load'?'loaded':'assets-ready'}}));}};queueMicrotask(()=>this.port.onmessage({data:{type:'ready'}}));}
        connect(){}
    };
    globalThis.fetch=async url=>({ok:true,json:async()=>({files:[],examples:[]}),arrayBuffer:async()=>{
        if(url.pathname.endsWith('assets.bin'))return new ArrayBuffer(0);
        if(assets)assert.equal(url.href,new URL('pd-runtime/engine/pd-engine.wasm',assets).href,'editor fetches the same runtime as music playback');
        const data=await readFile(assets?url:new URL('../crates/pd-runtime/web/engine/pd-engine.wasm',import.meta.url));return data.buffer.slice(data.byteOffset,data.byteOffset+data.byteLength);
    }});
    const host=await import(assets?new URL('pd-editor/web/editor-host.js',assets):new URL('../web/editor-host.js',import.meta.url));
    const interval=globalThis.setInterval;globalThis.setInterval=()=>0;
    const help={examples:[{id:'cached-help',title:'Cached help',path:'doc/cached-help.pd',startup:[]}],files:[],async ensure(example){if(example.id!=='cached-help'||this.files.length)return false;this.files=[{path:'/pd/doc/cached-help.pd',bytes:new TextEncoder().encode('#N canvas 0 0 200 200 12;')}];return true;}};
    host.attachEditor({run(){throw new Error('Embedded host must not start another GPUI app');},editor_control_hit:(x,y)=>x>=10&&x<30&&y>=10&&y<30,editor_pointer:(...args)=>pointerEvents.push(args),editor_canvas_focused:()=>false,editor_command:(name,arg)=>{events.push([name,arg]);return name==='live-document'?'{}':'';}},{help,embedded:[{manifest:{examples:[{id:'demo',title:'Demo',path:'1.poly.synth.pd',description:'test',startup:[]}],files:[{path:'/pd/1.poly.synth.pd',offset:0,length:0},{path:'/pd/preset1.txt',offset:0,length:0,sha256:'f'.repeat(64)}]},bytes:new Uint8Array()}]});
    globalThis.setInterval=interval;
    assert.equal(context,undefined,'audio remains lazy');
    const until=async(predicate)=>{for(let i=0;i<100;i++){if(predicate())return;await new Promise(resolve=>setTimeout(resolve,5));}assert.fail('audio lifecycle did not settle');};
    pdHost.dispatch('start','{}');await until(()=>events.some(e=>e[1]==='DSP on'));
    assert.equal(context.state,'running');
    const capture=[];const target={setPointerCapture:id=>capture.push(['set',id]),releasePointerCapture:id=>capture.push(['release',id])};
    const touch=(x,y,timeStamp=100)=>({pointerType:'touch',pointerId:7,clientX:x,clientY:y,timeStamp,target,preventDefault(){this.prevented=true;},stopImmediatePropagation(){}});
    const down=touch(15,15);listeners.get('pointerdown')(down);listeners.get('pointermove')(touch(90,80,110));listeners.get('pointerup')(touch(100,90,120));
    assert.equal(down.prevented,true);assert.deepEqual(pointerEvents.map(e=>e[0]),[0,1,2]);assert.deepEqual(pointerEvents[1].slice(1,3),[90,80]);assert.deepEqual(capture,[['set',7],['release',7]]);
    const outside=touch(200,200,200);listeners.get('pointerdown')(outside);assert.equal(outside.prevented,undefined);assert.equal(pointerEvents.length,3);

    assert.equal(new TextDecoder().decode(processor.assetFiles.find(f=>f.path==='/pd/preset1.txt').bytes),'amp-in 19;');
    const linked=new URL(location.href);assert.equal(linked.searchParams.get('example'),'1.poly.synth.pd');assert.equal(linked.searchParams.get('keep'),'1');assert.equal(linked.hash,'#pairing-fragment');
    pdHost.dispatch('help-catalog-view','true');
    const helpUrl=new URL(location.href);
    assert(helpUrl.searchParams.has('catalog'));assert(!helpUrl.searchParams.has('example'));
    assert(!location.href.includes('catalog='),'Use the shareable ?catalog flag');
    assert.equal(helpUrl.searchParams.get('keep'),'1');assert.equal(helpUrl.hash,'#pairing-fragment');
    pdHost.dispatch('help-catalog-view','false');
    assert.equal(new URL(location.href).searchParams.get('example'),'1.poly.synth.pd');
    assert(!new URL(location.href).searchParams.has('help'));
    assert.ok(events.some(e=>e[0]==='sample-info'));
    processor.port.onmessage({data:{type:'gop',views:[]}});
    await until(()=>events.some(e=>e[0]==='gop-feedback'));
    processor.port.onmessage({data:{type:'companion-file',path:'/pd/preset1.txt',sha256:'f'.repeat(64),text:'amp-in 31.5;'}});
    assert.ok([...savedFiles.values()].includes('amp-in 31.5;'));
    processor.port.onmessage({data:{type:'array',key:'42',samples:new Float32Array([0,1,-1])}});
    await until(()=>events.some(e=>e[0]==='array-feedback'));
    assert.deepEqual(JSON.parse(events.find(e=>e[0]==='array-feedback')[1]),['42',[0,1,-1]]);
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
    const resume=context.resume.bind(context);context.resume=async()=>{};
    pdHost.dispatch('start','{}');await new Promise(resolve=>setTimeout(resolve,10));
    assert.equal(context.state,'suspended');
    context.resume=resume;listeners.get('pointerdown')({button:0,pointerId:1,clientX:0,clientY:0,timeStamp:0});await until(()=>context.state==='running');
    host.setEditorActive(false);await until(()=>context.state==='suspended');
    host.setEditorActive(true);
    await globalThis.pd.openExample('1.poly.synth.pd');await until(()=>context.state==='running');
    assert.ok(events.some(e=>e[0]==='sample-info'));
    const onlineFetch=globalThis.fetch;let unexpectedFetches=0;
    globalThis.fetch=async()=>{unexpectedFetches++;throw Error('offline');};
    await host.openEditorExample('cached-help');
    assert.equal(unexpectedFetches,0,'Mounting cached help must reuse resident core/host assets');
    assert.ok(processor.assetFiles.some(f=>f.path==='/pd/doc/cached-help.pd'));
    assert.ok(processor.assetFiles.some(f=>f.path==='/pd/preset1.txt'),'Host companions survive mounting a help pack');
    globalThis.fetch=onlineFetch;
    await Promise.all([host.openEditorExample('1.poly.synth.pd'),host.openEditorExample('cached-help')]);
    assert.equal(JSON.parse(events.filter(e=>e[0]==='sample-info').at(-1)[1]).id,'cached-help','A selection arriving while loading must load afterward');
    const loading=host.openEditorExample('1.poly.synth.pd');pdHost.dispatch('stop','');await loading;
    assert.equal(context.state,'suspended','Stop while loading must not be discarded or resume audio afterward');
    host.setEditorActive(false);await until(()=>context.state==='suspended');
    globalThis.setInterval=()=>0;
    host.attachEditor({editor_command:()=>''},{mcpEnabled:false});
    globalThis.setInterval=interval;
    assert.throws(()=>host.connectEditorMcp({}),/MCP is disabled/);
});
