//! Isolated document voices: native PCM playback and local browser speech workers.
use std::{cell::RefCell,collections::BTreeMap, sync::{Arc, Mutex}};
#[cfg(all(not(target_family="wasm"),not(any(windows,target_os="android",target_os="macos"))))]
use device_tts::{Tts, UtteranceId};
#[cfg(target_family="wasm")]
use crate::device_speech_web::{Tts, UtteranceId};
#[cfg(all(not(target_family="wasm"),any(windows,target_os="android",target_os="macos")))]
use crate::device_speech_pcm::{Tts,UtteranceId};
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
    profile:usize,
    voice:Option<String>,
}
impl Default for Speech {
    fn default()->Self{Self{enabled:true,engine:None,playback:Default::default(),text:String::new(),error:None,generation:0,profile:0,voice:None}}
}
#[derive(Default)]struct Channels{channels:BTreeMap<String,Speech>,disabled:bool,next_profile:usize}
thread_local! { static SPEECH: RefCell<Channels> = RefCell::new(Channels::default()); }
impl Speech {
    fn initialize(&mut self) -> Result<(), String> {
        if self.engine.is_some() { return Ok(()); }
        #[cfg(not(target_family="wasm"))]
        let engine = Tts::default().map_err(|e| e.to_string())?;
        #[cfg(target_family="wasm")]
        let engine = Tts::new(self.profile).map_err(|e| e.to_string())?;
        #[cfg(not(target_family="wasm"))]
        if let Ok(mut voices)=engine.voices(){
            voices.sort_by(|a,b|a.id().cmp(b.id()));
            let local=voices.iter().filter(|v|v.language().to_string().starts_with("en")).collect::<Vec<_>>();
            let voice=if let Some(id)=self.voice.as_deref(){voices.iter().find(|v|v.id()==id||v.name()==id).or_else(||if !local.is_empty(){Some(local[self.profile%local.len()])}else{voices.first()})}else if !local.is_empty(){Some(local[self.profile%local.len()])}else{voices.get(self.profile%voices.len().max(1))};
            if let Some(voice)=voice{engine.set_voice(voice).map_err(|e|e.to_string())?;self.voice=Some(voice.id().into());}
            // Distinguish documents even when the OS only has one installed voice.
            if let(Ok(normal),Ok(min),Ok(max))=(engine.normal_pitch(),engine.min_pitch(),engine.max_pitch()){let factor=[1.,0.85,1.15,0.95,1.08,0.8,1.2,1.03][self.profile%8];let _=engine.set_pitch((normal*factor).clamp(min,max));}
        }
        #[cfg(target_family="wasm")]{self.voice=Some(format!("Flite {} / pitch {}",if self.profile%2==0{"kal"}else{"kal16"},90+self.profile%8*17));}
        for stopped in [false, true] {
            let state = self.playback.clone();
            let callback = move |id| state.lock().unwrap().finish(id);
            if stopped { engine.on_utterance_stop(callback) } else { engine.on_utterance_end(callback) }
                .map_err(|e| e.to_string())?;
        }
        self.engine = Some(engine);
        Ok(())
    }
    fn stop(&mut self) {
        self.generation += 1;
        *self.playback.lock().unwrap() = Playback::default();
        if let Some(engine) = &self.engine { if let Err(error)=engine.stop(){ self.error=Some(error.to_string()); } }
    }
    fn state(&self) -> Value {
        #[cfg(any(target_family="wasm",windows,target_os="android",target_os="macos"))]
        let error=self.engine.as_ref().and_then(Tts::error).or_else(||self.error.clone());
        #[cfg(all(not(target_family="wasm"),not(any(windows,target_os="android",target_os="macos"))))]
        let error=self.error.clone();
        #[cfg(any(target_family="wasm",windows,target_os="android",target_os="macos"))]
        let phase=self.engine.as_ref().map(Tts::phase).unwrap_or_else(||"idle".into());
        #[cfg(all(not(target_family="wasm"),not(any(windows,target_os="android",target_os="macos"))))]
        let phase=if self.playback.lock().unwrap().active{"playing"}else{"idle"};
        #[cfg(target_family="wasm")]let voice=self.engine.as_ref().and_then(Tts::voice);
        #[cfg(not(target_family="wasm"))]let voice=self.voice.clone();
        json!({"enabled":self.enabled,"speaking":self.playback.lock().unwrap().active,
            "phase":phase,"generation":self.generation,"text":self.text,"voice":voice,"profile":self.profile,"error":error,"backend":self.engine.as_ref().map(Tts::backend_name)})
    }
}
pub(crate) fn configure(enabled:bool){SPEECH.with(|cell|{let mut all=cell.borrow_mut();all.disabled=!enabled;for s in all.channels.values_mut(){if !enabled{s.stop();}s.enabled=enabled;}});}
pub(crate) fn state_for(channel:&str)->Value{SPEECH.with(|cell|{let all=cell.borrow();let mut value=all.channels.get(channel).map(Speech::state).unwrap_or_else(||json!({"enabled":!all.disabled,"speaking":false,"generation":0,"error":null}));value["channel"]=channel.into();value})}
pub(crate) fn speaking(channel:&str)->bool{state_for(channel)["speaking"]==true}
pub(crate) fn state()->Value{SPEECH.with(|cell|{let all=cell.borrow();let rows=all.channels.iter().map(|(id,s)|{let mut v=s.state();v["channel"]=id.as_str().into();v}).collect::<Vec<_>>();json!({"enabled":!all.disabled,"speaking":rows.iter().any(|v|v["speaking"]==true),"error":rows.iter().find_map(|v|v["error"].as_str()),"channels":rows})})}
pub(crate) fn stop(){SPEECH.with(|cell|{for s in cell.borrow_mut().channels.values_mut(){s.stop();}});}
pub(crate) fn stop_channel(channel:&str){SPEECH.with(|cell|{if let Some(s)=cell.borrow_mut().channels.get_mut(channel){s.stop();}});}
pub(crate) fn forget_channel(channel:&str){SPEECH.with(|cell|{if let Some(mut s)=cell.borrow_mut().channels.remove(channel){s.stop();}});}
pub(crate) fn forget_document(identity:&str){let _=SPEECH.try_with(|cell|{if let Ok(mut all)=cell.try_borrow_mut(){let prefix=format!("{identity}/");all.channels.retain(|key,s|{if key.starts_with(&prefix){s.stop();false}else{true}});}});}
pub(crate) fn command(argument:&str)->Result<String,String>{command_for("default",argument)}
pub(crate) fn command_for(channel:&str,argument:&str)->Result<String,String>{
 let options:Value=if argument.is_empty(){json!({})}else{serde_json::from_str(argument).map_err(|e|e.to_string())?};
 if let Some(enabled)=options["enabled"].as_bool(){configure(enabled);}
 if options["action"]=="stop-all"{stop();return Ok(state().to_string());}
 if options.as_object().is_some_and(|v|v.is_empty())||options["action"]=="state"{return Ok(state_for(channel).to_string());}
 SPEECH.with(|cell|{let mut all=cell.borrow_mut();let enabled=!all.disabled;
 if !all.channels.contains_key(channel){let profile=all.next_profile;all.next_profile+=1;all.channels.insert(channel.into(),Speech{profile,enabled,..Default::default()});}
 let s=all.channels.get_mut(channel).unwrap();
 if let Some(profile)=options["profile"].as_u64(){let profile=profile.min(7)as usize;if profile!=s.profile{s.stop();s.engine=None;s.profile=profile;s.voice=None;}}
 if let Some(voice)=options["voice"].as_str(){if s.voice.as_deref()!=Some(voice){s.stop();s.engine=None;s.voice=Some(voice.into());}}

        if let Some(enabled)=options["enabled"].as_bool() {
            if enabled { if let Err(error)=s.initialize(){s.error=Some(error.clone());return Err(error);} }
            else { s.stop(); }
            s.enabled=enabled;s.error=None;
        }
        match options["action"].as_str().unwrap_or("state") {
            "state"=>{},
            "voices"=>{s.initialize()?;
                #[cfg(not(target_family="wasm"))]return Ok(serde_json::to_string(&s.engine.as_ref().unwrap().voices().map_err(|e|e.to_string())?.iter().map(|v|json!({"id":v.id(),"name":v.name(),"language":v.language().to_string()})).collect::<Vec<_>>()).unwrap());
                #[cfg(target_family="wasm")]return Ok(s.engine.as_ref().unwrap().voices()?.to_string());
            },
            "voice"=>{s.stop();s.engine=None;s.voice=options["voice"].as_str().map(str::to_owned);if let Some(profile)=options["profile"].as_u64(){s.profile=profile.min(7) as usize;}s.initialize()?;},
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
            _=>return Err("Speech action must be state, voices, voice, speak or stop".into()),
        }
        let mut value=s.state();value["channel"]=channel.into();Ok(value.to_string())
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
        let mut s=Playback{active:true,id:Some(2),..Default::default()};
        s.finish(1);assert!(s.active);
        s.finish(2);assert!(!s.active);
        let mut early=Playback{active:true,..Default::default()};early.finish(3);early.started(Some(4));assert!(early.active);early.finish(4);assert!(!early.active);
    }
    #[test]fn one_document_stopping_does_not_stop_another_and_global_stop_invalidates_both(){
        SPEECH.with(|cell|{let mut all=cell.borrow_mut();*all=Channels::default();for id in ["doc-A","doc-B"]{all.channels.insert(id.into(),Speech{playback:Arc::new(Mutex::new(Playback{active:true,..Default::default()})),..Default::default()});}});
        stop_channel("doc-A");assert!(!speaking("doc-A"));assert!(speaking("doc-B"));assert_eq!(state()["speaking"],true);
        let generation=state_for("doc-B")["generation"].as_u64().unwrap();stop();assert!(!speaking("doc-B"));assert!(state_for("doc-B")["generation"].as_u64().unwrap()>generation);
        SPEECH.with(|s|s.borrow_mut().channels.clear());
    }
    #[test]fn documents_get_different_voice_profiles_without_opening_devices(){
        SPEECH.with(|s|*s.borrow_mut()=Channels{disabled:true,..Default::default()});
        let a:Value=serde_json::from_str(&command_for("doc-A",r#"{"action":"speak","text":"A"}"#).unwrap()).unwrap();
        let b:Value=serde_json::from_str(&command_for("doc-B",r#"{"action":"speak","text":"B"}"#).unwrap()).unwrap();assert_ne!(a["profile"],b["profile"]);assert_ne!(a["channel"],b["channel"]);
        configure(false);assert!(!speaking("doc-A"));assert!(!speaking("doc-B"));SPEECH.with(|s|*s.borrow_mut()=Channels::default());
    }

}
