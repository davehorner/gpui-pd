// Per-document synthesis and playback. No SpeechSynthesis shared utterance queue.
const channels=new Map();let audio;
function context(){audio??=new (globalThis.AudioContext||globalThis.webkitAudioContext)();return audio;}
export function createChannel(key,profile){
 if(channels.has(key))return channels.get(key);
 const state={id:0,speaking:false,error:null,phase:'idle',profile:profile%8,voice:`Flite ${profile%2?'kal16':'kal'} / pitch ${90+(profile%8)*17}`};
 let worker,source,timeout;
 const channel={state,
  stop(){state.id++;state.speaking=false;state.phase='idle';clearTimeout(timeout);worker?.terminate();worker=null;if(source){source.onended=null;try{source.stop();}catch{}source.disconnect();source=null;}},
  async speak(text,id){
   channel.stop();state.id=id;state.speaking=true;state.phase='synthesizing';state.error=null;
   const fail=error=>{if(state.id!==id)return;state.error=String(error);state.speaking=false;state.phase='failed';clearTimeout(timeout);worker?.terminate();worker=null;};
   try{
    const ctx=context();await ctx.resume();if(state.id!==id)return;
    if(ctx.state!=='running')throw Error('Tap the document to enable speech audio');
    worker=new Worker(new URL('./speech-worker.js',import.meta.url),{type:'module'});
    worker.onerror=event=>fail(event.message||'Speech worker failed');
    worker.onmessage=({data})=>{
     if(state.id!==id||data.id!==id)return;
     if(data.error){fail(data.error);return;}
     try{const buffer=ctx.createBuffer(1,data.pcm.length,data.rate);buffer.copyToChannel(data.pcm,0);
      source=ctx.createBufferSource();source.buffer=buffer;source.connect(ctx.destination);
      source.onended=()=>{if(state.id===id){state.speaking=false;state.phase='idle';clearTimeout(timeout);source?.disconnect();source=null;}};
      state.phase='playing';source.start();worker.terminate();worker=null;
     }catch(error){fail(error);}
    };
    timeout=setTimeout(()=>fail('Document speech timed out'),180000);
    worker.postMessage({text,id,profile:state.profile});
   }catch(error){fail(error);}
  },
  dispose(){channel.stop();channels.delete(key);}
 };
 channels.set(key,channel);return channel;
}
// A real user gesture can unlock all current and future document speech channels.
if(typeof document!=='undefined')for(const event of ['pointerdown','touchend','keydown'])document.addEventListener(event,()=>{try{context().resume().catch(()=>{});}catch{}},{passive:true});
export function stopAll(){for(const c of channels.values())c.stop();}
