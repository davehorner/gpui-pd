import assert from 'node:assert/strict';
const [url,token]=process.argv.slice(2);assert.ok(url&&token,'Usage: node scripts/test-mcp-relay.mjs MCP_URL TOKEN');
let session,id=0;
async function rpc(method,params){
  const response=await fetch(url,{method:'POST',headers:{'Content-Type':'application/json','Accept':'application/json, text/event-stream','MCP-Protocol-Version':'2025-11-25',...(session?{'Mcp-Session-Id':session}:{})},body:JSON.stringify({jsonrpc:'2.0',id:++id,method,params})});
  assert.ok(response.ok,`${response.status}`);session=response.headers.get('Mcp-Session-Id')??session;const body=await response.text();
  const value=body.startsWith('{')?JSON.parse(body):body.split('\n').filter(line=>line.startsWith('data:')&&line.slice(5).trim()).map(line=>JSON.parse(line.slice(5))).find(item=>item.id===id);
  assert.ok(!value.error,JSON.stringify(value));return value.result;
}
await rpc('initialize',{protocolVersion:'2025-11-25',capabilities:{},clientInfo:{name:'relay-test',version:'1'}});
async function open(id,secret=token){const endpoint=new URL(url);endpoint.protocol=endpoint.protocol==='https:'?'wss:':'ws:';endpoint.pathname=`/bridge/${id}`;endpoint.searchParams.set('token',secret);const socket=new WebSocket(endpoint);await new Promise((resolve,reject)=>{socket.onopen=resolve;socket.onerror=()=>reject(Error('Handshake rejected'));});socket.onmessage=event=>{const request=JSON.parse(event.data);socket.send(JSON.stringify({id:request.id,result:id}));};return socket;}
const list=async()=>JSON.parse((await rpc('tools/call',{name:'list_workspaces',arguments:{}})).content[0].text);
const call=workspace=>rpc('tools/call',{name:'pd_command',arguments:{workspace,action:'title'}});
const sockets=[];
try{
  await assert.rejects(open('bad-token','wrong-token'));
  const first=await open('tab_a');sockets.push(first);const second=await open('tab_b');sockets.push(second);
  await assert.rejects(open('tab_a'));
  assert.equal((await call('remote/tab_a')).content[0].text,'tab_a');assert.equal((await call('remote/tab_b')).content[0].text,'tab_b');
  const workspaces=await list();assert.ok(workspaces.some(item=>item.id==='remote/tab_a'));assert.ok(workspaces.some(item=>item.id==='remote/tab_b'));
  first.onmessage=()=>{};const pending=call('remote/tab_a');await new Promise(resolve=>setTimeout(resolve,50));first.close();
  const failed=await pending;assert.ok(failed.isError);assert.match(failed.content[0].text,/disconnected|unavailable/);
  await new Promise(resolve=>setTimeout(resolve,100));assert.ok(!(await list()).some(item=>item.id==='remote/tab_a'));
  const again=await open('tab_a');sockets.push(again);assert.equal((await call('remote/tab_a')).content[0].text,'tab_a');
  console.log('PASS bridge authentication, duplicate-ID isolation, two tabs, disconnect cleanup, pending-request failure and reconnect');
}finally{for(const socket of sockets)socket.close();}
