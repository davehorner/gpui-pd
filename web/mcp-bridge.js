// Optional outbound bridge. No listener, dependency, npm, or saved credentials.
export const MCP_ACTIONS = new Set(['group','arrangement','menu','save-patch-folder','document-command','settings','progress-comment','session','split-view','documents','tour-comment','thinking-comment','source-line','assist','new','edit-object','agent-reference','agent-wire','wire-geometry','assistant-guarded','speech','narrate','narration-comment','assistant-stop','catalog','screenshot','agent-pointer','user-pointer','assistant','javascript','fullscreen','fullscreen_controls','fullwindow','chrome','sidebar','status','dock','canvas-view','canvas-pan','help','controls','interact','record-interactions','clear-interactions','interaction-log','examples','title','source','source-update','current','snapshot','selection','meters','console','clear-console','levels','example','start','stop','message','volume','mute','load','add','connect','disconnect','select','delete','undo','redo','enter','parent']);
export function connectMcpBridge({url,token,id='browser',execute,onStatus=()=>{},WebSocketClass=globalThis.WebSocket,reconnect=true}) {
  if(typeof execute!=='function')throw new Error('An editor command handler is required');
  if(!/^[a-zA-Z0-9_-]{1,64}$/.test(id))throw new Error('Invalid bridge ID');
  if(typeof token!=='string'||token.length<32)throw new Error('Bridge token must have at least 32 characters');
  const endpoint=new URL(url);
  if(endpoint.protocol==='http:')endpoint.protocol='ws:';
  if(endpoint.protocol==='https:')endpoint.protocol='wss:';
  if(!['ws:','wss:'].includes(endpoint.protocol)||endpoint.username||endpoint.password)throw new Error('Expected a WebSocket relay URL');
  endpoint.pathname=`/bridge/${id}`;endpoint.search='';endpoint.hash='';endpoint.searchParams.set('token',token);
  let socket,closed=false,timer,delay=100,generation=0;
  const connect=()=>{
    if(closed)return;
    const current=++generation;
    let queued=0,tail=Promise.resolve();
    socket=new WebSocketClass(endpoint.href);
    const connection=socket;
    connection.onopen=()=>{if(current!==generation)return;delay=100;onStatus('connected');};
    connection.onmessage=event=>{
      if(current!==generation||closed)return;
      if(typeof event.data!=='string'||event.data.length>4*1024*1024||queued>=64){connection.close(1009,'Bridge limit');return;}
      let request;try{request=JSON.parse(event.data);}catch{connection.close(1007,'Invalid JSON');return;}
      queued++;
      tail=tail.then(async()=>{
        if(closed||current!==generation)return;
        const response={id:request.id};
        try{
          if(typeof request.id!=='string'||!MCP_ACTIONS.has(request.action)||typeof request.argument!=='string'||request.argument.length>1024*1024)throw new Error('Invalid editor request');
          if(!Number.isFinite(request.expiresAt)||Date.now()>request.expiresAt)throw new Error('Editor request expired');
          response.result=String(await execute(request.action,request.argument));
          if(response.result.length>4*1024*1024-1024)throw new Error('Editor response exceeds bridge limit');
        }catch(error){delete response.result;response.error=String(error.message??error);}
        if(!closed&&current===generation&&connection.readyState===1)connection.send(JSON.stringify(response));
      }).finally(()=>queued--);
    };
    connection.onclose=()=>{
      if(current!==generation||closed)return;
      ++generation;onStatus('disconnected');
      if(reconnect){timer=setTimeout(connect,delay);delay=Math.min(delay*2,2000);}
    };
    connection.onerror=()=>{}; // close reports status and reconnects without leaking credentials.
  };
  connect();
  return {disconnect(){closed=true;++generation;clearTimeout(timer);socket?.close();onStatus('disconnected');},get connected(){return socket?.readyState===1&&!closed;}};
}
export function connectMcpFromLocation(execute,location=globalThis.location,onStatus=()=>{}){
  if(!location)return null;
  const params=new URL(location.href).searchParams;
  const url=params.get('pd-mcp');if(!url)return null;
  return connectMcpBridge({url,token:params.get('pd-mcp-token'),id:params.get('pd-mcp-id')??'browser',execute,onStatus});
}
