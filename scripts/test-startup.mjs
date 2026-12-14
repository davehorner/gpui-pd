import {test} from 'node:test';
import assert from 'node:assert/strict';
import {waitForWorkspace} from '../web/startup.js';
test('waits for asynchronous GPUI registration before allowing editor commands',async()=>{
  let calls=0;
  const wasm={mcp_editor_command(workspace,action){assert.equal(workspace,'');assert.equal(action,'workspaces');calls++;if(calls===1)throw 'Editor is still starting';return JSON.stringify(calls<4?[]:[{id:'editor',ready:true}]);}};
  await waitForWorkspace(wasm,{pollMs:0});assert.equal(calls,4);
});
test('times out without hiding unrelated startup failures',async()=>{
  await assert.rejects(waitForWorkspace({mcp_editor_command:()=> '[]'},{timeoutMs:0}),/did not finish starting/);
  await assert.rejects(waitForWorkspace({mcp_editor_command(){throw Error('GPU unavailable');}}),/GPU unavailable/);
});
import {parseHelpRoute,helpRouteUrl,resolveHelpExample} from '../web/startup.js';
import {exampleLinkValue} from '../web/startup.js';
test('example links retain the folder for duplicate lesson filenames',()=>{
 const a={path:'app/Part.One/lesson.pd'},b={path:'app/Part.Two/lesson.pd'};
 assert.equal(exampleLinkValue(a,[a,b]),a.path);
 assert.equal(exampleLinkValue(a,[a]),'lesson.pd');
});

test('help routes distinguish patches, catalog and reproducible filtered playlists',()=>{
 const filters={query:'osc',library:'ELSE',sound:'on_load',platform:'wasm',status:'all'};
 const url=helpRouteUrl('https://example.test/pd/?example=demo.pd&keep=1#anchor',{catalog:true,help:'else-help-osc~-help.pd',play:true,duration:2,filters});
 assert(!url.searchParams.has('example'));
 assert.equal(url.searchParams.get('keep'),'1');assert.equal(url.hash,'#anchor');
 const route=parseHelpRoute(url.href);
 assert.equal(route.catalog,true);assert.equal(route.play,true);assert.equal(route.help,'else-help-osc~-help.pd');assert.equal(route.duration,2);
 assert.deepEqual(route.filters,{library:'ELSE',sound:'on_load',platform:'wasm',query:'osc'});
 assert.equal(helpRouteUrl('https://example.test/',{catalog:true}).search,'?catalog');
 assert.equal(parseHelpRoute('https://example.test/?catalog').duration,5);
 assert.equal(parseHelpRoute('https://example.test/?help=osc~').catalog,false);
 assert.throws(()=>parseHelpRoute('https://example.test/?catalog&duration=0'),/Duration/);
 assert.throws(()=>parseHelpRoute('https://example.test/?catalog&duration=1.5'),/Duration/);
 const example=helpRouteUrl('https://example.test/?help=osc~',{catalog:true,example:'1.poly.synth.pd',play:true,duration:3,filters:{library:'Examples'}});
 assert(!example.searchParams.has('help'));assert.equal(parseHelpRoute(example.href).example,'1.poly.synth.pd');
 assert.equal(parseHelpRoute(example.href).filters.library,'Examples');
});
test('help accepts catalog IDs and filenames or object names without choosing ambiguous libraries',()=>{
 const examples=[{id:'pd-help-osc~-help.pd',category:'Help / Pure Data',path:'doc/osc~-help.pd'},{id:'else-help-osc~-help.pd',category:'Help / ELSE',path:'else/osc~-help.pd'},{id:'demo',category:'Examples',path:'demo.pd'}];
 assert.equal(resolveHelpExample(examples,'pd-help-osc~-help.pd').id,examples[0].id);
 assert.equal(resolveHelpExample(examples,'else/osc~-help.pd').id,examples[1].id);
 assert.equal(resolveHelpExample(examples.slice(0,1),'osc~-help.pd').id,examples[0].id);
 assert.equal(resolveHelpExample(examples.slice(0,1),'osc~').id,examples[0].id);
 assert.throws(()=>resolveHelpExample(examples,'osc~'),/ambiguous/);
 assert.throws(()=>resolveHelpExample(examples,'demo.pd'),/Unknown help/);
});
