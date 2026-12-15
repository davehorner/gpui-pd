//! Optional native audio host. The application supplies Android document UI.
use crate::{EditorHost,library::Example,live::LiveDocument};
use std::{cell::{RefCell,Cell},path::{Path,PathBuf},sync::{Arc,Mutex,mpsc}};
use cpal::traits::{DeviceTrait,HostTrait,StreamTrait};
struct State{capture:Option<crate::help_audition::Audio>,engine:pd_runtime::native::Engine,running:bool,muted:bool,volume:f32,levels:[f32;4],sum:[f64;2],peak:[f32;2],frames:u32,rate:u32,error:Option<String>}
struct Audio{state:Arc<Mutex<State>>,_stop:mpsc::Sender<()>}
type FileDialog=Box<dyn Fn(&str,&str)->Result<PathBuf,String>>;
pub struct NativeHost{
    help_results:RefCell<Vec<serde_json::Value>>,
    help_enabled:bool,
    storage:PathBuf,directory:RefCell<PathBuf>,audio:RefCell<Option<Audio>>,
    events:RefCell<Vec<(String,String)>>,examples:RefCell<Vec<Example>>,example:RefCell<Option<Example>>,
    dialog:Option<FileDialog>,pending:RefCell<Option<PathBuf>>,
    output_volume:Cell<f32>,output_muted:Cell<bool>,
    loading:Cell<bool>,
    reported_dsp:Cell<Option<bool>>,
}
impl NativeHost{
    pub fn new(storage:PathBuf)->Result<Self,String>{
        Self::new_with_help(storage,true)
    }
    /// Help is downloaded by default. A shell may disable it at runtime.
    pub fn new_with_help(storage:PathBuf,help_enabled:bool)->Result<Self,String>{
        let _=help_enabled; // Compiling help-none overrides runtime enablement.
        std::fs::create_dir_all(&storage).map_err(|e|e.to_string())?;
        let help_results=crate::help_audition::read_results(&crate::help_audition::result_directory(&storage));
        let host=Self{help_enabled,help_results:RefCell::new(help_results),directory:RefCell::new(storage.clone()),storage,audio:RefCell::new(None),events:RefCell::new(vec![]),examples:RefCell::new(vec![]),example:RefCell::new(None),dialog:None,pending:RefCell::new(None),output_volume:Cell::new(0.4),output_muted:Cell::new(false),loading:Cell::new(false),reported_dsp:Cell::new(None)};
        #[cfg(feature="bundled-library")]
        host.mount(include_str!("../public/library/core-manifest.json"),include_bytes!("../public/library/core-assets.bin"))?;
        #[cfg(not(feature="bundled-library"))]
        {
            let bytes=include_bytes!("../patches/runtime/rev3~.pd");
            host.mount(&serde_json::json!({"examples":[],"files":[{"path":"/pd/extra/rev3~.pd","offset":0,"length":bytes.len()}]}).to_string(),bytes)?;
        }
        #[cfg(not(feature="help-none"))]
        if help_enabled {
            let help=crate::help_assets::load_selected()?;
            host.mount(&help.manifest.to_string(),&help.bytes)?;
            crate::library::set_help_examples(help.examples);
            crate::help_catalog::set_host_metadata(&help.metadata)?;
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
            let target=self.storage.join("pd").join(path);std::fs::create_dir_all(target.parent().unwrap()).map_err(|e|e.to_string())?;std::fs::write(target,data).map_err(|e|e.to_string())?;
        }
        self.examples.borrow_mut().extend(serde_json::from_value::<Vec<Example>>(manifest["examples"].clone()).map_err(|e|e.to_string())?);Ok(())
    }
    fn event(&self,command:&str,value:impl Into<String>){self.events.borrow_mut().push((command.into(),value.into()));}
    fn audio(&self)->Result<Arc<Mutex<State>>,String>{
        if self.audio.borrow().is_none(){
            let storage=self.storage.clone();let volume=self.output_volume.get();let muted=self.output_muted.get();let(tx,rx)=mpsc::sync_channel(1);let(stop,wait)=mpsc::channel();
            std::thread::spawn(move||{
                let result:Result<_,String>=(||{
                    let device=cpal::default_host().default_output_device().ok_or("No audio output device")?;
                    let supported=device.default_output_config().map_err(|e|e.to_string())?;let config:cpal::StreamConfig=supported.clone().into();
                    let state=Arc::new(Mutex::new(State{capture:None,engine:pd_runtime::native::Engine::new_in(config.sample_rate,&storage)?,running:false,muted,volume,levels:[-100.;4],sum:[0.;2],peak:[0.;2],frames:0,rate:config.sample_rate,error:None}));
                    {let mut state=state.lock().unwrap();for path in ["pd/extra","pd/doc/3.audio.examples","pd/doc/7.stuff/synth","pd/extensions/else/Documentation/Extra-files","pd/extensions/else/Documentation/Extra-files/audio","pd/extensions/cyclone/documentation/extra_files"]{state.engine.search_path(&storage.join(path))?;}}
                    let stream=match supported.sample_format(){cpal::SampleFormat::F32=>stream::<f32>(&device,&config,state.clone()),cpal::SampleFormat::I16=>stream::<i16>(&device,&config,state.clone()),cpal::SampleFormat::U16=>stream::<u16>(&device,&config,state.clone()),_=>return Err("Unsupported audio sample format".into())}?;
                    stream.play().map_err(|e|e.to_string())?;Ok((state,stream))
                })();
                match result{Ok((state,stream))=>{if tx.send(Ok(state)).is_ok(){let _=wait.recv();}drop(stream);},Err(error)=>{let _=tx.send(Err(error));}}
            });
            let state=rx.recv().map_err(|e|e.to_string())??;*self.audio.borrow_mut()=Some(Audio{state,_stop:stop});
        }
        Ok(self.audio.borrow().as_ref().unwrap().state.clone())
    }
    pub fn levels(&self)->[f32;7]{
        self.audio.borrow().as_ref().map(|a|{let mut s=a.state.lock().unwrap();let active=s.running&&s.engine.dsp_active();[if active{1.}else{0.},if s.muted{1.}else{0.},s.levels[0],s.levels[1],s.levels[2],s.levels[3],s.volume]}).unwrap_or([0.,if self.output_muted.get(){1.}else{0.},-100.,-100.,-100.,-100.,self.output_volume.get()])
    }
    pub fn mute(&self,value:bool){self.output_muted.set(value);if let Some(a)=self.audio.borrow().as_ref(){a.state.lock().unwrap().muted=value;}}
    pub fn volume(&self,value:f32){let value=if value.is_finite(){value.clamp(0.,1.)}else{0.};self.output_volume.set(value);if let Some(a)=self.audio.borrow().as_ref(){a.state.lock().unwrap().volume=value;}}
    pub fn example_id(&self)->Option<String>{self.example.borrow().as_ref().map(|e|e.id.clone())}
    pub fn stop(&self){if let Some(a)=self.audio.borrow().as_ref(){let mut s=a.state.lock().unwrap();s.running=false;s.levels=[-100.;4];}self.event("event","DSP off");self.event("meters-reset","");}
    fn play_example(&self,doc:LiveDocument)->Result<(),String>{
        let state=self.audio()?;let mut state=state.lock().unwrap();state.engine.editor_load(doc.clone(),&self.directory.borrow())?;if let Some(capture)=state.capture.as_mut(){capture.reset();}
        state.engine.editor_output_level(0.55);
        if let Some(example)=self.example.borrow().as_ref(){for startup in &example.startup{
            let matches:Vec<_>=doc.nodes.iter().filter(|n|n.parent==0&&n.kind==startup.kind&&(n.text==startup.text||n.text.starts_with(&format!("{} ",startup.text)))).collect();
            for n in matches.iter().take(if startup.all{usize::MAX}else{1}){state.engine.message(&format!("__gpui_in_{}",n.id),&startup.selector,&startup.values)?;}
        }}state.engine.set_dsp(true)?;state.running=true;self.event("engine-loaded","");self.event("event","DSP on");Ok(())
    }
}
impl EditorHost for NativeHost{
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
    fn dispatch(&self,command:&str,argument:&str)->Result<(),String>{
        match command{
            "help-audition-begin"=>{let value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;let audio=self.audio()?;let mut state=audio.lock().unwrap();state.capture=Some(crate::help_audition::Audio::new(state.rate,value["seconds"].as_u64().unwrap_or(15)));}
            "help-audition-save"=>{let mut report:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;
                let (audio,prints)=self.audio.borrow().as_ref().map(|a|{let mut state=a.state.lock().unwrap();(state.capture.take(),state.engine.take_prints())}).unwrap_or_default();
                let mut console=crate::help_audition::Console{lines:serde_json::from_value(report["console"].clone()).unwrap_or_default(),messages:report["console_message_count"].as_u64().unwrap_or(0) as usize,errors:report["console_error_count"].as_u64().unwrap_or(0) as usize,dropped:report["console_dropped"].as_u64().unwrap_or(0) as usize};console.push(&prints);report.as_object_mut().unwrap().extend(console.value().as_object().unwrap().clone());
                let result=crate::help_audition::save_result(&crate::help_audition::result_directory(&self.storage),report,audio)?;self.help_results.borrow_mut().push(result);}

            "test-assets"=>{let bundle:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;let bytes:Vec<u8>=serde_json::from_value(bundle["bytes"].clone()).map_err(|e|e.to_string())?;self.mount(&bundle["manifest"].to_string(),&bytes)?;}
            "resume"=>{let state=self.audio()?;{let mut state=state.lock().unwrap();state.engine.set_dsp(true)?;state.running=true;}self.event("event","DSP on");}
            "start"=>{let doc=serde_json::from_str(argument).map_err(|e|e.to_string())?;let state=self.audio()?;let mut state=state.lock().unwrap();state.engine.editor_sync(doc,&self.directory.borrow())?;state.engine.set_dsp(true)?;state.running=true;self.event("event","DSP on");}
            "sync"=>{if self.loading.get(){return Ok(());}let doc=serde_json::from_str(argument).map_err(|e|e.to_string())?;if let Some(a)=self.audio.borrow().as_ref(){a.state.lock().unwrap().engine.editor_sync(doc,&self.directory.borrow())?;}}
            "stop"=>self.stop(),
            "directory"=>{self.loading.set(false);*self.directory.borrow_mut()=PathBuf::from(argument);*self.example.borrow_mut()=None;}
            "view-refresh"=>{let id=argument.parse().map_err(|_|"Invalid runtime view ID")?;let state=self.audio()?;let view=state.lock().unwrap().engine.editor_view(id)?;self.event("view-update",view);}
            "canvas-focus"=>{let value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;if let Some(a)=self.audio.borrow().as_ref(){a.state.lock().unwrap().engine.editor_focus(value["id"].as_u64().unwrap_or(0) as u32,value["active"].as_bool().unwrap_or(false));}}
            "canvas-state"=>{let v:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;if let Some(a)=self.audio.borrow().as_ref(){let bounds=std::array::from_fn(|i|v["bounds"][i].as_f64().unwrap_or(0.) as f32);a.state.lock().unwrap().engine.editor_canvas_state(v["id"].as_u64().unwrap_or(0) as u32,v["active"].as_bool().unwrap_or(false),v["visible"].as_bool().unwrap_or(false),v["editing"].as_bool().unwrap_or(false),bounds);}}
            "canvas-mouse"=>{let v:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;if let Some(a)=self.audio.borrow().as_ref(){let pair=|key:&str|std::array::from_fn(|i|v[key][i].as_f64().unwrap_or(0.) as f32);a.state.lock().unwrap().engine.editor_canvas_mouse(v["id"].as_u64().unwrap_or(0) as u32,v["phase"].as_i64().unwrap_or(1) as i32,pair("position"),pair("screen"),pair("delta"));}}
            "view-adopt"=>{}
            "view"=>{let id=argument.parse().map_err(|_|"Invalid runtime view ID")?;let state=self.audio()?;let view=state.lock().unwrap().engine.editor_view(id)?;self.event("view-feedback",view);}
            "message"=>{let m:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;let state=self.audio()?;state.lock().unwrap().engine.message(m["receiver"].as_str().ok_or("Missing receiver")?,m["selector"].as_str().ok_or("Missing selector")?,m["values"].as_array().map(Vec::as_slice).unwrap_or(&[]))?;}
            "example"=>{
                self.stop();let example=self.examples.borrow().iter().find(|e|e.id==argument).cloned().ok_or("Unknown Pd example")?;
                #[cfg(not(feature="help-none"))]
                if !self.storage.join("pd").join(&example.path).is_file(){
                    let help=crate::help_assets::load_for(&example)?;self.mount(&help.manifest.to_string(),&help.bytes)?;
                }
                let path=self.storage.join("pd").join(&example.path);let bytes=std::fs::read(&path).map_err(|e|e.to_string())?;let source=crate::model::decode_source(&bytes).into_owned();
                #[cfg(not(feature="help-none"))]
                if self.help_enabled&&crate::companions::needs_else_audio(&source,|name|path.parent().unwrap().join(name).is_file()||self.storage.join("pd/extensions/else/Documentation/Extra-files/audio").join(name).is_file()){
                    let help=crate::help_assets::load_library("else")?;self.mount(&help.manifest.to_string(),&help.bytes)?;
                }
                *self.directory.borrow_mut()=path.parent().unwrap().to_owned();*self.example.borrow_mut()=Some(example.clone());
                self.loading.set(true);
                self.event("load",source);self.event("sample-info",serde_json::json!({"id":example.id,"name":path.file_name().unwrap().to_string_lossy(),"description":example.description}).to_string());
                self.event("native-play-example","");
            }
            "play-example"=>self.event("native-play-example",""),
            "example-document"=>{self.loading.set(false);self.play_example(serde_json::from_str(argument).map_err(|e|e.to_string())?)?;}
            "open"|"save"=>{if self.pending.borrow().is_some(){return Err("A document picker is already open".into());}let dialog=self.dialog.as_ref().ok_or("Native document picker is unavailable")?;*self.pending.borrow_mut()=Some(dialog(command,argument)?);}
            _=>return Err(format!("Unsupported native editor command: {command}")),
        }Ok(())
    }
    fn poll(&self)->Vec<(String,String)>{
        let path=self.pending.borrow().clone();if let Some(path)=path{if let Ok(data)=std::fs::read_to_string(&path){*self.pending.borrow_mut()=None;let _=std::fs::remove_file(&path);
            match serde_json::from_str::<serde_json::Value>(&data){Ok(value)=>{
                if let Some(source)=value["source"].as_str(){self.stop();if let Some(directory)=value["directory"].as_str(){let _=self.dispatch("directory",directory);}self.event("load",source);self.event("document-name",value["name"].as_str().unwrap_or("patch.pd"));}
                if value["saved"]==true{self.event("native-saved",value["name"].as_str().unwrap_or("patch.pd"));}
                if let Some(error)=value["error"].as_str(){self.event("event",error);}
            },Err(error)=>self.event("event",format!("Document picker: {error}"))}
        }}
        if let Some(a)=self.audio.borrow().as_ref(){let mut state=a.state.lock().unwrap();let dsp=state.running&&state.engine.dsp_active();if self.reported_dsp.replace(Some(dsp))!=Some(dsp){self.event("event",if dsp{"DSP on"}else{"DSP off"});}match state.engine.editor_gops(){Ok(Some(views))=>self.event("gop-feedback",views),Err(error)=>self.event("event",error),_=>{}}let feedback=state.engine.editor_feedback();if !feedback.is_empty(){self.event("meter-feedback",serde_json::to_string(&feedback).unwrap());}for array in state.engine.editor_arrays(){self.event("array-feedback",serde_json::to_string(&array).unwrap());}let prints=state.engine.take_prints();for line in prints.lines(){if let Some(name)=line.strip_prefix("__GPUI_JS__:"){self.event("run-patch-script",name);}else{self.event("event",line);}}if let Some(error)=state.error.take(){self.event("event",format!("Audio output: {error}"));}}
        self.events.take()
    }
}
fn stream<T:cpal::SizedSample+cpal::FromSample<f32>>(device:&cpal::Device,config:&cpal::StreamConfig,state:Arc<Mutex<State>>)->Result<cpal::Stream,String>{
    let error_state=state.clone();let channels=config.channels as usize;
    device.build_output_stream(*config,move|output:&mut[T],_|{
        let mut state=state.lock().unwrap();for frame in output.chunks_mut(channels){
            let sample=if state.running{state.engine.next_stereo()}else{[0.;2]};if state.running{if let Some(capture)=state.capture.as_mut(){capture.push(sample);}}let gain=if state.muted{0.}else{state.volume};
            let sample=[sample[0]*gain,sample[1]*gain];for(i,value)in frame.iter_mut().enumerate(){*value=T::from_sample(sample[i.min(1)].clamp(-1.,1.));}
            for i in 0..2{state.sum[i]+=(sample[i] as f64).powi(2);state.peak[i]=state.peak[i].max(sample[i].abs());}state.frames+=1;
            if state.frames>=state.rate/30{for i in 0..2{state.levels[i]=db((state.sum[i]/state.frames as f64).sqrt() as f32);state.levels[i+2]=db(state.peak[i]);}state.sum=[0.;2];state.peak=[0.;2];state.frames=0;}
        }
    },move|error|{if error.kind()!=cpal::ErrorKind::Xrun{let mut s=error_state.lock().unwrap();s.running=false;s.error=Some(error.to_string());}},None).map_err(|e|e.to_string())
}
fn db(value:f32)->f32{if value>0.00001{20.*value.log10()}else{-100.}}
#[cfg(test)]
mod tests{
    use super::*;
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
    #[test]
    fn all_upstream_examples_generate_native_audio(){
        let storage=std::env::temp_dir().join(format!("pd-upstream-test-{}",std::process::id()));
        let host=NativeHost::new(storage.clone()).unwrap();let mut failures=vec![];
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
                if let Some(source)=data{let _=editor.host_bridge.dispatch("stop","");let _=editor.host_bridge.dispatch("directory",&path.parent().unwrap().to_string_lossy());let _=editor.command("load",&source,cx);}
                if !save||!editor.has_runtime_view(){editor.document_name=path.file_name().unwrap().to_string_lossy().into_owned();}editor.dirty=false;editor.logs.push(format!("{} {}",if save{"Saved"}else{"Opened"},path.display()));cx.notify();
            },Err(error)=>{editor.logs.push(error.to_string());cx.notify();}});
        }}).detach();
    }
}
