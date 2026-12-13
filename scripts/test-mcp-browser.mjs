// Real browser/WASM integration; no npm dependencies.
// Requires a running relay and dist/ server, and Chrome installed locally.
import {spawn,spawnSync} from 'node:child_process';
import {readFile,mkdir} from 'node:fs/promises';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';
const [relay,site,token]=process.argv.slice(2);
assert.ok(relay&&site&&token,'Usage: node scripts/test-mcp-browser.mjs RELAY_URL SITE_URL TOKEN');
const profile=resolve('target/mcp-chrome-'+Date.now());await mkdir(profile,{recursive:true});
const chrome=spawn(process.env.CHROME_PATH??'C:/Program Files/Google/Chrome/Application/chrome.exe',['--headless=new','--no-first-run','--no-default-browser-check','--remote-debugging-port=0','--remote-allow-origins=http://localhost','--autoplay-policy=no-user-gesture-required',`--user-data-dir=${profile}`,'about:blank'],{windowsHide:true,stdio:'ignore'});
const sleep=ms=>new Promise(resolve=>setTimeout(resolve,ms));
let ws;
try{
  let port;for(let i=0;i<100;i++){try{port=(await readFile(profile+'/DevToolsActivePort','utf8')).split('\n')[0];break;}catch{await sleep(100);}}
  assert.ok(port,'Chrome did not start');
  const pages=await(await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  ws=new WebSocket(pages.find(page=>page.type==='page').webSocketDebuggerUrl);
  await new Promise((resolve,reject)=>{ws.onopen=resolve;ws.onerror=reject;});
  let serial=0;const pending=new Map();
  ws.onmessage=event=>{const value=JSON.parse(event.data);if(value.id){const callback=pending.get(value.id);pending.delete(value.id);callback?.(value);}};
  const cdp=async(method,params={})=>{const id=++serial;return new Promise((resolve,reject)=>{const timer=setTimeout(()=>{pending.delete(id);reject(Error(`CDP timeout ${method}`));},10000);pending.set(id,value=>{clearTimeout(timer);value.error?reject(Error(JSON.stringify(value.error))):resolve(value.result);});ws.send(JSON.stringify({id,method,params}));});};
  const url=new URL(site);url.searchParams.set('pd-mcp',relay);url.searchParams.set('pd-mcp-token',token);url.searchParams.set('pd-mcp-id','browser');
  await cdp('Page.navigate',{url:url.href});
  const expectedExample=new URL(site).searchParams.get("example");
  let ready=false;
  for(let i=0;i<150;i++){
    const result=await cdp('Runtime.evaluate',{expression:"globalThis.pd?.command('title','')",returnByValue:true});
    if(!result.exceptionDetails&&result.result?.value?.endsWith?.(".pd")&&(!expectedExample||result.result.value===expectedExample)){ready=true;break;}await sleep(200);
  }
  if(!ready){const error=await cdp('Runtime.evaluate',{expression:'document.body.innerText',returnByValue:true});throw Error(JSON.stringify(error));}
  const run=()=>{const result=spawnSync('python',['scripts/test-mcp.py','--url',relay,'--workspace','remote/browser','--exercise'],{encoding:'utf8',timeout:60000,windowsHide:true});process.stdout.write(result.stdout);assert.equal(result.status,0,result.stderr);};
  run();
  await cdp('Page.reload');await sleep(2500);run();
  console.log('PASS real Chrome WASM editor through MCP, including reload/reconnect');
}finally{ws?.close();chrome.kill();}
