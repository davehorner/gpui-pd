import {test} from 'node:test';
import assert from 'node:assert/strict';
import {fetchWithProgress} from '../web/download-status.js';
test('reports streamed decoded bytes against the pinned uncompressed size',async()=>{
  const events=[];
  const fetcher=async()=>new Response(new ReadableStream({start(c){c.enqueue(new Uint8Array([1,2]));c.enqueue(new Uint8Array([3,4,5]));c.close();}}),{headers:{'Content-Type':'application/wasm','Content-Encoding':'gzip','Content-Length':'2'}});
  const response=await fetchWithProgress('https://example.test/editor.wasm',{fetcher,totalBytes:5,onProgress:e=>events.push(e)});
  assert.deepEqual([...new Uint8Array(await response.arrayBuffer())],[1,2,3,4,5]);
  await response.progressDone;
  assert.equal(response.headers.get('Content-Type'),'application/wasm');
  assert(events.some(e=>e.loaded===2&&e.total===5&&e.phase==='download'));
  assert.equal(events.at(-1).phase,'done');assert.equal(events.at(-1).loaded,5);
});
test('preserves the original fetch response for streaming compilation and code caching',async()=>{
  const original=new Response(new Uint8Array([0,97,115,109,1,0,0,0]),{headers:{'Content-Type':'application/wasm'}});
  const response=await fetchWithProgress('https://example.test/editor.wasm',{fetcher:async()=>original,onProgress:()=>{}});
  assert.equal(response,original);
  await WebAssembly.compileStreaming(response);await response.progressDone;
});
test('failed HTTP downloads report failure rather than completion',async()=>{
  const events=[];
  await assert.rejects(fetchWithProgress('https://example.test/editor.wasm',{fetcher:async()=>new Response('',{status:503}),onProgress:e=>events.push(e)}),/503/);
  assert.equal(events.at(-1).phase,'error');assert(!events.some(e=>e.phase==='done'));
});
