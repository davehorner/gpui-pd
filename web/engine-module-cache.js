import {fetchWithProgress} from './download-status.js';
let compiled;
export function engineModule(){return compiled??=(async()=>{
 const info=await fetch(new URL('../build-info.json',import.meta.url),{cache:'no-cache'}).then(r=>r.json()).catch(()=>null);
 const version=info?.assets?.find(a=>a.file==='web/engine/pd-engine.wasm')?.sha256;
 const url=new URL('./engine/pd-engine.wasm',import.meta.url);if(version)url.searchParams.set('v',version);
 const response=await fetchWithProgress(url,{label:'Downloading audio engine'});
 const wasmModule=response.headers?.get('Content-Type')?.split(';')[0]==='application/wasm'?await WebAssembly.compileStreaming(response):await WebAssembly.compile(await response.arrayBuffer());
 const workletUrl=new URL('./pd-worklet.js',import.meta.url);if(version)workletUrl.searchParams.set('v',version);
 return {wasmModule,workletUrl};
})().catch(error=>{compiled=undefined;throw error;});}
