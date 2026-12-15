// Browser bootstrap and in-editor download status; no application data is staged.
export function reportDownload(detail){
  if(typeof globalThis.dispatchEvent==='function'&&typeof CustomEvent==='function')globalThis.dispatchEvent(new CustomEvent('pd-download',{detail}));
}
export async function fetchWithProgress(url,{label='Downloading',totalBytes=0,fetcher=fetch,onProgress=reportDownload}={}){
  const id=String(url);let loaded=0;
  const update=(phase,extra={})=>onProgress({id,label,phase,loaded,total:totalBytes,...extra});
  update('download');
  try{
    const response=await fetcher(url);if(!response.ok)throw Error(`Download failed (${response.status})`);
    if(!totalBytes&&!response.headers?.get('Content-Encoding'))totalBytes=Number(response.headers?.get('Content-Length'))||0;
    if(!response.body){const bytes=await response.arrayBuffer();loaded=bytes.byteLength;update('done');return new Response(bytes,{headers:{'Content-Type':response.headers?.get('Content-Type')??'application/octet-stream'}});}
    // Preserve the fetched response's URL/identity for WASM streaming code cache.
    // A separate clone observes progress without replacing the compiler's input.
    const reader=response.clone().body.getReader();
    response.progressDone=(async()=>{try{while(true){const result=await reader.read();if(result.done){update('done');break;}loaded+=result.value.byteLength;update('download');}}catch(error){update('error',{label:'Download failed. Please retry.'});}})();
    return response;
  }catch(error){update('error',{label:'Download failed. Please retry.'});throw error;}
}
export function installDownloadStatus(){
  const bar=document.getElementById('download-status'),label=document.getElementById('download-label'),progress=document.getElementById('download-progress'),amount=document.getElementById('download-amount');
  if(!bar||!label||!progress||!amount)return;
  const tasks=new Map();let hideTimer;
  const bytes=n=>n>=1048576?`${(n/1048576).toFixed(1)} MB`:`${Math.round(n/1024)} KB`;
  globalThis.addEventListener('pd-download',({detail})=>{
    clearTimeout(hideTimer);
    if(detail.phase==='done')tasks.delete(detail.id);else tasks.set(detail.id,detail);
    if(!tasks.size){label.textContent='Ready';progress.value=1;amount.textContent='';hideTimer=setTimeout(()=>{bar.hidden=true;},700);return;}
    const active=[...tasks.values()];bar.hidden=false;
    label.textContent=active.map(task=>task.label).join(' · ');
    const downloading=active.filter(task=>task.phase==='download'),total=downloading.reduce((n,t)=>n+(t.total||0),0),loaded=downloading.reduce((n,t)=>n+(t.loaded||0),0);
    if(downloading.length&&downloading.every(task=>task.total>0)){progress.value=Math.min(1,loaded/total);amount.textContent=`${bytes(loaded)} / ${bytes(total)}`;}
    else{progress.removeAttribute('value');amount.textContent=loaded?bytes(loaded):'';}
  });
}
