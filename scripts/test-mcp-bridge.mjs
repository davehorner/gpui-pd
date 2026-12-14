import {test} from 'node:test';
import assert from 'node:assert/strict';
import {connectMcpBridge,connectMcpFromLocation} from '../web/mcp-bridge.js';
class Socket {
  static instances=[];
  constructor(url){this.url=url;this.readyState=1;this.sent=[];Socket.instances.push(this);}
  send(text){this.sent.push(JSON.parse(text));}
  close(){this.readyState=3;this.onclose?.();}
  request(value){this.onmessage({data:JSON.stringify(value)});}
}
const options=execute=>({url:'http://127.0.0.1:8765/mcp',token:'x'.repeat(32),id:'test',execute,WebSocketClass:Socket,reconnect:false});
const settle=()=>new Promise(resolve=>setImmediate(resolve));
test('bridge validates commands, propagates results/errors, and skips expired requests',async()=>{
  const calls=[];const bridge=connectMcpBridge(options(async(action,argument)=>{calls.push([action,argument]);if(action==='example')throw Error('missing');return 'patch';}));
  const socket=Socket.instances.at(-1);assert.match(socket.url,/ws:\/\/127.0.0.1:8765\/bridge\/test/);
  for(const [id,action,expiresAt]of [['a','source',Date.now()+10000],['b','example',Date.now()+10000],['c','source',Date.now()-1],['d','exec',Date.now()+10000]])socket.request({id,action,argument:'',expiresAt});
  await settle();assert.equal(socket.sent[0].result,'patch');assert.equal(socket.sent[1].error,'missing');assert.match(socket.sent[2].error,/expired/);assert.match(socket.sent[3].error,/Invalid/);assert.equal(calls.length,2);bridge.disconnect();
});
test('disconnect cancels queued mutations and stale replies',async()=>{
  let release;const done=new Promise(resolve=>release=resolve);let calls=0;
  const bridge=connectMcpBridge(options(async()=>{calls++;await done;return 'ok';}));const socket=Socket.instances.at(-1);
  for(let i=0;i<2;i++)socket.request({id:String(i),action:'add',argument:'{}',expiresAt:Date.now()+10000});
  await settle();bridge.disconnect();release();await settle();assert.equal(calls,1);assert.equal(socket.sent.length,0);
});
test('queued requests are bounded and malformed frames close the connection',()=>{
  const bridge=connectMcpBridge(options(()=>new Promise(()=>{})));const socket=Socket.instances.at(-1);
  for(let i=0;i<65;i++)socket.request({id:String(i),action:'title',argument:'',expiresAt:Date.now()+10000});
  assert.equal(socket.readyState,3);bridge.disconnect();
});
test('connection is opt-in and rejects weak credentials/invalid IDs',()=>{
  assert.equal(connectMcpFromLocation(()=>'',{href:'https://example.test/?example=demo.pd'}),null);
  assert.throws(()=>connectMcpBridge({...options(()=>''),token:'short'}),/token/);
  assert.throws(()=>connectMcpBridge({...options(()=>''),id:'../x'}),/ID/);
});


test('bridge forwards portable assist controls without interpreting their timeline',async()=>{
  const calls=[];const bridge=connectMcpBridge(options((action,argument)=>{calls.push([action,JSON.parse(argument)]);return '{"playing":true}';}));
  const socket=Socket.instances.at(-1);socket.request({id:'assist',action:'assist',argument:JSON.stringify({action:'play'}),expiresAt:Date.now()+10000});
  await settle();assert.deepEqual(calls,[['assist',{action:'play'}]]);assert.equal(JSON.parse(socket.sent[0].result).playing,true);bridge.disconnect();
});
