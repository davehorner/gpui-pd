// Real Rust transformations -> real upstream Pd WASM, without npm packages.
import {spawnSync} from 'node:child_process';
import {readFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
import createEngine from '../web/engine/pd-engine.js';
import {LiveEngine} from '../web/live-engine.js';
const fixtures=spawnSync('cargo',['run','--quiet','--example','trigger-fixtures'],{cwd:new URL('..',import.meta.url),encoding:'utf8',maxBuffer:8*1024*1024});
if(fixtures.status!==0)throw new Error(fixtures.stderr||fixtures.error||'Rust fixtures failed');
const cases=JSON.parse(fixtures.stdout);
const module=await WebAssembly.compile(await readFile(new URL('../web/engine/pd-engine.wasm',import.meta.url)));
async function instance(){
  const trace=[],prints=[];
  const engine=await createEngine({instantiateWasm(imports,ready){const instance=new WebAssembly.Instance(module,imports);ready(instance,module);return instance.exports;},onPdPrint:text=>prints.push(text),onPdFloat:(name,value)=>trace.push([name,'float',value]),onPdBang:name=>trace.push([name,'bang']),onPdSymbol:(name,value)=>trace.push([name,'symbol',value]),onPdList:(name,values)=>trace.push([name,'list',values]),onPdMessage:(name,selector,values)=>trace.push([name,selector,values])});
  assert.equal(engine._gpui_pd_init(48000),0);engine.FS.mkdir('/patches');
  const live=new LiveEngine(engine);
  const float=engine.cwrap('libpd_float','number',['string','number']),symbol=engine.cwrap('libpd_symbol','number',['string','string']);
  const start=engine.cwrap('libpd_start_message','number',['number']),addFloat=engine.cwrap('libpd_add_float',null,['number']),addSymbol=engine.cwrap('libpd_add_symbol',null,['string']);
  const finishList=engine.cwrap('libpd_finish_list','number',['string']),finishMessage=engine.cwrap('libpd_finish_message','number',['string','string']);
  return {engine,live,trace,prints,send(kind){if(kind==='float')float('test',19);else if(kind==='symbol')symbol('test','hello');else{start(2);addFloat(7);addSymbol('tone');if(kind==='list')finishList('test');else finishMessage('test','custom');}}};
}
for(const {name,documents} of cases){
  const edited=await instance(),reference=await instance();
  edited.live.load(documents[0]);reference.live.load(documents[0]);
  for(const receiver of ['first','second','third','sibling']){edited.live.api.bind(receiver);reference.live.api.bind(receiver);}
  const address=edited.engine._gpui_pd_object_address(7),root=edited.engine._gpui_pd_dollarzero();
  const check=()=>{
    for(const kind of ['float','symbol','list','custom']){
      edited.trace.length=0;reference.trace.length=0;
      edited.send(kind);reference.send(kind);
      assert.deepEqual(edited.trace,reference.trace,`${name}/${kind}: message type/value/order changed`);
      assert.equal(edited.trace.at(-1)?.[0],'sibling',`${name}: incoming fanout was reordered`);
      if(name==='anything-fanout')assert.deepEqual(edited.trace.map(event=>event[1]),Array(4).fill(kind),'Hooks must distinguish actual message types');
    }
    for(let i=0;i<4;i++){
      const a=edited.engine._gpui_pd_render()>>2,b=reference.engine._gpui_pd_render()>>2;
      assert.deepEqual([...edited.engine.HEAPF32.slice(a,a+128)],[...reference.engine.HEAPF32.slice(b,b+128)],`${name}: oscillator state changed`);
    }
    assert.equal(edited.engine._gpui_pd_object_address(7),address);assert.equal(edited.engine._gpui_pd_dollarzero(),root);
  };
  check();
  for(const doc of documents.slice(1)){const stats=edited.live.sync(doc);assert.deepEqual(stats.errors,[]);assert.equal(stats.reloaded,false);check();}
  // Undo all transformations, then redo; all keep the same audio and trace.
  for(const doc of [...documents].reverse().slice(1)){assert.deepEqual(edited.live.sync(doc).errors,[]);check();}
  for(const doc of documents.slice(1)){assert.deepEqual(edited.live.sync(doc).errors,[]);check();}
  if(name==='ordinary-fanout')assert.ok(edited.prints.some(text=>/inlet: expected 'float' but got 'symbol'/.test(text)),'Invalid typed-inlet input must report an error without trapping');
  console.log(`PASS: ${name}: live transform/undo/redo preserves typed messages, fanout order, object identity and PCM`);
}
