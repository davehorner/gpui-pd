//! Device voices only. UI-thread ownership also works with browser speech engines.
use std::{cell::RefCell, sync::{Arc, Mutex}};
#[cfg(not(target_family="wasm"))]
use device_tts::{Tts, UtteranceId};
#[cfg(target_family="wasm")]
use crate::device_speech_web::{Tts, UtteranceId};
use serde_json::{json, Value};

#[derive(Default)]
struct Playback { active: bool, id: Option<UtteranceId>, completed: std::collections::HashSet<UtteranceId> }
impl Playback {
    fn finish(&mut self, id: UtteranceId) {
        self.completed.insert(id);
        if self.id == Some(id) { self.active = false; }
    }
    fn started(&mut self, id: Option<UtteranceId>) {
        self.id=id;self.active=id.is_some_and(|id|!self.completed.contains(&id));
    }
}
struct Speech {
    enabled: bool,
    engine: Option<Tts>,
    playback: Arc<Mutex<Playback>>,
    text: String,
    error: Option<String>,
    generation: u64,
}
impl Default for Speech {
    fn default()->Self{Self{enabled:true,engine:None,playback:Default::default(),text:String::new(),error:None,generation:0}}
}
thread_local! { static SPEECH: RefCell<Speech> = RefCell::new(Speech::default()); }
impl Speech {
    fn initialize(&mut self) -> Result<(), String> {
        if self.engine.is_some() { return Ok(()); }
        let engine = Tts::default().map_err(|e| e.to_string())?;
        for stopped in [false, true] {
            let state = self.playback.clone();
            let callback = move |id| state.lock().unwrap().finish(id);
            if stopped { engine.on_utterance_stop(callback) } else { engine.on_utterance_end(callback) }
                .map_err(|e| e.to_string())?;
        }
        #[cfg(windows)]
        { let state=self.playback.clone();engine.on_utterance_failure(move|id|state.lock().unwrap().finish(id)).map_err(|e|e.to_string())?; }
        self.engine = Some(engine);
        Ok(())
    }
    fn stop(&mut self) {
        self.generation += 1;
        *self.playback.lock().unwrap() = Playback::default();
        if let Some(engine) = &self.engine { if let Err(error)=engine.stop(){ self.error=Some(error.to_string()); } }
    }
    fn state(&self) -> Value {
        #[cfg(target_family="wasm")]
        let error=self.engine.as_ref().and_then(Tts::error).or_else(||self.error.clone());
        #[cfg(not(target_family="wasm"))]
        let error=self.error.clone();
        json!({"enabled":self.enabled,"speaking":self.playback.lock().unwrap().active,
            "generation":self.generation,"text":self.text,"error":error,"backend":self.engine.as_ref().map(Tts::backend_name)})
    }
}
pub(crate) fn state() -> Value { SPEECH.with(|s| s.borrow().state()) }
pub(crate) fn stop() { SPEECH.with(|s| s.borrow_mut().stop()); }
pub(crate) fn command(argument: &str) -> Result<String,String> {
    let options:Value=if argument.is_empty(){json!({})}else{serde_json::from_str(argument).map_err(|e|e.to_string())?};
    SPEECH.with(|cell| {
        let mut s=cell.borrow_mut();
        if let Some(enabled)=options["enabled"].as_bool() {
            if enabled { if let Err(error)=s.initialize(){s.error=Some(error.clone());return Err(error);} }
            else { s.stop(); }
            s.enabled=enabled;s.error=None;
        }
        match options["action"].as_str().unwrap_or("state") {
            "state"=>{},
            "stop"=>s.stop(),
            "speak"=>{
                let text=options["text"].as_str().ok_or("Missing speech text")?;
                if text.len()>16384 { return Err("Speech text exceeds 16384 bytes".into()); }
                if s.enabled && !text.trim().is_empty() {
                    s.initialize()?;s.stop();s.error=None;s.text=text.into();
                    *s.playback.lock().unwrap()=Playback{active:true,..Default::default()};
                    match s.engine.as_ref().unwrap().speak(text,true) {
                        Ok(id)=>s.playback.lock().unwrap().started(id),
                        Err(error)=>{s.playback.lock().unwrap().active=false;s.error=Some(error.to_string());return Err(error.to_string());}
                    }
                }
            },
            _=>return Err("Speech action must be state, speak or stop".into()),
        }
        Ok(s.state().to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn voice_defaults_on_without_initializing_a_device(){let s=Speech::default();assert!(s.enabled);assert!(s.engine.is_none());}
    #[test]
    fn disabled_speech_does_not_start_an_engine_and_stop_invalidates_waiters() {
        let mut s=Speech{enabled:false,..Default::default()};let before=s.generation;s.stop();
        assert!(!s.enabled && s.engine.is_none());assert!(s.generation>before);
        assert_eq!(s.state()["speaking"],false);
    }
    #[cfg(windows)]
    #[test]
    fn old_completion_cannot_end_a_new_utterance() {
        let mut s=Playback{active:true,id:Some(UtteranceId::WinRt(2)),..Default::default()};
        s.finish(UtteranceId::WinRt(1));assert!(s.active);
        s.finish(UtteranceId::WinRt(2));assert!(!s.active);
        let mut early=Playback{active:true,..Default::default()};early.finish(UtteranceId::WinRt(3));early.started(Some(UtteranceId::WinRt(4)));assert!(early.active);early.finish(UtteranceId::WinRt(4));assert!(!early.active);
    }
}
