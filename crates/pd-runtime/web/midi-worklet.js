import createEngine from './engine/pd-engine.js';
// e_midi provides audio-clock timestamps. Pd commands are applied at 64-frame
// boundaries, with a bounded queue; no timers or allocations in the sample loop.
export class PdMidiScheduler {
  constructor(api){this.api=api;this.events=[];this.transpose=0;this.capacity=4096;}
  message(data){
    if(data.type==='clear'){this.events.length=0;this.api.clear();}
    else if(data.type==='transpose'){this.transpose=Math.max(-24,Math.min(24,Number(data.value)||0));this.api.transpose(this.transpose);}
    else if(data.type==='note'){
      if(![data.at,data.length,data.channel,data.key,data.velocity,data.program].every(Number.isFinite))return;
      if(data.length<=0||data.key<0||data.key>127||data.velocity<0||data.velocity>127||data.channel<0||data.channel>15)return;
      if(this.events.length>=this.capacity)return;
      let i=this.events.length;while(i>0&&this.events[i-1].at>data.at)i--;this.events.splice(i,0,data);
    }
  }
  dispatch(time){
    while(this.events.length&&this.events[0].at<=time){
      const note=this.events.shift(),remaining=note.length-Math.max(0,time-note.at);
      if(remaining>0)this.api.note({...note,length:Math.min(12,remaining)});
    }
  }
}
const WorkletBase=globalThis.AudioWorkletProcessor??class{};
class PdMidiProcessor extends WorkletBase {
  constructor(options){
    super();this.engine=null;this.frame=64;this.pending=[];this.meterFrames=0;this.energy=[0,0];this.peaks=[0,0];this.elapsed=0;this.autonomous=false;
    this.port.onmessage=({data})=>{
      if(this.scheduler&&data.type==='transport')this.setTransport(data);
      else if(this.scheduler&&data.type==='load-song')this.loadSong(data);
      else if(this.scheduler)this.scheduler.message(data);else if(this.pending.length<4096)this.pending.push(data);
    };
    globalThis.performance??={now:()=>currentTime*1000};
    createEngine({instantiateWasm:(imports,ready)=>{const module=options.processorOptions.wasmModule;const instance=new WebAssembly.Instance(module,imports);ready(instance,module);return instance.exports;},onPdPrint:text=>{if(/error:|couldn't create/i.test(text))this.port.postMessage({type:'error',text});}}).then(engine=>{
      this.engine=engine;const wrap=(name,result,args)=>engine.cwrap(name,result,args);
      if(engine._gpui_pd_init(sampleRate)!==0)throw new Error('Pd audio init failed');
      engine.FS.mkdirTree('/emidi');engine.FS.writeFile('/emidi/main.pd',options.processorOptions.patch);engine.FS.writeFile('/emidi/emidi-voice.pd',options.processorOptions.voice);
      if(wrap('gpui_pd_open_at','number',['string'])('/emidi')!==64)throw new Error('Pd MIDI patch failed to open');
      const start=wrap('libpd_start_message','number',['number']),add=wrap('libpd_add_float',null,['number']),finish=wrap('libpd_finish_list','number',['string']);
      const clear=wrap('libpd_bang','number',['string']),float=wrap('libpd_float','number',['string','number']);
      this.openAt=wrap('gpui_pd_open_at','number',['string']);this.receiver=null;this.original=options.processorOptions;
      this.scheduler=new PdMidiScheduler({note:n=>{
        if(this.receiver){start(4);const key=n.channel<=2?Math.max(0,Math.min(127,n.key+this.scheduler.transpose)):n.key;for(const v of[n.channel,key,n.velocity,n.length*1000])add(v);finish(this.receiver);}
        else {start(5);for(const value of [n.key,n.velocity,n.length*1000,n.program,n.channel])add(value);finish('emidi-note');}
      },clear:()=>{clear('emidi-clear');clear('pd-runtime-clear');},transpose:value=>float('emidi-transpose',value)});
      for(const message of this.pending)this.scheduler.message(message);this.pending=[];this.port.postMessage({type:'ready'});
    }).catch(error=>this.port.postMessage({type:'error',text:String(error.stack??error)}));
  }
  loadSong(data){
    try{
      this.songData=data;this.autonomous=!!data.autonomous;this.elapsed=0;this.clockState=null;this.pendingClock=null;this.lastLeft=this.lastRight=0;this.catchingUp=false;
      this.scheduler.message({type:'clear'});
      const directory=data.id?'/emidi/songs':'/emidi';this.engine.FS.mkdirTree(directory);
      for(const file of data.files){
        if(file.name.startsWith('/')||file.name.split('/').includes('..'))throw new Error('Invalid Pd song asset path');
        const path=directory+'/'+file.name;this.engine.FS.mkdirTree(path.slice(0,path.lastIndexOf('/')));this.engine.FS.writeFile(path,file.bytes??file.text);
      }
      const patchName=data.patchName??'main.pd';
      if(patchName.startsWith('/')||patchName.split('/').includes('..'))throw new Error('Invalid Pd entry path');
      const entryDirectory=patchName.includes('/')?directory+'/'+patchName.slice(0,patchName.lastIndexOf('/')):directory;
      this.engine.FS.mkdirTree(entryDirectory);
      this.engine.FS.writeFile(entryDirectory+'/main.pd',data.patch);
      if(this.openAt(entryDirectory)!==64)throw new Error('Pd song failed to open');
      this.receiver=data.id?`${this.engine._gpui_pd_dollarzero()}-events`:null;this.frame=64;
      this.port.postMessage({type:'song-loaded',id:data.id});
    }catch(error){this.port.postMessage({type:'error',text:String(error.stack??error)});}
  }
  setTransport(data){
    if(!this.autonomous||data.id!==this.songData.id||data.hash!==this.songData.hash)return;
    if(![data.at,data.position,data.rate].every(Number.isFinite)||data.position<0||data.rate<.995||data.rate>1.005)return;
    if(data.reset)this.loadSong(this.songData);
    this.pendingClock={at:data.at*sampleRate,position:data.position*sampleRate,running:data.running,rate:data.rate};
  }
  nextFrame(){
    if(this.frame===64){this.pointer=this.engine._gpui_pd_render()>>2;this.frame=0;}
    this.lastLeft=this.engine.HEAPF32[this.pointer+this.frame*2];this.lastRight=this.engine.HEAPF32[this.pointer+this.frame*2+1];this.frame++;this.elapsed++;
  }
  process(_inputs,outputs){
    const output=outputs[0];if(!this.scheduler||!output?.length)return true;
    const count=output[0].length;
    for(let i=0;i<count;i++){
      let audible=true;
      if(this.autonomous){
        const now=currentFrame+i;
        if(this.pendingClock&&now>=this.pendingClock.at){this.clockState=this.pendingClock;this.pendingClock=null;}
        const clock=this.clockState;
        audible=!!clock?.running;
        if(audible){
          const target=Math.floor(clock.position+(now-clock.at)*clock.rate);
          for(let step=0;step<4&&this.elapsed<=target;step++)this.nextFrame();
          this.catchingUp=this.elapsed<=target;audible=!this.catchingUp;
        }
      }else{
        if(this.frame===64)this.scheduler.dispatch((currentFrame+i)/sampleRate);
        this.nextFrame();
      }
      for(let channel=0;channel<output.length;channel++){
        const value=channel===0?this.lastLeft:this.lastRight;output[channel][i]=audible&&Number.isFinite(value)?value:0;
        if(channel<2){this.energy[channel]+=value*value;this.peaks[channel]=Math.max(this.peaks[channel],Math.abs(value));}
      }
    }
    this.meterFrames+=count;
    if(this.meterFrames>=sampleRate/20){
      const db=value=>Math.max(-100,20*Math.log10(Math.max(1e-5,value)));
      this.port.postMessage({type:'meters',rms:this.energy.map(e=>db(Math.sqrt(e/this.meterFrames))),peak:this.peaks.map(db),catchingUp:!!this.catchingUp});
      this.energy=[0,0];this.peaks=[0,0];this.meterFrames=0;
    }
    return true;
  }
}
if(globalThis.registerProcessor)registerProcessor('pd-runtime-midi',PdMidiProcessor);
