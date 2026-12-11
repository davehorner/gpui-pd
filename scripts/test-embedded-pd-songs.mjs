// Verify the editor accepts host-owned bytes without fetching a song library.
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';

test('editor mounts embedded song bytes without song-file requests',async()=>{
  const source='#N canvas 0 0 400 300 12;\n#X obj 20 20 osc~ 440;\n';
  const bytes=new TextEncoder().encode(source),requests=[],events=[],messages=[];
  const manifest={examples:[{id:'embedded-song',title:'Embedded song',path:'music/embedded.pd',startup:[]}],files:[{path:'/pd/music/embedded.pd',offset:0,length:bytes.length}]};
  globalThis.document={baseURI:new URL('../index.html',import.meta.url).href,addEventListener(){}};
  globalThis.AudioContext=class{
    constructor(){this.state='suspended';this.destination={};this.audioWorklet={addModule:async()=>{}};}
    async resume(){this.state='running';}async suspend(){this.state='suspended';}async close(){this.state='closed';}
    createGain(){return {gain:{value:1},connect(){}};}
  };
  globalThis.AudioWorkletNode=class{
    constructor(){this.port={postMessage:message=>{messages.push(message);const type={assets:'assets-ready',load:'loaded'}[message.type];if(type)queueMicrotask(()=>this.port.onmessage({data:{type}}));}};queueMicrotask(()=>this.port.onmessage({data:{type:'ready'}}));}
    connect(){}
  };
  globalThis.fetch=async url=>{
    requests.push(url.href);
    assert.ok(!url.href.includes('pd-songs')&&!url.href.includes('/music/'),'editor song content must not be fetched');
    const data=url.pathname.endsWith('.wasm')?await readFile(new URL('../crates/pd-runtime/web/engine/pd-engine.wasm',import.meta.url)):new Uint8Array();
    return {ok:true,json:async()=>({examples:[],files:[]}),arrayBuffer:async()=>data.buffer.slice(data.byteOffset,data.byteOffset+data.byteLength)};
  };
  const host=await import('../web/editor-host.js?embedded-library-test');
  const interval=globalThis.setInterval;globalThis.setInterval=()=>0;
  host.attachEditor({editor_canvas_focused:()=>false,editor_command:(command,value)=>{
    events.push([command,value]);return command==='live-document'?JSON.stringify({source,nodes:[],wires:[],canvases:[]}):'';
  }},{embedded:[{manifest,bytes}]});
  globalThis.setInterval=interval;
  pdHost.dispatch('example','embedded-song');
  for(let i=0;!events.some(([command,value])=>command==='event'&&value==='DSP on');i++){
    assert.ok(i<200,'embedded editor song did not finish loading');await new Promise(resolve=>setTimeout(resolve,5));
  }
  assert.ok(events.some(([command,value])=>command==='load'&&value===source));
  assert.deepEqual(messages.find(message=>message.type==='assets').files.find(file=>file.path==='/pd/music/embedded.pd').bytes,bytes);
  assert.equal(requests.length,3,'only shared engine and upstream core manifest/pack are fetched');
  host.setEditorActive(false);
});
