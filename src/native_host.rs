//! Optional native audio host. The application supplies Android document UI.
use crate::{EditorHost,library::Example,live::LiveDocument};
use std::{cell::{RefCell,Cell},path::{Path,PathBuf},sync::{Arc,Mutex,mpsc},rc::Rc};
use cpal::traits::{DeviceTrait,HostTrait,StreamTrait};
struct State{playback:crate::playback::Transport,feed:crate::session_feed::Feed,has_audio_input:bool,capture:Option<crate::help_audition::Audio>,engine:pd_runtime::native::Engine,running:bool,muted:bool,volume:f32,levels:[f32;4],sum:[f64;2],peak:[f32;2],frames:u32,rate:u32,error:Option<String>}
mod session_audio;
mod network_playback;
impl State {
    fn update_session(&mut self, sample: Option<crate::session_feed::Sample>) -> bool {
        let State { engine, feed, .. } = self;
        match engine.try_has_receiver("emidi-session") {
            None => return false,
            Some(false) => { *feed = Default::default(); return true; }
            Some(true) => {}
        }
        feed.update(sample, |selector, values| {
            engine.send_message("emidi-session", selector, values).is_ok()
        });
        true
    }
}
struct Audio{state:Arc<Mutex<State>>}
type FileDialog=Box<dyn Fn(&str,&str)->Result<PathBuf,String>>;
pub struct NativeHost{
    publish_control:RefCell<Option<Box<dyn Fn(crate::playback::Playback)>>> ,
    incoming:RefCell<Option<(crate::playback::Playback, f64, std::time::Instant)>>,
    session_key:u64, graph:Arc<Mutex<session_audio::Graph>>, device:Rc<RefCell<Option<session_audio::Device>>>,
    help_results:RefCell<Vec<serde_json::Value>>,
    help_enabled:bool,
    help_loaded:Cell<bool>,
    #[cfg(not(feature="help-none"))]
    help_request:RefCell<Option<mpsc::Receiver<Result<crate::help_assets::Bundle,String>>>>,
    delivered:Rc<RefCell<std::collections::BTreeMap<String,Vec<u8>>>>,
    storage:PathBuf,directory:RefCell<PathBuf>,audio:RefCell<Option<Audio>>,
    events:RefCell<Vec<(String,String)>>,examples:RefCell<Vec<Example>>,example:RefCell<Option<Example>>,
    dialog:Option<FileDialog>,pending:RefCell<Option<PathBuf>>,
    output_volume:Cell<f32>,output_muted:Cell<bool>,
    loading:Cell<bool>,startup_pending:Cell<bool>,
    reported_dsp:Cell<Option<bool>>,transport:RefCell<Option<LiveDocument>>,session_control_init:RefCell<std::collections::HashMap<u32,String>>,
}
impl NativeHost{
    pub fn new(storage:PathBuf)->Result<Self,String>{
        Self::new_with_help(storage,true)
    }
    /// Help loads on demand after an explicit search or catalog request.
    pub fn new_with_help(storage:PathBuf,help_enabled:bool)->Result<Self,String>{
        let _=help_enabled; // Compiling help-none overrides runtime enablement.
        std::fs::create_dir_all(&storage).map_err(|e|e.to_string())?;
        let help_results=crate::help_audition::read_results(&crate::help_audition::result_directory(&storage));
        let host=Self{publish_control:Default::default(),incoming:Default::default(),help_loaded:Cell::new(false),#[cfg(not(feature="help-none"))] help_request:RefCell::new(None),session_key:0,graph:Default::default(),device:Default::default(),delivered:Default::default(),help_enabled,help_results:RefCell::new(help_results),directory:RefCell::new(storage.clone()),storage,audio:RefCell::new(None),events:RefCell::new(vec![]),examples:RefCell::new(vec![]),example:RefCell::new(None),dialog:None,pending:RefCell::new(None),output_volume:Cell::new(0.4),output_muted:Cell::new(false),loading:Cell::new(false),startup_pending:Cell::new(false),reported_dsp:Cell::new(None),transport:RefCell::new(None),session_control_init:Default::default()};
        #[cfg(feature="bundled-library")]
        host.mount(include_str!("../public/library/core-manifest.json"),include_bytes!("../public/library/core-assets.bin"))?;
        #[cfg(not(feature="bundled-library"))]
        {
            let bytes=include_bytes!("../patches/runtime/rev3~.pd");
            host.mount(&serde_json::json!({"examples":[],"files":[{"path":"/pd/extra/rev3~.pd","offset":0,"length":bytes.len()}]}).to_string(),bytes)?;
        }
        for(name,bytes)in crate::library::extension_files(){
            let target=host.storage.join("pd/extensions").join(name);
            std::fs::create_dir_all(target.parent().unwrap()).map_err(|e|e.to_string())?;
            std::fs::write(target,bytes).map_err(|e|e.to_string())?;
        }
        Ok(host)
    }
    pub fn with_file_dialog(mut self,dialog:impl Fn(&str,&str)->Result<PathBuf,String>+'static)->Self{self.dialog=Some(Box::new(dialog));self}
    pub fn mount(&self,manifest:&str,bytes:&[u8])->Result<(),String>{
        let manifest:serde_json::Value=serde_json::from_str(manifest).map_err(|e|e.to_string())?;
        for file in manifest["files"].as_array().ok_or("Invalid Pd library")?{
            let name=file["path"].as_str().ok_or("Missing asset path")?.strip_prefix("/pd/").ok_or("Invalid Pd asset prefix")?;
            let path=Path::new(name);if !path.components().all(|p|matches!(p,std::path::Component::Normal(_))){return Err("Invalid Pd asset path".into());}
            let offset=file["offset"].as_u64().ok_or("Missing asset offset")? as usize;let len=file["length"].as_u64().ok_or("Missing asset length")? as usize;
            let data=bytes.get(offset..offset.checked_add(len).ok_or("Invalid asset length")?).ok_or("Invalid asset bounds")?;
            self.delivered.borrow_mut().insert(format!("/pd/{name}"),data.to_vec());
            let target=self.storage.join("pd").join(path);std::fs::create_dir_all(target.parent().unwrap()).map_err(|e|e.to_string())?;std::fs::write(target,data).map_err(|e|e.to_string())?;
        }
        self.examples.borrow_mut().extend(serde_json::from_value::<Vec<Example>>(manifest["examples"].clone()).map_err(|e|e.to_string())?);Ok(())
    }
    fn event(&self,command:&str,value:impl Into<String>){self.events.borrow_mut().push((command.into(),value.into()));}
    fn audio(&self)->Result<Arc<Mutex<State>>,String>{
        if self.audio.borrow().is_none(){
            if self.device.borrow().is_none(){*self.device.borrow_mut()=Some(session_audio::open(self.graph.clone())?);}
            let rate=self.device.borrow().as_ref().unwrap().rate;self.graph.lock().unwrap().rate=rate;
            let mut engine=pd_runtime::native::Engine::new_in(rate,&self.storage)?;
            for path in ["pd/extra","pd/doc/3.audio.examples","pd/doc/7.stuff/synth","pd/extensions/else/Documentation/Extra-files","pd/extensions/else/Documentation/Extra-files/audio","pd/extensions/cyclone/documentation/extra_files"]{engine.search_path(&self.storage.join(path))?;}
            let state=Arc::new(Mutex::new(State{playback:Default::default(),feed:Default::default(),has_audio_input:false,capture:None,engine,running:false,muted:self.output_muted.get(),volume:self.output_volume.get(),levels:[-100.;4],sum:[0.;2],peak:[0.;2],frames:0,rate,error:None}));
            {let mut graph=self.graph.lock().unwrap();if !graph.routes.iter().any(|r|r.document==self.session_key){graph.ensure_document(self.session_key,&format!("Document {}",self.session_key))?;}graph.nodes.insert(self.session_key,Arc::downgrade(&state));}
            *self.audio.borrow_mut()=Some(Audio{state});
        }
        Ok(self.audio.borrow().as_ref().unwrap().state.clone())
    }
    /// Fan out to loaded documents without opening a device or waiting on DSP.
    pub fn update_session(&self, sample: Option<crate::session_feed::Sample>) {
        let Ok(graph) = self.graph.try_lock() else { return };
        let nodes: Vec<_> = graph.nodes.values().filter_map(|n| n.upgrade()).collect();
        drop(graph);
        for node in nodes {
            let Ok(mut state) = node.try_lock() else { continue };
            state.update_session(sample);
        }
    }
    pub fn levels(&self)->[f32;7]{
        self.audio.borrow().as_ref().map(|a|{let mut s=a.state.lock().unwrap();let active=s.running&&s.engine.dsp_active();[if active{1.}else{0.},if s.muted{1.}else{0.},s.levels[0],s.levels[1],s.levels[2],s.levels[3],s.volume]}).unwrap_or([0.,if self.output_muted.get(){1.}else{0.},-100.,-100.,-100.,-100.,self.output_volume.get()])
    }
    pub fn mute(&self,value:bool){self.output_muted.set(value);if let Some(a)=self.audio.borrow().as_ref(){a.state.lock().unwrap().muted=value;}}
    pub fn volume(&self,value:f32){let value=if value.is_finite(){value.clamp(0.,1.)}else{0.};self.output_volume.set(value);if let Some(a)=self.audio.borrow().as_ref(){a.state.lock().unwrap().volume=value;}}
    pub fn example_id(&self)->Option<String>{self.example.borrow().as_ref().map(|e|e.id.clone())}
    pub fn stop(&self){if let Some(a)=self.audio.borrow().as_ref(){let mut s=a.state.lock().unwrap();s.running=false;s.levels=[-100.;4];}self.event("event","DSP off");self.event("meters-reset","");}
    fn trigger_transport(&self,play:bool)->Result<(),String>{
        let Some(doc)=self.transport.borrow().clone()else{return Ok(())};
        let Some(audio)=self.audio.borrow().as_ref().map(|a|a.state.clone())else{return Ok(())};
        let mut state=audio.lock().unwrap();
        for(receiver,selector,values)in crate::session_document::transport_targets(&doc,play){state.engine.send_message(&receiver,&selector,&values)?;}
        Ok(())
    }
    fn session_control_messages(&self,doc:&LiveDocument,force:bool)->Vec<(String,f32)>{
        let mut seen=self.session_control_init.borrow_mut();if force||doc.replace_document{seen.clear();}
        let routes=self.graph.lock().unwrap().routes.clone();
        doc.nodes.iter().filter_map(|n|{
            let node=crate::model::Node{kind:n.kind.clone(),text:n.text.clone(),x:n.x,y:n.y};let widget=node.widget()?;
            let atoms=crate::model::atoms(&n.text);let send=match widget.name.as_str(){"tgl"=>atoms.get(3)?,"hsl"|"vsl"|"nbx"=>atoms.get(7)?,_=>return None};
            if !send.starts_with("gpui-session-"){return None;}
            let signature=n.creation_signature();if seen.get(&n.id)==Some(&signature){return None;}seen.insert(n.id,signature);
            Some((format!("__gpui_in_{}",n.id),crate::session_document::route_value(&n.text,&routes).unwrap_or(widget.initial)))
        }).collect()
    }
    fn initialize_playback(&self,engine:&mut pd_runtime::native::Engine,doc:&LiveDocument)->Result<(),String>{
        if !self.startup_pending.replace(false){return Ok(());}
        engine.editor_output_level(0.55);
        if let Some(example)=self.example.borrow().as_ref(){for startup in &example.startup{
            for node in doc.nodes.iter().filter(|n|n.parent==0&&n.kind==startup.kind&&(n.text==startup.text||n.text.starts_with(&format!("{} ",startup.text)))).take(if startup.all{usize::MAX}else{1}){
                engine.message(&format!("__gpui_in_{}",node.id),&startup.selector,&startup.values)?;
            }
        }}Ok(())
    }
    fn play_example(&self,doc:LiveDocument)->Result<(),String>{self.startup_pending.set(false);*self.transport.borrow_mut()=Some(doc.clone());
        let state=self.audio()?;let mut state=state.lock().unwrap();state.has_audio_input=doc.nodes.iter().any(|n|n.kind=="obj"&&n.text.split_whitespace().next()==Some("adc~"));state.engine.editor_load(doc.clone(),&self.directory.borrow())?;state.playback.begin(&doc,self.example_id());state.feed=Default::default();if let Some(capture)=state.capture.as_mut(){capture.reset();}
        state.engine.editor_output_level(0.55);
        if let Some(example)=self.example.borrow().as_ref(){for startup in &example.startup{
            let matches:Vec<_>=doc.nodes.iter().filter(|n|n.parent==0&&n.kind==startup.kind&&(n.text==startup.text||n.text.starts_with(&format!("{} ",startup.text)))).collect();
            for n in matches.iter().take(if startup.all{usize::MAX}else{1}){state.engine.message(&format!("__gpui_in_{}",n.id),&startup.selector,&startup.values)?;}
        }}state.engine.set_dsp(true)?;state.running=true;
        if let Some((frame,age,received))=self.incoming.take(){
            if state.playback.accept(&frame,age+received.elapsed().as_secs_f64()*1000.){state.running=frame.running;}
            else if !state.playback.defer_creation(&frame,age+received.elapsed().as_secs_f64()*1000.) {state.running=false;state.playback.remote=Some(frame.generation);self.event("event","Session patch layout differs");}
        }
        self.event("engine-loaded","");self.event("event",if state.running{"DSP on"}else{"DSP off"});Ok(())
    }
}
impl EditorHost for NativeHost{
    fn native_playback(self:Rc<Self>)->Option<Rc<NativeHost>>{Some(self)}
    fn session_audio_routes(&self,request:&str)->Result<Option<String>,String>{self.graph.lock().unwrap().command(request).map(Some)}
    fn session_mix_levels(&self)->Option<[f32;7]>{let g=self.graph.lock().unwrap();Some([if g.running{1.}else{0.},if g.muted{1.}else{0.},g.levels[0],g.levels[1],g.levels[2],g.levels[3],g.master])}
    fn configure_session_mix(&self,gain:f32,muted:bool,master:f32,master_muted:bool)->bool{
        {let mut graph=self.graph.lock().unwrap();graph.master=master;graph.muted=master_muted;}
        self.volume(gain);self.mute(muted);true
    }
    fn prepare_playback(&self,name:&str,sample_id:Option<&str>){
        let example=self.examples.borrow().iter().find(|e|sample_id==Some(e.id.as_str())||Path::new(&e.path).file_name().and_then(|s|s.to_str())==Some(name)).cloned();
        if self.example.borrow().as_ref().map(|e|&e.id)!=example.as_ref().map(|e|&e.id){*self.example.borrow_mut()=example;self.startup_pending.set(true);}
    }
    fn fork_session(&self,id:u64)->Result<Rc<dyn EditorHost>,String>{let host=Self{publish_control:Default::default(),incoming:Default::default(),help_loaded:Cell::new(self.help_loaded.get()),#[cfg(not(feature="help-none"))] help_request:RefCell::new(None),session_key:id,graph:if id==0{Default::default()}else{self.graph.clone()},device:if id==0{Default::default()}else{self.device.clone()},delivered:self.delivered.clone(),help_enabled:self.help_enabled,help_results:RefCell::new(vec![]),storage:self.storage.clone(),directory:RefCell::new(self.directory.borrow().clone()),audio:RefCell::new(None),events:RefCell::new(vec![]),examples:RefCell::new(self.examples.borrow().clone()),example:RefCell::new(None),dialog:None,pending:RefCell::new(None),output_volume:Cell::new(0.4),output_muted:Cell::new(false),loading:Cell::new(false),startup_pending:Cell::new(false),reported_dsp:Cell::new(None),transport:RefCell::new(None),session_control_init:Default::default()};Ok(Rc::new(host))}
    fn release_session(&self)->Result<(),String>{
        if let Some(audio)=self.audio.borrow_mut().take(){let mut state=audio.state.lock().unwrap();state.running=false;let empty=crate::live::LiveDocument::new(&crate::model::Patch::empty("empty"),false,true);state.engine.editor_load(empty,&self.directory.borrow())?;}Ok(())
    }
    fn document_context(&self)->Option<String>{Some(self.directory.borrow().to_string_lossy().into_owned())}
    fn delivered_assets(&self)->std::collections::BTreeMap<String,Vec<u8>>{self.delivered.borrow().clone()}
    fn companion_context(&self,context:Option<String>)->Option<String>{context.filter(|c|Path::new(c)!=self.storage)}
    fn restore_document_context(&self,context:&str)->Result<(),String>{self.dispatch("directory",context)}
    #[cfg(target_os="android")]
    fn load_settings(&self)->Result<Option<String>,String>{crate::settings::read_path(&self.storage.join("settings.json"))}
    #[cfg(target_os="android")]
    fn save_settings(&self,text:&str)->Result<(),String>{crate::settings::write_path(&self.storage.join("settings.json"),text)}
    fn asset_bytes(&self,name:&str)->Option<Vec<u8>>{
        let path=std::path::Path::new(name);if path.is_absolute()||name.contains(':')||name.contains('\\'){return None;}
        let directory=self.directory.borrow().canonicalize().ok()?;let storage=self.storage.canonicalize().ok()?;
        let path=directory.join(path).canonicalize().ok()?;
        if !path.starts_with(&directory)&&!path.starts_with(&storage){return None;}
        if std::fs::metadata(&path).ok()?.len()>8*1024*1024{return None;}
        std::fs::read(path).ok()
    }
    fn assist_asset_bytes(&self,name:&str)->Option<Vec<u8>>{
        let root=self.storage.join("pd/app").canonicalize().ok()?;
        let path=root.join(name).canonicalize().ok()?;
        if !path.starts_with(&root)||std::fs::metadata(&path).ok()?.len()>64*1024*1024{return None;}
        std::fs::read(path).ok()
    }
    fn take_help_results(&self)->Vec<serde_json::Value>{std::mem::take(&mut *self.help_results.borrow_mut())}
    fn output_levels(&self)->Option<[f32;7]>{Some(self.levels())}
    fn mute_output(&self,muted:bool){self.mute(muted);}
    fn volume_output(&self,volume:f32){self.volume(volume);}
    fn native_files(&self)->bool{true}
    fn send_message(&self, receiver: &str, selector: &str, values: &[crate::Atom]) -> Result<(), String> {
        let state=self.audio()?;let mut state=state.lock().unwrap();
        if state.running && state.queue_control(receiver, selector, values){
            if let Some(send)=self.publish_control.borrow().as_ref(){
                if let Some(delta)=state.delta(){
                    drop(state);
                    send(delta);
                }
            }
            return Ok(())
        }
        state.engine.send_message(receiver, selector, values)
    }
    fn dispatch(&self,command:&str,argument:&str)->Result<(),String>{
        match command{
            "help-load"=>{
                #[cfg(not(feature="help-none"))]
                if self.help_enabled&&!self.help_loaded.get()&&self.help_request.borrow().is_none(){
                    let(tx,rx)=mpsc::channel();*self.help_request.borrow_mut()=Some(rx);
                    self.event("event","Loading help catalog...");
                    std::thread::spawn(move||{let _=tx.send(crate::help_assets::load_selected());});
                }
            }


            "help-audition-begin"=>{let value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;let audio=self.audio()?;let mut state=audio.lock().unwrap();state.capture=Some(crate::help_audition::Audio::new(state.rate,value["seconds"].as_u64().unwrap_or(15)));}
            "help-audition-save"=>{let mut report:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;
                let (audio,prints)=self.audio.borrow().as_ref().map(|a|{let mut state=a.state.lock().unwrap();(state.capture.take(),state.engine.take_prints())}).unwrap_or_default();
                let mut console=crate::help_audition::Console{lines:serde_json::from_value(report["console"].clone()).unwrap_or_default(),messages:report["console_message_count"].as_u64().unwrap_or(0) as usize,errors:report["console_error_count"].as_u64().unwrap_or(0) as usize,dropped:report["console_dropped"].as_u64().unwrap_or(0) as usize};console.push(&prints);report.as_object_mut().unwrap().extend(console.value().as_object().unwrap().clone());
                let result=crate::help_audition::save_result(&crate::help_audition::result_directory(&self.storage),report,audio)?;self.help_results.borrow_mut().push(result);}

            "test-assets"=>{let bundle:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;let bytes:Vec<u8>=serde_json::from_value(bundle["bytes"].clone()).map_err(|e|e.to_string())?;self.mount(&bundle["manifest"].to_string(),&bytes)?;}
            "resume"=>{let state=self.audio()?;{let mut state=state.lock().unwrap();state.engine.set_dsp(true)?;state.running=true;}self.event("event","DSP on");}
            "start"=>{let doc:LiveDocument=serde_json::from_str(argument).map_err(|e|e.to_string())?;let state=self.audio()?;let initial_controls=self.session_control_messages(&doc,true);let mut state=state.lock().unwrap();state.has_audio_input=doc.nodes.iter().any(|n|n.kind=="obj"&&n.text.split_whitespace().next()==Some("adc~"));state.engine.editor_sync(doc.clone(),&self.directory.borrow())?;
                state.playback.start_document(&doc,self.example_id());
                state.feed=Default::default();
                for(receiver,value)in initial_controls{state.engine.send_message(&receiver,"set",&[crate::Atom::Float(value)])?;}
                *self.transport.borrow_mut()=Some(doc.clone());self.initialize_playback(&mut state.engine,&doc)?;
                state.engine.set_dsp(true)?;state.running=true;self.event("event","DSP on");}
            "sync"=>{if self.loading.get(){return Ok(());}let doc:LiveDocument=serde_json::from_str(argument).map_err(|e|e.to_string())?;*self.transport.borrow_mut()=Some(doc.clone());let initial_controls=self.session_control_messages(&doc,false);if let Some(a)=self.audio.borrow().as_ref(){let mut state=a.state.lock().unwrap();state.has_audio_input=doc.nodes.iter().any(|n|n.kind=="obj"&&n.text.split_whitespace().next()==Some("adc~"));if doc.scope==0 {
                    let (layout,slots)=crate::playback::layout(&doc);
                    if doc.replace_document || state.playback.frame.as_ref().is_none_or(|p|p.layout!=layout) {
                        state.feed=Default::default();
                        if !doc.replace_document && state.playback.advancing_creation(layout) {
                            if let Some(running)=state.playback.advance_creation(&doc){state.running=running;}
                        } else {
                            let id=if doc.replace_document{crate::playback::Transport::replacement_id(self.example_id(),layout)}else{None};
                            state.playback.begin(&doc,id);
                        }
                    } else {state.playback.slots=slots;}
                } state.engine.editor_sync(doc,&self.directory.borrow())?;for(receiver,value)in initial_controls{state.engine.send_message(&receiver,"set",&[crate::Atom::Float(value)])?;}}}
            "session-document"|"session-local"=>{
                if let Some(a)=self.audio.borrow().as_ref(){a.state.lock().unwrap().playback.session_document=command=="session-document";}
            }
            "session-play"=>{self.trigger_transport(true)?;},
            "stop"=>{self.trigger_transport(false)?;self.stop();},
            "directory"=>{self.loading.set(false);*self.directory.borrow_mut()=PathBuf::from(argument);*self.example.borrow_mut()=None;}
            "view-refresh"=>{let id=argument.parse().map_err(|_|"Invalid runtime view ID")?;let state=self.audio()?;let view=state.lock().unwrap().engine.editor_view(id)?;self.event("view-update",view);}
            "canvas-focus"=>{let value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;if let Some(a)=self.audio.borrow().as_ref(){a.state.lock().unwrap().engine.editor_focus(value["id"].as_u64().unwrap_or(0) as u32,value["active"].as_bool().unwrap_or(false));}}
            "canvas-state"=>{let v:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;if let Some(a)=self.audio.borrow().as_ref(){let bounds=std::array::from_fn(|i|v["bounds"][i].as_f64().unwrap_or(0.) as f32);a.state.lock().unwrap().engine.editor_canvas_state(v["id"].as_u64().unwrap_or(0) as u32,v["active"].as_bool().unwrap_or(false),v["visible"].as_bool().unwrap_or(false),v["editing"].as_bool().unwrap_or(false),bounds);}}
            "canvas-mouse"=>{let v:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;if let Some(a)=self.audio.borrow().as_ref(){let pair=|key:&str|std::array::from_fn(|i|v[key][i].as_f64().unwrap_or(0.) as f32);a.state.lock().unwrap().engine.editor_canvas_mouse(v["id"].as_u64().unwrap_or(0) as u32,v["phase"].as_i64().unwrap_or(1) as i32,pair("position"),pair("screen"),pair("delta"));}}
            "view-adopt"=>{}
            "view"=>{let id=argument.parse().map_err(|_|"Invalid runtime view ID")?;let state=self.audio()?;let view=state.lock().unwrap().engine.editor_view(id)?;self.event("view-feedback",view);}
            "message"=>{
                #[derive(serde::Deserialize)]
                struct Message { receiver:String, selector:String, #[serde(default)] values:Vec<crate::Atom> }
                let m:Message=serde_json::from_str(argument).map_err(|e|e.to_string())?;
                self.send_message(&m.receiver, &m.selector, &m.values)?;
            }
            "example"=>{
                let example=self.examples.borrow().iter().find(|e|e.id==argument).cloned().ok_or("Unknown Pd example")?;
                #[cfg(not(feature="help-none"))]
                if !self.storage.join("pd").join(&example.path).is_file(){
                    let help=crate::help_assets::load_for(&example)?;self.mount(&help.manifest.to_string(),&help.bytes)?;
                }
                let path=self.storage.join("pd").join(&example.path);let bytes=std::fs::read(&path).map_err(|e|e.to_string())?;let source=crate::model::decode_source(&bytes).into_owned();
                #[cfg(not(feature="help-none"))]
                if self.help_enabled&&crate::companions::needs_else_audio(&source,|name|path.parent().unwrap().join(name).is_file()||self.storage.join("pd/extensions/else/Documentation/Extra-files/audio").join(name).is_file()){
                    let help=crate::help_assets::load_library("else")?;self.mount(&help.manifest.to_string(),&help.bytes)?;
                }
                self.stop();*self.directory.borrow_mut()=path.parent().unwrap().to_owned();*self.example.borrow_mut()=Some(example.clone());
                self.loading.set(true);
                self.event("load",source);self.event("sample-info",serde_json::json!({"id":example.id,"name":path.file_name().unwrap().to_string_lossy(),"description":example.description}).to_string());
                self.event("native-play-example","");
            }
            "play-example"=>self.event("native-play-example",""),
            "example-document"=>{
                self.loading.set(false);
                // A newer remote example superseded this document while its
                // editor events were queued. Never apply its controls here.
                let next = self.incoming.borrow().as_ref()
                    .and_then(|(frame,_,_)| frame.example.clone())
                    .filter(|id| self.example_id().as_ref()!=Some(id));
                if let Some(id)=next {
                    if let Err(error)=self.dispatch("example",&id){self.incoming.take();return Err(error);}
                } else {
                    self.play_example(serde_json::from_str(argument).map_err(|e|e.to_string())?)?;
                }
            }
            "save-patch-folder"=>{
                let request:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;
                let directory=self.directory.borrow();let root=if *directory==self.storage{None}else{Some(directory.as_path())};
                let files=crate::patch_folder::snapshot(root,request["name"].as_str().ok_or("Missing patch name")?,request["source"].as_str().ok_or("Missing patch source")?)?;
                let destination=Path::new(request["destination"].as_str().ok_or("Choose a destination folder")?);
                crate::patch_folder::write_new(destination,&files)?;
                self.event("event",format!("Saved patch folder: {} ({} files)",destination.display(),files.len()));
            }
            "open"|"save"=>{if self.pending.borrow().is_some(){return Err("A document picker is already open".into());}let dialog=self.dialog.as_ref().ok_or("Native document picker is unavailable")?;*self.pending.borrow_mut()=Some(dialog(command,argument)?);}
            _=>return Err(format!("Unsupported native editor command: {command}")),
        }Ok(())
    }
    fn poll(&self)->Vec<(String,String)>{
        #[cfg(not(feature="help-none"))]
        {
        let result=self.help_request.borrow().as_ref().and_then(|rx|match rx.try_recv(){Ok(value)=>Some(value),Err(mpsc::TryRecvError::Disconnected)=>Some(Err("Help request stopped; open Help to retry".into())),Err(mpsc::TryRecvError::Empty)=>None});
        if let Some(result)=result{
            self.help_request.borrow_mut().take();
            match result.and_then(|help|{self.mount(&help.manifest.to_string(),&help.bytes)?;crate::help_catalog::set_host_metadata(&help.metadata)?;crate::library::set_help_examples(help.examples);Ok(())}){
                Ok(())=>{self.help_loaded.set(true);self.event("event","Help catalog ready");}
                Err(error)=>self.event("event",format!("Help unavailable: {error}. Open Help or search again to retry.")),
            }
        }

        }

        let path=self.pending.borrow().clone();if let Some(path)=path{if let Ok(data)=std::fs::read_to_string(&path){*self.pending.borrow_mut()=None;let _=std::fs::remove_file(&path);
            match serde_json::from_str::<serde_json::Value>(&data){Ok(value)=>{
                if let Some(source)=value["source"].as_str(){self.event("documents",serde_json::json!({"action":"open","source":source,"name":value["name"].as_str().unwrap_or("patch.pd"),"context":value["directory"]}).to_string());}
                if value["saved"]==true{self.event("native-saved",value["name"].as_str().unwrap_or("patch.pd"));}
                if let Some(error)=value["error"].as_str(){self.event("event",error);}
            },Err(error)=>self.event("event",format!("Document picker: {error}"))}
        }}
        if let Some(a)=self.audio.borrow().as_ref(){let mut state=a.state.lock().unwrap();let dsp=state.running&&state.engine.dsp_active();if self.reported_dsp.replace(Some(dsp))!=Some(dsp){self.event("event",if dsp{"DSP on"}else{"DSP off"});}match state.engine.editor_gops(){Ok(Some(views))=>self.event("gop-feedback",views),Err(error)=>self.event("event",error),_=>{}}let mut feedback=state.engine.editor_feedback();feedback.extend(state.playback.feedback.drain(..).map(|(id,v)|(id.to_string(),v)));if !feedback.is_empty(){self.event("meter-feedback",serde_json::to_string(&feedback).unwrap());}for array in state.engine.editor_arrays(){self.event("array-feedback",serde_json::to_string(&array).unwrap());}let prints=state.engine.take_prints();for line in prints.lines(){if let Some(name)=line.strip_prefix("__GPUI_JS__:"){self.event("run-patch-script",name);}else{self.event("event",line);}}if let Some(error)=state.error.take(){self.event("event",format!("Audio output: {error}"));}}
        self.events.take()
    }
}
fn db(value:f32)->f32{if value>0.00001{20.*value.log10()}else{-100.}}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn newer_bundled_selection_supersedes_loading_document(){
        let storage=std::env::temp_dir().join(format!("pd-follow-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&storage).unwrap();
        let host=NativeHost::new_with_help(storage.clone(),false).unwrap();
        let bundle:serde_json::Value=serde_json::from_str(&crate::library::test_bundle()).unwrap();
        let bytes:Vec<u8>=serde_json::from_value(bundle["bytes"].clone()).unwrap();
        host.mount(&bundle["manifest"].to_string(),&bytes).unwrap();
        let frame=|id:&str,generation|crate::playback::Playback{
            example:Some(id.into()),layout:1,generation,ms:0,running:true,baseline:vec![],events:vec![]
        };
        host.follow_playback(frame("editor-demo",1),10.).unwrap();
        host.follow_playback(frame("test-javascript-ui",2),20.).unwrap();
        host.follow_playback(frame("not-installed",3),30.).unwrap();
        host.dispatch("example-document","{}").unwrap();
        assert_eq!(host.example_id().as_deref(),Some("test-javascript-ui"));
        assert_eq!(host.incoming.borrow().as_ref().unwrap().1,20.);
        std::fs::remove_dir_all(storage).unwrap();
    }
    #[test]
    fn assist_assets_use_library_root_for_nested_patches(){
        let storage=std::env::temp_dir().join(format!("pd-assist-assets-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let host=NativeHost::new_with_help(storage.clone(),false).unwrap();
        let root=storage.join("pd/app");std::fs::create_dir_all(root.join("nested")).unwrap();
        std::fs::write(root.join("tour.assist.json"),b"{}").unwrap();
        std::fs::write(storage.join("pd/outside.json"),b"outside").unwrap();
        *host.directory.borrow_mut()=root.join("nested");
        assert_eq!(host.assist_asset_bytes("tour.assist.json"),Some(b"{}".to_vec()));
        assert!(host.assist_asset_bytes("../outside.json").is_none());
        drop(host);std::fs::remove_dir_all(storage).unwrap();
    }
    #[cfg(feature="bundled-library")]
    #[test]
    fn all_upstream_examples_generate_native_audio(){
        let storage=std::env::temp_dir().join(format!("pd-upstream-test-{}",std::process::id()));
        let host=NativeHost::new_with_help(storage.clone(),false).unwrap();let mut failures=vec![];
        assert!(!host.examples.borrow().is_empty(),"Bundled examples must actually be mounted");
        for advertised in crate::library::examples().iter().filter(|e|e.path.starts_with("doc/")){
            assert!(host.examples.borrow().iter().any(|mounted|mounted.id==advertised.id),"Sidebar advertises an unmounted example: {}",advertised.id);
        }
        // Reference and extension help include intentionally silent control examples.
        // Their loading/GOP/array checks live in library's extension test.
        for example in host.examples.borrow().iter().filter(|e|!e.path.starts_with("extensions/")&&!e.id.starts_with("pd-help-")){
            let path=storage.join("pd").join(&example.path);let source=std::fs::read_to_string(&path).unwrap();
            let mut patch=crate::model::Patch::parse(&source).unwrap();let mut id=1;patch.ensure_ids(&mut id);let doc=LiveDocument::new(&patch,false,false);
            let mut engine=pd_runtime::native::Engine::new(48000).unwrap();
            for dir in [storage.join("pd/extra"),storage.join("pd/doc/3.audio.examples"),storage.join("pd/doc/7.stuff/synth")]{engine.search_path(&dir).unwrap();}
            // Repeated load catches global-table collisions during replacement.
            engine.editor_load(doc.clone(),path.parent().unwrap()).unwrap();
            engine.editor_load(doc.clone(),path.parent().unwrap()).unwrap();engine.editor_output_level(0.55);
            for startup in &example.startup{for node in doc.nodes.iter().filter(|n|n.parent==0&&n.kind==startup.kind&&(n.text==startup.text||n.text.starts_with(&format!("{} ",startup.text)))).take(if startup.all{usize::MAX}else{1}){engine.message(&format!("__gpui_in_{}",node.id),&startup.selector,&startup.values).unwrap();}}
            let view=crate::gop::RuntimeView::parse(&engine.editor_view(0).unwrap()).unwrap();
            for (i,node) in patch.nodes.iter().enumerate().filter(|(_,n)|n.kind=="text"){let control=view.nodes.iter().find(|c|c.id==patch.ids[i]).unwrap();assert_eq!(patch.display_text(i),control.display,"{}: {}",example.id,node.text);}
            let mut energy=[0.;2];let mut peak=[0f32;2];
            for _ in 0..96000{let sample=engine.next_stereo();for i in 0..2{assert!(sample[i].is_finite(),"{} invalid PCM",example.id);energy[i]+=sample[i]*sample[i];peak[i]=peak[i].max(sample[i].abs());}}
            eprintln!("{} energy={energy:?} peak={peak:?}",example.id);
            let prints=engine.take_prints().to_lowercase();assert!(!["couldn't create","can't load","read failed","no such file"].iter().any(|error|prints.contains(error)),"{} missing dependency: {prints}",example.id);
            if energy.iter().any(|v|*v<0.01)||peak.iter().any(|v|*v>2.){failures.push(example.id.clone());}
        }
        assert!(failures.is_empty(),"Failed upstream examples: {failures:?}");
    }
}

#[cfg(not(target_os="android"))]
impl crate::Editor{
    pub(crate) fn native_patch_folder(&mut self,cx:&mut gpui_kit::Context<Self>){
        let name=self.save_name();let folder=std::path::Path::new(&name).file_stem().and_then(|s|s.to_str()).unwrap_or("patch").to_owned();
        let request=serde_json::json!({"name":name,"source":self.save_source()});let host=self.host_bridge.clone();
        let picker=cx.prompt_for_new_path(&std::env::current_dir().unwrap_or_default(),Some(&folder));
        cx.spawn(async move|editor,cx|{if let Ok(Ok(Some(path)))=picker.await{let mut request=request;request["destination"]=path.to_string_lossy().as_ref().into();
            let result=host.dispatch("save-patch-folder",&request.to_string());let _=editor.update(cx,|e,cx|{if let Err(error)=result{let _=e.command("event",&format!("error: Save Patch Folder: {error}"),cx);}cx.notify();});
        }}).detach();
    }
    pub(crate) fn native_file(&mut self,command:&str,cx:&mut gpui_kit::Context<Self>){
        use gpui_kit::*;
        let save=command=="save";let source=self.save_source();let name=self.save_name();
        let picker=if save{cx.prompt_for_new_path(&std::env::current_dir().unwrap_or_default(),Some(&name))}else{
            let picker=cx.prompt_for_paths(PathPromptOptions{files:true,directories:false,multiple:false,prompt:Some("Open Pure Data patch".into())});
            let(tx,rx)=futures_channel::oneshot::channel();cx.spawn(async move|_,_|{let result=picker.await.map(|r|r.map(|p|p.and_then(|v|v.into_iter().next())));if let Ok(result)=result{let _=tx.send(result);}}).detach();rx
        };
        cx.spawn(async move|editor,cx|{if let Ok(Ok(Some(path)))=picker.await{
            let result=if save{std::fs::write(&path,&source).map(|_|None)}else{std::fs::read_to_string(&path).map(Some)};
            let _=editor.update(cx,|editor,cx|match result{Ok(data)=>{
                if let Some(source)=data{let _=editor.command("documents",&serde_json::json!({"action":"open","source":source,"name":path.file_name().unwrap().to_string_lossy(),"context":path.parent().unwrap().to_string_lossy()}).to_string(),cx);}
                if !save||!editor.has_runtime_view(){editor.document_name=path.file_name().unwrap().to_string_lossy().into_owned();}editor.dirty=false;editor.logs.push(format!("{} {}",if save{"Saved"}else{"Opened"},path.display()));cx.notify();
            },Err(error)=>{editor.logs.push(error.to_string());cx.notify();}});
        }}).detach();
    }
}

#[cfg(all(test,feature="bundled-library"))]mod session_play_tests{
 use super::*;
 #[test]fn session_controls_initialize_silently_without_changing_routes(){
  let dir=std::env::temp_dir().join(format!("pd-session-controls-{}",std::process::id()));let host=NativeHost::new_with_help(dir.clone(),false).unwrap();
  host.graph.lock().unwrap().ensure_document(1,"Tone").unwrap();
  let mut patch=crate::model::Patch::parse(&crate::session_document::source(&[(1,"Tone".into(),1.,false)],0.4,false)).unwrap();patch.ensure_ids(&mut 1);
  let doc=LiveDocument::new(&patch,false,false);let route=doc.nodes.iter().find(|n|n.text.contains("gpui-session-1-route")).unwrap().id;
  let mut engine=pd_runtime::native::Engine::new(48000).unwrap();engine.editor_load(doc.clone(),&dir).unwrap();engine.take_prints();
  for(receiver,value)in host.session_control_messages(&doc,true){engine.send_message(&receiver,"set",&[crate::Atom::Float(value)]).unwrap();}
  engine.editor_gops().unwrap();assert!(engine.editor_feedback().contains(&(route.to_string(),1.)));
  assert!(!engine.take_prints().contains("__GPUI_SESSION__"));assert!(host.session_control_messages(&doc,false).is_empty());
  host.graph.lock().unwrap().command(r#"{"action":"connect","document":1,"to":"session"}"#).unwrap();
  assert!(host.session_control_messages(&doc,true).contains(&(format!("__gpui_in_{route}"),0.)));
  drop(engine);drop(host);std::fs::remove_dir_all(dir).unwrap();
 }
 #[test]fn reopened_classic_synth_gets_its_startup_once(){
  let dir=std::env::temp_dir().join(format!("pd-session-play-test-{}",std::process::id()));let host=NativeHost::new_with_help(dir.clone(),false).unwrap();
  host.prepare_playback("J08.classicsynth.pd",None);assert!(host.startup_pending.get());let example=host.example.borrow().clone().unwrap();
  let path=dir.join("pd").join(example.path);let mut patch=crate::model::Patch::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();patch.ensure_ids(&mut 1);let doc=LiveDocument::new(&patch,false,true);
  let mut engine=pd_runtime::native::Engine::new(48000).unwrap();engine.search_path(&dir.join("pd/extra")).unwrap();engine.editor_load(doc.clone(),path.parent().unwrap()).unwrap();host.initialize_playback(&mut engine,&doc).unwrap();engine.set_dsp(true).unwrap();
  let energy=(0..96000).map(|_|engine.next_stereo().iter().map(|v|v*v).sum::<f32>()).sum::<f32>();assert!(energy>0.001,"Classic Synth remained silent: {energy}");assert!(!host.startup_pending.get());
  host.prepare_playback("J08.classicsynth.pd",None);assert!(!host.startup_pending.get(),"Resume must preserve user controls");drop(engine);drop(host);std::fs::remove_dir_all(dir).unwrap();
 }
}
#[cfg(all(test,not(feature="help-none")))]
mod lazy_help_tests{
    use super::*;
    #[test]
    fn help_startup_is_offline_and_failed_requests_are_retryable(){
        let path=std::env::temp_dir().join(format!("pd-help-lazy-{}",std::process::id()));
        let host=NativeHost::new_with_help(path,true).unwrap();
        assert!(!host.help_loaded.get());assert!(host.help_request.borrow().is_none());
        let(tx,rx)=mpsc::channel();*host.help_request.borrow_mut()=Some(rx);
        tx.send(Err("offline test".into())).unwrap();
        let events=host.poll();
        assert!(events.iter().any(|(_,value)|value.contains("offline test")&&value.contains("retry")));
        assert!(host.help_request.borrow().is_none());assert!(!host.help_loaded.get());
        assert!(host.dispatch("stop","").is_ok());
    }
}
