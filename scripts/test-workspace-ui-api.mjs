import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {runInNewContext} from 'node:vm';
import {test} from 'node:test';
test('native console UI helpers use the shared command API and preserve scheduled arguments',async()=>{
 const calls=[],context={__pdPrint:()=>{},__pdCommand:(name,argument)=>{calls.push([name,argument]);return '{}';}};
 runInNewContext(await readFile(new URL('../src/console-api.js',import.meta.url),'utf8'),context);
 context.pd.sidebar(false);context.pd.setStatus('Loading',{progress:.4});context.pd.scheduleCommand(1000,'sidebar',{visible:true});context.pd.dock({panel:'source'});
 assert.deepEqual(calls.map(([name,arg])=>[name,JSON.parse(arg)]),[
  ['sidebar',{visible:false}],['status',{text:'Loading',progress:.4}],
  ['schedule-command',{delay:1000,command:'sidebar',argument:'{"visible":true}'}],['dock',{panel:'source'}]
 ]);
});
