//! Native device synthesis runs off the UI thread; each document plays its own PCM stream.
use std::{cell::{Cell,RefCell},io::Cursor,sync::{Arc,atomic::{AtomicBool,Ordering},mpsc}};
use cpal::traits::{DeviceTrait,HostTrait,StreamTrait};
pub(crate) type UtteranceId=u64;
type Callback=Box<dyn FnMut(UtteranceId)>;
pub(crate) struct Tts{engine:device_tts::Tts,id:Cell<u64>,finished:Cell<u64>,pending:RefCell<Option<mpsc::Receiver<Result<Vec<u8>,String>>>>,stream:RefCell<Option<cpal::Stream>>,done:Arc<AtomicBool>,failure:Arc<std::sync::Mutex<Option<String>>>,end:RefCell<Option<Callback>>,stopped:RefCell<Option<Callback>>}
impl Tts{
 pub fn default()->Result<Self,String>{Ok(Self{engine:device_tts::Tts::default().map_err(|e|e.to_string())?,id:Cell::new(0),finished:Cell::new(0),pending:Default::default(),stream:Default::default(),done:Default::default(),failure:Default::default(),end:Default::default(),stopped:Default::default()})}
 pub fn backend_name(&self)->&'static str{"Device synthesis / independent PCM"}
 pub fn voices(&self)->Result<Vec<device_tts::Voice>,device_tts::Error>{self.engine.voices()}
 pub fn set_voice(&self,v:&device_tts::Voice)->Result<(),device_tts::Error>{self.engine.set_voice(v)}
 pub fn normal_pitch(&self)->Result<f32,device_tts::Error>{self.engine.normal_pitch()}
 pub fn min_pitch(&self)->Result<f32,device_tts::Error>{self.engine.min_pitch()}
 pub fn max_pitch(&self)->Result<f32,device_tts::Error>{self.engine.max_pitch()}
 pub fn set_pitch(&self,v:f32)->Result<(),device_tts::Error>{self.engine.set_pitch(v)}
 pub fn on_utterance_end(&self,f:impl FnMut(UtteranceId)+'static)->Result<(),String>{*self.end.borrow_mut()=Some(Box::new(f));Ok(())}
 pub fn on_utterance_stop(&self,f:impl FnMut(UtteranceId)+'static)->Result<(),String>{*self.stopped.borrow_mut()=Some(Box::new(f));Ok(())}
 pub fn stop(&self)->Result<(),String>{self.pending.borrow_mut().take();self.stream.borrow_mut().take();self.done.store(false,Ordering::SeqCst);if let Some(f)=self.stopped.borrow_mut().as_mut(){f(self.id.get());}Ok(())}
 pub fn speak(&self,text:&str,_interrupt:bool)->Result<Option<UtteranceId>,String>{self.stop()?;let id=self.id.get()+1;self.id.set(id);*self.failure.lock().unwrap()=None;let engine=self.engine.clone();let text=text.to_owned();let(tx,rx)=mpsc::channel();*self.pending.borrow_mut()=Some(rx);std::thread::spawn(move||{let _=tx.send(engine.synthesize(&text).map(|a|a.into_bytes()).map_err(|e|e.to_string()));});Ok(Some(id))}
 pub fn phase(&self)->String{if self.pending.borrow().is_some(){"synthesizing"}else if self.stream.borrow().is_some()&&!self.done.load(Ordering::SeqCst){"playing"}else{"idle"}.into()}
 pub fn error(&self)->Option<String>{
  let result=self.pending.borrow().as_ref().and_then(|rx|match rx.try_recv(){Ok(v)=>Some(v),Err(mpsc::TryRecvError::Disconnected)=>Some(Err("Device speech synthesis disconnected".into())),Err(_)=>None});
  if let Some(result)=result{self.pending.borrow_mut().take();let result=result.and_then(|bytes|self.play(bytes));if let Err(e)=result{*self.failure.lock().unwrap()=Some(e);self.done.store(true,Ordering::SeqCst);}}
  if self.done.load(Ordering::SeqCst)&&self.finished.get()!=self.id.get(){self.stream.borrow_mut().take();self.finished.set(self.id.get());if let Some(f)=self.end.borrow_mut().as_mut(){f(self.id.get());}}
  self.failure.lock().unwrap().clone()
 }
 fn play(&self,bytes:Vec<u8>)->Result<(),String>{
  let mut wav=hound::WavReader::new(Cursor::new(bytes)).map_err(|e|e.to_string())?;let spec=wav.spec();
  let data=match spec.sample_format{hound::SampleFormat::Float=>wav.samples::<f32>().collect::<Result<Vec<_>,_>>(),hound::SampleFormat::Int=>wav.samples::<i32>().map(|v|v.map(|n|n as f32/(2f32.powi(spec.bits_per_sample as i32-1)))).collect::<Result<Vec<_>,_>>()}.map_err(|e|e.to_string())?;
  let device=cpal::default_host().default_output_device().ok_or("No speech audio device")?;let config=device.default_output_config().map_err(|e|e.to_string())?;let stream=match config.sample_format(){cpal::SampleFormat::F32=>pcm_stream::<f32>(&device,config.clone().into(),data,spec.channels,spec.sample_rate,self.done.clone(),self.failure.clone()),cpal::SampleFormat::I16=>pcm_stream::<i16>(&device,config.clone().into(),data,spec.channels,spec.sample_rate,self.done.clone(),self.failure.clone()),cpal::SampleFormat::U16=>pcm_stream::<u16>(&device,config.clone().into(),data,spec.channels,spec.sample_rate,self.done.clone(),self.failure.clone()),_=>Err("Unsupported Device speech output sample format".into())}?;stream.play().map_err(|e|e.to_string())?;*self.stream.borrow_mut()=Some(stream);Ok(())
 }
}
fn pcm_stream<T:cpal::SizedSample+cpal::FromSample<f32>>(device:&cpal::Device,config:cpal::StreamConfig,data:Vec<f32>,channels:u16,rate:u32,done:Arc<AtomicBool>,failure:Arc<std::sync::Mutex<Option<String>>>)->Result<cpal::Stream,String>{
 let mut cursor=0f64;let ratio=rate as f64/config.sample_rate as f64;let output_channels=config.channels as usize;let source_channels=channels as usize;let frames=data.len()/source_channels.max(1);let failed=done.clone();
 device.build_output_stream(config,move|out:&mut[T],_|{for frame in out.chunks_mut(output_channels){let index=cursor as usize;for(i,v)in frame.iter_mut().enumerate(){let sample=if index<frames{data[index*source_channels+i.min(source_channels-1)]}else{0.};*v=T::from_sample(sample.clamp(-1.,1.));}cursor+=ratio;}if cursor>=frames as f64{done.store(true,Ordering::SeqCst);}},move|e|{if e.kind()!=cpal::ErrorKind::Xrun{*failure.lock().unwrap()=Some(e.to_string());failed.store(true,Ordering::SeqCst);}},None).map_err(|e|e.to_string())
}
