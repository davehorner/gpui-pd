// Audio evidence is captured before the editor's master gain, never from a microphone.
export class AuditionAudio {
  constructor(rate,seconds=15){this.rate=rate;this.limit=rate*300;this.pcm=new Int16Array(rate*Math.min(300,Math.max(1,seconds))*2);this.reset();}
  reset(){this.frames=0;this.stored=0;this.sum=[0,0];this.peak=[0,0];this.nonfinite=0;this.first=null;}
  push(left,right){
    if(!Number.isFinite(left)){this.nonfinite++;left=0;}if(!Number.isFinite(right)){this.nonfinite++;right=0;}
    this.sum[0]+=left*left;this.sum[1]+=right*right;this.peak[0]=Math.max(this.peak[0],Math.abs(left));this.peak[1]=Math.max(this.peak[1],Math.abs(right));
    if(this.first===null&&Math.max(Math.abs(left),Math.abs(right))>0.0001)this.first=Date.now();
    this.frames++;if(this.stored<this.limit){if(this.stored*2>=this.pcm.length){const bigger=new Int16Array(Math.min(this.limit*2,this.pcm.length*2));bigger.set(this.pcm);this.pcm=bigger;}this.pcm[this.stored*2]=Math.round(Math.max(-1,Math.min(1,left))*32767);this.pcm[this.stored*2+1]=Math.round(Math.max(-1,Math.min(1,right))*32767);this.stored++;}

  }
  finish(){
    const wav=new ArrayBuffer(44+this.stored*4),view=new DataView(wav);
    const text=(at,value)=>{for(let i=0;i<value.length;i++)view.setUint8(at+i,value.charCodeAt(i));};
    text(0,'RIFF');view.setUint32(4,36+this.stored*4,true);text(8,'WAVEfmt ');view.setUint32(16,16,true);view.setUint16(20,1,true);view.setUint16(22,2,true);view.setUint32(24,this.rate,true);view.setUint32(28,this.rate*4,true);view.setUint16(32,4,true);view.setUint16(34,16,true);text(36,'data');view.setUint32(40,this.stored*4,true);
    for(let i=0;i<this.stored*2;i++)view.setInt16(44+i*2,this.pcm[i],true);
    return {wav,audio:{sample_rate:this.rate,channels:2,frames:this.frames,recorded_frames:this.stored,truncated:this.frames>this.stored,peak:this.peak,rms:this.sum.map(v=>this.frames?Math.sqrt(v/this.frames):0),nonfinite_samples:this.nonfinite,first_signal_ms:this.first,scope:'Pd stereo signal before master volume/mute; not acoustic/device output. PCM16 WAV, capped at 300 seconds.'}};
  }
}
export function classifyAudition(report){
  const first=report.audio?.first_signal_ms;
  const action=Math.min(...(report.interactions??[]).map(e=>e.at_unix_ms).filter(Number.isFinite));
  report.sound_behavior=Number.isFinite(first)?(first>=action?'after_interaction':'on_load'):(report.audio?.frames>0&&report.completed?'no_sound_observed':'unknown');
  report.status=report.console_error_count>0||report.audio?.nonfinite_samples>0||report.load_error?'fail':report.completed&&report.audio?.frames>0&&!report.console_dropped&&!report.modified?'pass':'incomplete';
  return report;
}
function compact(report){const {console,interactions,...summary}=report;return summary;}
const STORAGE='gpui-pd.help-auditions.v1';const shared=globalThis.__gpuiPdHelpResults??={restored:false,pending:[]};
export function takeHelpResults(){
  if(!shared.restored){shared.restored=true;try{shared.pending.push(...Object.values(JSON.parse(globalThis.localStorage?.getItem(STORAGE)??'{}')));}catch{}}
  return JSON.stringify(shared.pending.splice(0));
}
function storeArtifact(report,wav){return new Promise((resolve,reject)=>{
  const request=indexedDB.open('gpui-pd-help-auditions',1);
  request.onupgradeneeded=()=>request.result.createObjectStore('results');
  request.onerror=()=>reject(request.error);
  request.onsuccess=()=>{const db=request.result,tx=db.transaction('results','readwrite');tx.objectStore('results').put({report,wav:new Blob([wav],{type:'audio/wav'})},`${report.id}.${report.platform}${report.completed||report.status==='fail'?'':'.incomplete'}`);tx.oncomplete=()=>{db.close();resolve();};tx.onerror=()=>{db.close();reject(tx.error);};};
});}
export async function saveBrowserAudition(report,capture){
  if(report.loaded&&capture){report.audio=capture.audio;report.audio.path=`IndexedDB: gpui-pd-help-auditions/${report.id}.${report.platform}`;}
  classifyAudition(report);
  try{
    report.saved=true;
    await storeArtifact(report,capture?.wav??new ArrayBuffer(0));
    const values=JSON.parse(localStorage.getItem(STORAGE)??'{}');const key=`${report.id}.${report.platform}`;if(!values[key]?.completed||report.completed||report.status==='fail')values[key]=compact(report);localStorage.setItem(STORAGE,JSON.stringify(values));
  }catch(error){report.saved=false;report.save_error=String(error.message??error);}
  shared.pending.push(report);
}
