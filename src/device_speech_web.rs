//! Browser speech-to-PCM worker with independent audio playback per document.
use std::{cell::{Cell,RefCell},rc::Rc};
use wasm_bindgen::prelude::*;
pub(crate) type UtteranceId=u64;
type Callback=Box<dyn FnMut(UtteranceId)>;
#[derive(Default)]struct Callbacks{end:Option<Callback>,stop:Option<Callback>}
#[wasm_bindgen(inline_js="
const speechChannels=new Map();let nextSpeechChannel=0;
export function createDocumentSpeech(profile){const key=String(++nextSpeechChannel);speechChannels.set(key,{profile,channel:null,queued:null,id:0,speaking:false,error:null,disposed:false,voice:`Flite ${profile%2?'kal16':'kal'} / pitch ${90+(profile%8)*17}`});if(globalThis.PdDeviceSpeech?.prepareChannel){speechChannels.get(key).android=true;globalThis.PdDeviceSpeech.prepareChannel(key,profile);}return key;}
export function speakDocumentSpeech(key,text,id){const state=speechChannels.get(key);if(!state)return;state.id=id;state.speaking=true;state.error=null;
 if(globalThis.PdDeviceSpeech?.speakChannel){state.android=true;globalThis.PdDeviceSpeech.speakChannel(key,text,String(id),state.profile);return;}
 if(state.channel){state.channel.speak(text,id);return;}
 state.queued={text,id};
 state.loading??=import(new URL('./web/document-speech.js',document.baseURI)).then(module=>{if(state.disposed)return;state.channel=module.createChannel(key,state.profile);const queued=state.queued;state.queued=null;if(queued)state.channel.speak(queued.text,queued.id);}).catch(error=>{state.error=String(error);state.speaking=false;});}
export function documentSpeechVoices(key){if(globalThis.PdDeviceSpeech?.voicesChannel)return globalThis.PdDeviceSpeech.voicesChannel(key);return JSON.stringify(Array.from({length:8},(_,i)=>({id:String(i),name:`Flite ${i%2?'kal16':'kal'} / pitch ${90+i*17}`,language:'en-US'})));}
export function stopDocumentSpeech(key){const state=speechChannels.get(key);if(!state)return;state.queued=null;state.speaking=false;state.id++;if(state.android)globalThis.PdDeviceSpeech.stopChannel(key);state.channel?.stop();}
export function documentSpeechState(key){const state=speechChannels.get(key);if(!state)return JSON.stringify({speaking:false,error:'Speech channel closed'});if(state.android)return globalThis.PdDeviceSpeech.stateChannel(key);return JSON.stringify(state.channel?state.channel.state:{id:state.id,speaking:state.speaking,error:state.error,voice:state.voice,phase:state.speaking?'synthesizing':'idle'});}
export function disposeDocumentSpeech(key){const state=speechChannels.get(key);if(!state)return;stopDocumentSpeech(key);state.disposed=true;if(state.android)globalThis.PdDeviceSpeech.closeChannel(key);state.channel?.dispose();speechChannels.delete(key);}
")]
extern "C"{
 fn createDocumentSpeech(profile:u32)->String;
 #[wasm_bindgen(catch)]fn speakDocumentSpeech(key:&str,text:&str,id:u32)->Result<(),JsValue>;
 #[wasm_bindgen(catch)]fn stopDocumentSpeech(key:&str)->Result<(),JsValue>;
 #[wasm_bindgen(catch)]fn documentSpeechState(key:&str)->Result<String,JsValue>;
 #[wasm_bindgen(catch)]fn documentSpeechVoices(key:&str)->Result<String,JsValue>;
 fn disposeDocumentSpeech(key:&str);
}
pub(crate) struct Tts{key:String,id:Cell<u64>,completed:Cell<u64>,callbacks:Rc<RefCell<Callbacks>>,error:RefCell<Option<String>>}
impl Tts{
 pub fn new(profile:usize)->Result<Self,String>{Ok(Self{key:createDocumentSpeech((profile%8)as u32),id:Cell::new(0),completed:Cell::new(0),callbacks:Default::default(),error:Default::default()})}
 pub fn backend_name(&self)->&'static str{"Independent document PCM speech"}
 pub fn on_utterance_end(&self,f:impl FnMut(UtteranceId)+'static)->Result<(),String>{self.callbacks.borrow_mut().end=Some(Box::new(f));Ok(())}
 pub fn on_utterance_stop(&self,f:impl FnMut(UtteranceId)+'static)->Result<(),String>{self.callbacks.borrow_mut().stop=Some(Box::new(f));Ok(())}
 pub fn stop(&self)->Result<(),String>{stopDocumentSpeech(&self.key).map_err(|e|format!("Speech stop: {e:?}"))?;if let Some(f)=self.callbacks.borrow_mut().stop.as_mut(){f(self.id.get());}Ok(())}
 pub fn speak(&self,text:&str,_interrupt:bool)->Result<Option<UtteranceId>,String>{let id=self.id.get()+1;self.id.set(id);*self.error.borrow_mut()=None;speakDocumentSpeech(&self.key,text,id as u32).map_err(|e|format!("Speech: {e:?}"))?;Ok(Some(id))}
 pub fn voices(&self)->Result<serde_json::Value,String>{documentSpeechVoices(&self.key).map_err(|e|format!("Speech voices: {e:?}")).and_then(|s|serde_json::from_str(&s).map_err(|e|e.to_string()))}
 pub fn voice(&self)->Option<String>{documentSpeechState(&self.key).ok().and_then(|s|serde_json::from_str::<serde_json::Value>(&s).ok()).and_then(|v|v["voice"].as_str().map(str::to_owned))}
 pub fn phase(&self)->String{documentSpeechState(&self.key).ok().and_then(|s|serde_json::from_str::<serde_json::Value>(&s).ok()).and_then(|v|v["phase"].as_str().map(str::to_owned)).unwrap_or_else(||"idle".into())}
 pub fn error(&self)->Option<String>{
  let state=documentSpeechState(&self.key).map_err(|e|format!("Speech state: {e:?}")).and_then(|s|serde_json::from_str::<serde_json::Value>(&s).map_err(|e|e.to_string()));
  match state{Ok(s)=>{if let Some(error)=s["error"].as_str(){*self.error.borrow_mut()=Some(error.into());}if s["speaking"]==false&&self.id.get()>0&&self.completed.get()!=self.id.get(){self.completed.set(self.id.get());if let Some(f)=self.callbacks.borrow_mut().end.as_mut(){f(self.id.get());}}},Err(e)=>{*self.error.borrow_mut()=Some(e);if let Some(f)=self.callbacks.borrow_mut().stop.as_mut(){f(self.id.get());}}}self.error.borrow().clone()
 }
}
impl Drop for Tts{fn drop(&mut self){disposeDocumentSpeech(&self.key);}}
