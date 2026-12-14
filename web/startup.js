const helpFilterKeys=['library','sound','status','controls','console','interaction','audition','platform','files'];
export function exampleLinkValue(example,examples){
  const name=example.path.split('/').at(-1);
  return examples.filter(e=>e.path.split('/').at(-1)===name).length>1?example.path:name;
}
export function parseHelpRoute(href){
  const p=new URL(href).searchParams;
  const raw=p.get('duration'),duration=raw===null?5:Number(raw);
  if(!Number.isInteger(duration)||duration<1||duration>3600)throw Error('Duration must be 1..3600 seconds');
  const filters={};for(const key of helpFilterKeys)if(p.has(key))filters[key]=p.get(key);
  if(p.has('q'))filters.query=p.get('q');
  return {catalog:p.has('catalog')||(p.has('help')&&!p.get('help')),help:p.get('help')||null,example:p.get('example')||null,play:p.has('play'),paused:p.has('paused'),duration,filters};
}
export function helpRouteUrl(href,{catalog=false,help=null,example=null,play=false,paused=false,duration=5,filters={}}){
  const url=new URL(href),p=url.searchParams;
  for(const key of ['example','help','search','catalog','play','paused','duration','q',...helpFilterKeys])p.delete(key);
  if(catalog)p.set('catalog','');if(help)p.set('help',help);else if(example)p.set('example',example);
  if(play){p.set('play','');if(paused)p.set('paused','');}
  if(play||duration!==5)p.set('duration',String(duration));
  if(catalog||play){
    if(filters.query)p.set('q',filters.query);
    for(const key of helpFilterKeys)if(filters[key]&&!['All','all'].includes(filters[key]))p.set(key,filters[key]);
  }
  return new URL(url.href.replace(/([?&])(catalog|play|paused)=(?=&|#|$)/g,'$1$2'));
}
export function resolveHelpExample(examples,value){
  const matches=examples.filter(e=>(e.category??'').startsWith('Help')&&(e.id===value||e.path===value||e.path.split('/').at(-1)===value||e.path.split('/').at(-1).replace(/-help\.pd$/,'')===value));
  const exact=matches.find(e=>e.id===value||e.path===value);
  if(exact)return exact;
  if(matches.length!==1)throw Error(matches.length?'Help name is ambiguous; use its catalog ID.':'Unknown help patch: '+value);
  return matches[0];
}
// GPUI creates its workspace asynchronously after wasm.run() returns.
export async function waitForWorkspace(wasm,{timeoutMs=30000,pollMs=16}={}){
  const deadline=performance.now()+timeoutMs;
  while(true){
    try{
      const workspaces=JSON.parse(wasm.mcp_editor_command('','workspaces',''));
      if(workspaces.some(workspace=>workspace.id==='editor'&&workspace.ready))return;
    }catch(error){
      if(!['Editor is still starting','Unknown workspace'].includes(String(error)))throw error;
    }
    if(performance.now()>=deadline)throw Error('The editor did not finish starting. Please reload to try again.');
    await new Promise(resolve=>setTimeout(resolve,pollMs));
  }
}
