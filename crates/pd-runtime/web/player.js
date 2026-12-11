// Reusable e_midi-compatible Pd backend. The host owns its AudioContext and gain graph.
export async function createPdPlayer(context, destination, base=new URL('./',import.meta.url),embedded={}) {
  const fetchFile=async(name,binary=false)=>{
    const response=await fetch(new URL(name,base));if(!response.ok)throw new Error(`Pd asset ${name}: HTTP ${response.status}`);
    return binary?response.arrayBuffer():response.text();
  };
  const [binary,patch,voice]=await Promise.all([fetchFile('engine/pd-engine.wasm',true),embedded.patch??fetchFile('patches/midi.pd'),embedded.voice??fetchFile('patches/emidi-voice.pd')]);
  const wasmModule=await WebAssembly.compile(binary);
  await context.audioWorklet.addModule(new URL('midi-worklet.js',base));
  const node=new AudioWorkletNode(context,'pd-runtime-midi',{numberOfInputs:0,numberOfOutputs:1,outputChannelCount:[2],processorOptions:{wasmModule,patch,voice}});
  let resolveReady,rejectReady,ready=false,closed=false,meters={rms:[-100,-100],peak:[-100,-100]},error='';
  let songId='',songHash='',loading=Promise.resolve(),resolveLoad,rejectLoad;
  const output=context.createGain();output.connect(destination);
  const initialized=new Promise((resolve,reject)=>{resolveReady=resolve;rejectReady=reject;});
  const timeout=setTimeout(()=>rejectReady(new Error('Pd worklet initialization timed out')),15000);
  node.port.onmessage=({data})=>{
    if(data.type==='ready'){ready=true;clearTimeout(timeout);resolveReady();}
    else if(data.type==='song-loaded'){songId=data.id;ready=true;error='';resolveLoad?.();}
    else if(data.type==='meters')meters=data;
    else if(data.type==='error'){error=data.text;ready=false;clearTimeout(timeout);rejectReady(new Error(error));rejectLoad?.(new Error(error));}
  };
  node.onprocessorerror=()=>{ready=false;error='Pd audio processor stopped';rejectReady(new Error(error));rejectLoad?.(new Error(error));};
  try {await initialized;node.connect(output);}catch(e){output.disconnect();node.disconnect();node.port.close();throw e;}
  return {
    loadSong(id,expectedHash='',catalog){
      const operation=loading.catch(()=>{}).then(async()=>{
      if(closed)throw new Error('Pd player is closed');
      if(id===songId&&expectedHash===songHash&&ready)return;
      ready=false;
      const load=async()=>{
        if(!id){node.port.postMessage({type:'load-song',id:'',patch,files:[]});return;}
        if(!catalog)throw new Error('Embedded Pd song catalog is missing');
        if(expectedHash&&catalog.assetHash!==expectedHash)throw new Error('Pd song assets do not match this e_midi build');
        const {files}=catalog;
        const song=catalog.songs.find(s=>s.id===id);if(!song)throw new Error('Pd song is not bundled: '+id);
        const source=files.find(f=>f.name===song.patch);if(!source)throw new Error('Pd entry patch missing');
        const patchText=source.text??new TextDecoder().decode(source.bytes);
        node.port.postMessage({type:'load-song',id,hash:expectedHash,patch:patchText,patchName:song.patch,files,autonomous:!!song.autonomous});
      };
      const completed=new Promise((resolve,reject)=>{resolveLoad=resolve;rejectLoad=reject;});
      const loadTimeout=setTimeout(()=>rejectLoad?.(new Error('Pd song loading timed out')),15000);
      void load().catch(e=>{error=e.message;rejectLoad(e);});
      try{await completed;songHash=expectedHash;}finally{clearTimeout(loadTimeout);resolveLoad=rejectLoad=undefined;}
      });
      loading=operation;return operation;
    },
    note(at,length,channel,key,velocity,program){if(ready&&!closed)node.port.postMessage({type:'note',at,length,channel,key,velocity,program});},
    clear(){if(!closed)node.port.postMessage({type:'clear'});meters={rms:[-100,-100],peak:[-100,-100]};},
    transpose(value){if(!closed)node.port.postMessage({type:'transpose',value});},
    transport(at,position,running,reset=false,rate=1){if(ready&&!closed)node.port.postMessage({type:'transport',id:songId,hash:songHash,at,position,running,reset,rate});},
    setActive(active){output.gain.setValueAtTime(active?1:0,context.currentTime);},
    get songId(){return songId;},get assetHash(){return songHash;},get ready(){return ready&&!closed;},get error(){return error;},get meters(){return meters;},
    dispose(){if(closed)return;closed=true;ready=false;rejectLoad?.(new Error('Pd player disposed'));clearTimeout(timeout);node.disconnect();output.disconnect();node.port.close();},
  };
}
