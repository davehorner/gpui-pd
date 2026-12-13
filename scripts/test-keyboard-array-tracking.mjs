import test from 'node:test';
import assert from 'node:assert/strict';
import {LiveEngine} from '../crates/pd-runtime/web/live-engine.js';

test('root keyboard stays sampled after abstraction tracking is cleared',()=>{
  const engine={HEAPF32:new Float32Array(256),_malloc:()=>4,_free:()=>{},
    cwrap:name=>name==='gpui_pd_array_size'?()=>128:()=>0};
  const live=new LiveEngine(engine);
  live.document={nodes:[{id:7,kind:'obj',text:'else/keyboard',flags:65}],wires:[]};
  live.bridge(live.document.nodes[0]);live.refreshArrays(live.document);
  live.clearGops();assert.equal(live.runtimeArrays.has(7),false);
  engine.HEAPF32[61]=100;
  const messages=[];live.readArrays(message=>messages.push(message));
  assert.equal(messages.length,1);assert.equal(messages[0].key,'7');
  assert.equal(messages[0].samples[60],100);
});
