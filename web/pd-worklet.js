import {AuditionAudio} from './help-audition.js';
import createEngine from './engine/pd-engine.js';
import {LiveEngine} from './live-engine.js';

// All Pd state belongs to this worklet. UI messages are handled between audio callbacks.
class PureDataProcessor extends AudioWorkletProcessor {
  constructor(options) {
    super(); this.engine = null; this.loaded = false; this.frame = 64;
    this.bindings = []; this.queue = []; this.arrays=[];
    this.meterKeys=new Set();this.meterFeedback=new Map();this.meterFrames=0;
    this.outputSum=[0,0];this.outputPeak=[0,0];
    this.port.onmessage = ({data}) => {
      if (!this.engine) this.queue.push(data); else this.handle(data);
    };
    globalThis.performance??={now:()=>currentTime*1000};
    createEngine({instantiateWasm:(imports,ready)=>{
      const module=options.processorOptions.wasmModule;
      const instance=new WebAssembly.Instance(module,imports);ready(instance,module);return instance.exports;
    },
      print:text=>this.port.postMessage({type:'print',text}),
      printErr:text=>this.port.postMessage({type:'print',text}),
      onPdPrint:text=>{this.printBuffer=(this.printBuffer??'')+text;let end;while((end=this.printBuffer.indexOf('\n'))>=0){const line=this.printBuffer.slice(0,end);this.printBuffer=this.printBuffer.slice(end+1);this.port.postMessage(line.startsWith('__GPUI_JS__:')?{type:'run-patch-script',name:line.slice(12)}:{type:'print',text:line});}},
      onPdFloat:(receiver,value)=>{
        if(this.meterKeys.has(receiver))this.meterFeedback.set(receiver.slice('__gpui_out_'.length),value);
        else this.port.postMessage({type:'feedback',receiver,value});
      },
    }).then(engine=>{
      this.engine=engine;
      this.api={
        init:engine.cwrap('gpui_pd_init','number',['number']),open:engine.cwrap('gpui_pd_open','number',[]),
        bang:engine.cwrap('libpd_bang','number',['string']),float:engine.cwrap('libpd_float','number',['string','number']),
        symbol:engine.cwrap('libpd_symbol','number',['string','string']),
        start:engine.cwrap('libpd_start_message','number',['number']),addFloat:engine.cwrap('libpd_add_float',null,['number']),addSymbol:engine.cwrap('libpd_add_symbol',null,['string']),
        message:engine.cwrap('libpd_finish_message','number',['string','string']),list:engine.cwrap('libpd_finish_list','number',['string']),
        bind:engine.cwrap('libpd_bind','number',['string']),
        arraySize:engine.cwrap('libpd_arraysize','number',['string']),
        readArray:engine.cwrap('libpd_read_array','number',['number','string','number','number']),
      };
      if(this.api.init(sampleRate)!==0)throw new Error('Pd audio initialization failed');
      engine.FS.mkdir('/patches');
      this.live=new LiveEngine(engine);
      this.port.postMessage({type:'ready'});
      for(const message of this.queue)this.handle(message);this.queue=[];
    }).catch(error=>this.port.postMessage({type:'error',text:String(error.stack??error)}));
  }
  handle(data) {
    try {
      const e=this.engine,a=this.api;
      if(data.type==='folder-snapshot'){
        try{const root=data.directory;if(!/^\/(pd|patches)(\/|$)/.test(root)||root.split('/').includes('..'))throw Error('Invalid export directory');
          const files=[];const walk=dir=>{for(const name of e.FS.readdir(dir)){if(name==='.'||name==='..')continue;const path=dir+'/'+name;const stat=e.FS.lstat(path);if(e.FS.isLink(stat.mode))throw Error('Cannot export symbolic links');if(e.FS.isDir(stat.mode))walk(path);else if(e.FS.isFile(stat.mode))files.push({path,bytes:new Uint8Array(e.FS.readFile(path))});}};
          walk(root.replace(/\/$/,''));this.port.postMessage({type:'folder-snapshot',id:data.id,files},files.map(f=>f.bytes.buffer));
        }catch(error){this.port.postMessage({type:'folder-snapshot',id:data.id,error:String(error.message??error)});}
      }
      else if(data.type==='help-capture-begin'){this.helpCapture=new AuditionAudio(sampleRate,data.seconds);}
      else if(data.type==='help-capture-finish'){const capture=this.helpCapture?.finish();this.helpCapture=null;this.port.postMessage({type:'help-capture',report:data.report,capture},capture?[capture.wav]:[]);}
      else if(data.type==='assets') {this.live.mount(data.files);this.port.postMessage({type:'assets-ready'});}
      else if(data.type==='music-level') {e._gpui_pd_music_level(data.value);this.live.api.gopValues();}
      else if(data.type==='load'||data.type==='session-load') {
        this.loaded=false;this.helpCapture?.reset();
        this.setMeters(data.document);this.meterFeedback.clear();
        const stats=this.live.load(data.document);
        this.port.postMessage({type:'gop',views:this.live.gops});this.frame=64;this.loaded=true;
        if(data.type==='session-load'){
          this.port.postMessage({type:'session-loaded',request:data.request,layout:data.layout,
            nodes:this.live.document.nodes.length,wires:this.live.document.wires.length});
        }else this.port.postMessage({type:'loaded',stats});
        this.sessionFrames=0;this.follow=null;
      } else if(data.type==='session-detach') {
        this.follow=null;
      } else if(data.type==='session-playback'&&this.loaded) {
        if(this.follow?.generation!==data.generation){
          this.sessionFrames=0;
          this.frame=64;
          this.follow={generation:data.generation,seen:0,pending:[]};
        }
        const s=this.follow;
        if((data.events.at(-1)?.seq??0)<s.seen)return;
        s.running=data.running;s.anchor=currentTime;s.ms=data.ms;
        for(const event of data.events)if(event.seq>s.seen){
          s.seen=event.seq;
          // Replace queued drag positions without crossing a bang or toggle.
          if(this.sliders?.has(event.receiver)&&event.value!=null){
            for(let i=s.pending.length-1;i>=0;i--){
              const old=s.pending[i];
              if(old.value==null||!this.sliders.has(old.receiver))break;
              if(old.receiver===event.receiver){
                s.pending.splice(i,1);
                event.ms=Math.max(old.ms,s.pending.at(-1)?.ms??0);
                break;
              }
            }
          }
          if(s.pending.length>=128)s.pending.shift();
          s.pending.push(event);
        }
      } else if(data.type==='sync') {
        this.setMeters(data.document);
        const stats=data.document.scope?this.live.syncView(data.document):this.live.sync(data.document);
        this.port.postMessage({type:'gop',views:this.live.gops});this.port.postMessage({type:'synced',revision:data.revision,stats});
      } else if(data.type==='view-adopt'){this.live.adoptView(data.document);
      } else if(data.type==='view') {this.port.postMessage({type:'view',view:this.live.openView(data.id),refresh:data.refresh});
      } else if(data.type==='arrays'&&this.loaded) {
        this.live.readArrays((message,transfer)=>this.port.postMessage(message,transfer));
      } else if(data.type==='message') {
        if(!this.loaded)throw new Error('Load a patch before sending messages');
        const {receiver,selector,values=[]}=data;
        if(selector==='bang'){a.bang(receiver);this.live.changedCompanions(message=>this.port.postMessage(message));}
        else if(selector==='float')a.float(receiver,values[0]);
        else if(selector==='symbol')a.symbol(receiver,values[0]);
        else {a.start(values.length);for(const value of values){if(typeof value==='number')a.addFloat(value);else a.addSymbol(String(value));}
          if(selector==='list')a.list(receiver);else a.message(receiver,selector);}
        this.live.api.gopValues();
      }
    } catch(error){this.port.postMessage({type:'error',operation:data.type,revision:data.revision,text:String(error.stack??error)});}
  }
  setMeters(document){
    if(!document.scope)this.sliders=new Set(document.nodes
      .filter(n=>n.kind==='floatatom'||(n.kind==='obj'&&/^(?:else\/)?(hsl|vsl|nbx|knob)(?:\s|$)/.test(n.text)))
      .map(n=>'__gpui_in_'+n.id));
    this.meterKeys=new Set(document.nodes.filter(n=>n.flags&4).flatMap(n=>[`__gpui_out_${n.id}`,`__gpui_out_${n.id}_peak`]));
    for(const key of this.meterFeedback.keys())if(!this.meterKeys.has(`__gpui_out_${key}`))this.meterFeedback.delete(key);
  }
  process(_inputs,outputs) {
    const output=outputs[0];if(!output?.length||!this.loaded)return true;
    const frames=output[0].length,e=this.engine;
    for(let f=0;f<frames;f++) {
      if(this.frame>=64){
        const s=this.follow;
        if(s){
          const target=s.ms+(currentTime-s.anchor+f/sampleRate)*1000;
          if(!s.running||this.sessionFrames*1000/sampleRate>target+25)return true;
          for(let i=0;i<9;i++){
            const pos=this.sessionFrames*1000/sampleRate;
            while(s.pending.length&&s.pending[0].ms<=pos){
              const event=s.pending.shift();
              if(event.value==null)this.api.bang(event.receiver);
              else this.api.float(event.receiver,event.value);
            }
            if(pos+25>=target)break;
            e._gpui_pd_render();this.sessionFrames+=64;
            if(i===8)return true;
          }
        }
        this.pointer=e._gpui_pd_render()>>2;this.frame=0;this.sessionFrames+=64;
      }
      const base=this.pointer+this.frame*2;
      for(let channel=0;channel<output.length;channel++)output[channel][f]=e.HEAPF32[base+Math.min(channel,1)];
      for(let channel=0;channel<2;channel++){const value=output[Math.min(channel,output.length-1)][f];this.outputSum[channel]+=value*value;this.outputPeak[channel]=Math.max(this.outputPeak[channel],Math.abs(value));}
      this.helpCapture?.push(output[0][f],output[Math.min(1,output.length-1)][f]);
      this.frame++;
    }
    this.meterFrames+=frames;
    if(this.meterFrames>=sampleRate/30){
      const db=value=>value>0.00001?20*Math.log10(value):-100;
      this.port.postMessage({type:'output-levels',rms:this.outputSum.map(value=>db(Math.sqrt(value/this.meterFrames))),peak:this.outputPeak.map(db)});
      this.outputSum=[0,0];this.outputPeak=[0,0];this.meterFrames=0;
      if(this.meterFeedback.size){this.port.postMessage({type:'meters',values:[...this.meterFeedback]});this.meterFeedback.clear();}
    }
    return true;
  }
}
registerProcessor('upstream-pure-data',PureDataProcessor);
