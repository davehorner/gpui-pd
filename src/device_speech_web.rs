//! Keep utterances and their Rust closures alive for browser callback delivery.
use std::{cell::{Cell, RefCell}, rc::Rc};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{SpeechSynthesis, SpeechSynthesisUtterance, SpeechSynthesisEvent, SpeechSynthesisErrorEvent};
pub(crate) type UtteranceId=u64;
type Callback=Box<dyn FnMut(UtteranceId)>;
#[derive(Default)]
struct Callbacks { end:Option<Callback>, stop:Option<Callback> }
struct Utterance {
    value:SpeechSynthesisUtterance,
    _end:Closure<dyn FnMut(SpeechSynthesisEvent)>,
    _error:Closure<dyn FnMut(SpeechSynthesisErrorEvent)>,
}
impl Drop for Utterance {
    fn drop(&mut self){self.value.set_onend(None);self.value.set_onerror(None);}
}
pub(crate) struct Tts {
    synth:Option<SpeechSynthesis>,
    android:Option<wasm_bindgen::JsValue>,
    completed:Cell<u64>,
    callbacks:Rc<RefCell<Callbacks>>,
    utterance:RefCell<Option<Utterance>>,
    id:Cell<u64>,
    error:Rc<RefCell<Option<String>>>,
}
impl Tts {
    pub fn default()->Result<Self,String>{
        let window=web_sys::window().ok_or("No browser window")?;
        let bridge=js_sys::Reflect::get(&window,&"PdDeviceSpeech".into()).ok().filter(|v|!v.is_null()&&!v.is_undefined());
        let synth=if bridge.is_some(){None}else{
            let value=js_sys::Reflect::get(&window,&"speechSynthesis".into()).map_err(|e|format!("Device speech unavailable: {e:?}"))?;
            if value.is_null()||value.is_undefined(){return Err("Device speech is unavailable. This Android WebView host needs the PdDeviceSpeech bridge.".into());}
            Some(value.unchecked_into())
        };
        let engine=Self{synth,android:bridge,completed:Cell::new(0),callbacks:Default::default(),utterance:Default::default(),id:Cell::new(0),error:Default::default()};
        if engine.android.is_some(){engine.android_call("prepare",&js_sys::Array::new())?;}
        Ok(engine)
    }
    pub fn backend_name(&self)->&'static str{if self.android.is_some(){"Android device voices"}else{"Browser device voices"}}
    fn android_call(&self,name:&str,args:&js_sys::Array)->Result<wasm_bindgen::JsValue,String>{
        let bridge=self.android.as_ref().ok_or("No Android speech bridge")?;
        let method=js_sys::Reflect::get(bridge,&name.into()).map_err(|e|format!("Android speech: {e:?}"))?.dyn_into::<js_sys::Function>().map_err(|_|format!("Android speech bridge lacks {name}"))?;
        method.apply(bridge,args).map_err(|e|format!("Android speech: {e:?}"))
    }
    pub fn error(&self)->Option<String>{
        if self.android.is_some(){
            match self.android_call("state",&js_sys::Array::new()).and_then(|v|serde_json::from_str::<serde_json::Value>(&v.as_string().ok_or("Invalid Android speech state")?).map_err(|e|e.to_string())){
                Ok(state)=>{
                    if let Some(error)=state["error"].as_str(){*self.error.borrow_mut()=Some(error.into());}
                    let id=self.id.get();
                    if id>0&&self.completed.get()!=id&&(state["id"].as_str()==Some(&id.to_string())||state["id"]=="")&&state["speaking"]==false{
                        self.completed.set(id);if let Some(f)=self.callbacks.borrow_mut().end.as_mut(){f(id);}
                    }
                },
                Err(error)=>{*self.error.borrow_mut()=Some(error);if let Some(f)=self.callbacks.borrow_mut().stop.as_mut(){f(self.id.get());}}
            }
        }
        self.error.borrow().clone()
    }
    pub fn on_utterance_end(&self,f:impl FnMut(UtteranceId)+'static)->Result<(),String>{self.callbacks.borrow_mut().end=Some(Box::new(f));Ok(())}
    pub fn on_utterance_stop(&self,f:impl FnMut(UtteranceId)+'static)->Result<(),String>{self.callbacks.borrow_mut().stop=Some(Box::new(f));Ok(())}
    pub fn stop(&self)->Result<(),String>{
        if self.android.is_some(){self.android_call("stop",&js_sys::Array::new())?;}else{self.synth.as_ref().unwrap().cancel();}
        if let Some(f)=self.callbacks.borrow_mut().stop.as_mut(){f(self.id.get());}
        Ok(())
    }
    pub fn speak(&self,text:&str,_interrupt:bool)->Result<Option<UtteranceId>,String>{
        self.stop()?;self.utterance.borrow_mut().take();*self.error.borrow_mut()=None;
        let id=self.id.get()+1;self.id.set(id);
        if self.android.is_some(){let args=js_sys::Array::new();args.push(&text.into());args.push(&id.to_string().into());self.android_call("speak",&args)?;return Ok(Some(id));}
        let synth=self.synth.as_ref().unwrap();
        let value=SpeechSynthesisUtterance::new_with_text(text).map_err(|e|format!("Cannot create speech: {e:?}"))?;
        // Prefer an installed local voice, rather than a browser's remote voice.
        let voices=synth.get_voices();
        for item in voices.iter(){if let Ok(voice)=item.dyn_into::<web_sys::SpeechSynthesisVoice>(){if voice.local_service(){value.set_voice(Some(&voice));break;}}}
        let callbacks=self.callbacks.clone();
        let end=Closure::wrap(Box::new(move|_:SpeechSynthesisEvent|{if let Some(f)=callbacks.borrow_mut().end.as_mut(){f(id);}})as Box<dyn FnMut(_)>);
        let callbacks=self.callbacks.clone();let error_state=self.error.clone();
        let error=Closure::wrap(Box::new(move|event:SpeechSynthesisErrorEvent|{
            let code=format!("{:?}",event.error());
            if code!="Canceled" && code!="Interrupted" {*error_state.borrow_mut()=Some(format!("Device speech: {code}"));}
            if let Some(f)=callbacks.borrow_mut().stop.as_mut(){f(id);}
        })as Box<dyn FnMut(_)>);
        value.set_onend(Some(end.as_ref().unchecked_ref()));value.set_onerror(Some(error.as_ref().unchecked_ref()));
        synth.resume();synth.speak(&value);
        *self.utterance.borrow_mut()=Some(Utterance{value,_end:end,_error:error});
        Ok(Some(id))
    }
}
impl Drop for Tts {fn drop(&mut self){let _=self.stop();}}
