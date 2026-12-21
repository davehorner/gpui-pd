//! An isolated Pd worklet session using the shared engine asset.
use std::rc::Rc;
use wasm_bindgen::prelude::*;
#[wasm_bindgen(module="/web/session-host.js")]
extern "C"{
    #[wasm_bindgen(js_name=createSession)]fn create(id:u32,pane:u32);
    #[wasm_bindgen(catch,js_name=sessionDispatch)]fn session_message(id:u32,command:&str,argument:&JsValue)->Result<(),JsValue>;
    #[wasm_bindgen(catch,js_name=sessionDispatch)]fn dispatch(id:u32,command:&str,argument:&str)->Result<(),JsValue>;
    #[wasm_bindgen(js_name=sessionLevels)]fn levels(id:u32)->Vec<f32>;
    #[wasm_bindgen(js_name=sessionVolume)]fn volume(id:u32,value:f32);
    #[wasm_bindgen(js_name=sessionMute)]fn mute(id:u32,value:bool);
    #[wasm_bindgen(js_name=sessionContext)]fn context(id:u32)->String;
    #[wasm_bindgen(js_name=restoreSessionContext)]fn restore_context(id:u32,context:&str);
    #[wasm_bindgen(js_name=disposeSession)]fn dispose(id:u32);
}
pub(crate) struct BrowserSession{key:u32}
static NEXT_SESSION:std::sync::atomic::AtomicU32=std::sync::atomic::AtomicU32::new(1000000);
impl BrowserSession{pub fn new(id:u64)->Result<Rc<dyn crate::EditorHost>,String>{let pane=id.try_into().map_err(|_|"Session ID out of range")?;let key=NEXT_SESSION.fetch_add(1,std::sync::atomic::Ordering::Relaxed);create(key,pane);Ok(Rc::new(Self{key}))}}
impl Drop for BrowserSession{fn drop(&mut self){dispose(self.key);}}
impl crate::EditorHost for BrowserSession{
    fn send_message(&self, receiver: &str, selector: &str, values: &[crate::Atom]) -> Result<(), String> {
        session_message(self.key, "message", &crate::js_message(receiver, selector, values)?).map_err(|e|format!("{e:?}"))
    }
    fn prepare_playback(&self,name:&str,sample_id:Option<&str>){let _=dispatch(self.key,"playback-profile",&serde_json::json!({"name":name,"id":sample_id}).to_string());}
    fn fork_session(&self,id:u64)->Result<Rc<dyn crate::EditorHost>,String>{Self::new(id)}
    fn release_session(&self)->Result<(),String>{dispose(self.key);Ok(())}
    fn document_context(&self)->Option<String>{Some(context(self.key))}
    fn companion_context(&self,value:Option<String>)->Option<String>{crate::arrangement::browser_folder_context(value)}
    fn restore_document_context(&self,text:&str)->Result<(),String>{restore_context(self.key,text);Ok(())}
    fn dispatch(&self,command:&str,argument:&str)->Result<(),String>{dispatch(self.key,command,argument).map_err(|e|format!("{e:?}"))}
    fn output_levels(&self)->Option<[f32;7]>{levels(self.key).try_into().ok()}
    fn volume_output(&self,value:f32){volume(self.key,value);}
    fn mute_output(&self,value:bool){mute(self.key,value);}
}
