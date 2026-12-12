import assert from 'node:assert/strict';
globalThis.document={addEventListener(){}};
const {ScriptSchedule}=await import('../web/editor-host.js');
let next=0;const timers=new Map(),removed=[];const clock=new ScriptSchedule(function(callback,delay){assert.equal(this,globalThis);const id=++next;timers.set(id,{callback:()=>{timers.delete(id);callback();},delay});return id;},function(id){assert.equal(this,globalThis);removed.push(id);timers.delete(id);});
let output=[];clock.cancel();clock.schedule(100,()=>output.push('old'));const stale=[...timers.values()][0].callback;
for(let click=0;click<50;click++){clock.cancel();clock.schedule(100,()=>output.push(click));}
assert.equal(timers.size,1);stale();assert.deepEqual(output,[]);[...timers.values()][0].callback();assert.deepEqual(output,[49]);assert.equal(clock.pending.size,0);
clock.schedule(200,()=>output.push('after stop'));clock.cancel();assert.equal(timers.size,0);assert.equal(clock.pending.size,0);assert.equal(removed.length,51);
console.log('PASS: repeated runs cancel old timers; stale callbacks cannot fire; stop clears pending work');
