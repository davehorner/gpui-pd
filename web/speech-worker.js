import createFlite from './flite-speech.js';
let engine;
self.onmessage=async ({data})=>{
 const {id,text,profile}=data;
 try {
  engine??=await createFlite();
  const count=engine.ccall('pd_tts_synthesize','number',['string','number'],[text,profile]);
  if(count<=0)throw Error('Speech synthesis produced no audio');
  const pointer=engine._pd_tts_samples();
  const pcm=Float32Array.from(engine.HEAP16.subarray(pointer>>1,(pointer>>1)+count),v=>v/32768);
  const rate=engine._pd_tts_rate();engine._pd_tts_free();
  self.postMessage({id,pcm,rate},[pcm.buffer]);
 }catch(error){self.postMessage({id,error:String(error)});}
};
