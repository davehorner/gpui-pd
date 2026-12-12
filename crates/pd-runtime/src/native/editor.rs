use super::*;
use crate::live::LiveDocument;
type Feedback=std::collections::HashMap<usize,std::collections::BTreeMap<String,f32>>;
static FEEDBACK:OnceLock<Mutex<Feedback>>=OnceLock::new();
static PRINTS:OnceLock<Mutex<std::collections::HashMap<usize,String>>>=OnceLock::new();
pub(super) unsafe extern "C" fn capture_print(text:*const std::ffi::c_char){
    let text=unsafe{std::ffi::CStr::from_ptr(text)}.to_string_lossy();let instance=unsafe{ffi::libpd_this_instance()} as usize;
    let mut prints=PRINTS.get_or_init(Default::default).lock().unwrap();let output=prints.entry(instance).or_default();if output.len()+text.len()<=32768{output.push_str(&text);}
}
unsafe extern "C" fn feedback(receiver:*const std::ffi::c_char,value:f32){
    if !value.is_finite(){return;}
    let receiver=unsafe{std::ffi::CStr::from_ptr(receiver)}.to_string_lossy();
    if let Some(key)=receiver.strip_prefix("__gpui_out_"){
        let instance=unsafe{ffi::libpd_this_instance()} as usize;
        FEEDBACK.get_or_init(Default::default).lock().unwrap().entry(instance).or_default().insert(key.into(),value);
    }
}
impl Engine {
    pub fn take_prints(&mut self)->String{PRINTS.get_or_init(Default::default).lock().unwrap().remove(&(self.instance.as_ptr() as usize)).unwrap_or_default()}
    pub fn editor_output_level(&mut self,level:f32){let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());unsafe{ffi::libpd_set_instance(self.instance.as_ptr());ffi::gpui_pd_output_level(self.patch.as_ptr(),level.clamp(0.,1.));ffi::libpd_set_instance(ffi::libpd_main_instance());}}
    pub fn search_path(&mut self,path:&std::path::Path)->Result<(),String>{
        let path=c(path.to_str().ok_or("Invalid Pd search path")?)?;let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());unsafe{ffi::libpd_set_instance(self.instance.as_ptr());ffi::libpd_add_to_search_path(path.as_ptr());ffi::libpd_set_instance(ffi::libpd_main_instance());}Ok(())
    }
    pub(super) fn editor_cleanup(&mut self){
        // Called by Drop while holding the Pd lock with this instance selected.
        for binding in self.bindings.drain(..){unsafe{ffi::libpd_unbind(binding);}}
        FEEDBACK.get_or_init(Default::default).lock().unwrap().remove(&(self.instance.as_ptr() as usize));
        PRINTS.get_or_init(Default::default).lock().unwrap().remove(&(self.instance.as_ptr() as usize));
    }
    pub fn editor_feedback(&mut self)->Vec<(String,f32)>{FEEDBACK.get_or_init(Default::default).lock().unwrap().remove(&(self.instance.as_ptr() as usize)).unwrap_or_default().into_iter().collect()}
    /// Snapshot live Pd arrays for the host's editor plots.
    pub fn editor_arrays(&mut self)->Vec<(String,Vec<f32>)> {
        let Some(doc)=self.document.as_ref() else{return vec![]};
        let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        let mut arrays=Vec::new();
        unsafe {
            ffi::libpd_set_instance(self.instance.as_ptr());
            ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());
            for node in doc.nodes.iter().filter(|n|n.kind=="array") {
                let count=ffi::gpui_pd_array_size(node.id);
                if (1..=1_000_000).contains(&count) {
                    let mut data=vec![0.;count as usize];
                    if ffi::gpui_pd_array_read(node.id,data.as_mut_ptr(),count)==0 {
                        arrays.push((node.id.to_string(),data));
                    }
                }
            }
            ffi::libpd_set_instance(ffi::libpd_main_instance());
        }
        arrays
    }
    /// Load an editor document and attach its stable-ID widget inputs.
    pub fn editor_load(&mut self,doc:LiveDocument,directory:&std::path::Path)->Result<(),String>{
        if !self.editor.is_null(){let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());unsafe{ffi::libpd_set_instance(self.instance.as_ptr());ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());ffi::gpui_pd_editor_reset();ffi::libpd_set_instance(ffi::libpd_main_instance());}}
        // Keep the working copy beside imported abstractions, never overwrite
        // the user's original patch while starting DSP.
        let path=self.directory.join("editor.pd");
        std::fs::write(&path,&doc.source).map_err(|e|e.to_string())?;
        {let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());unsafe{ffi::libpd_set_instance(self.instance.as_ptr());ffi::libpd_add_to_search_path(c(directory.to_str().ok_or("Invalid patch directory")?)?.as_ptr());ffi::libpd_set_instance(ffi::libpd_main_instance());}}
        // Open an empty safety canvas, then close the old document before
        // evaluating loadbang in its replacement. Global arrays/receivers in
        // two copies of an upstream patch would otherwise resolve to the old
        // copy (notably soundfiler's table17 in the looping sampler).
        let empty=self.directory.join("editor-empty.pd");std::fs::write(&empty,"#N canvas 0 0 100 100 12;\n").map_err(|e|e.to_string())?;
        {
            let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());unsafe{
                ffi::libpd_set_instance(self.instance.as_ptr());
                let directory=c(self.directory.to_str().ok_or("Invalid editor directory")?)?;
                let safety=NonNull::new(ffi::libpd_openfile(c"editor-empty.pd".as_ptr(),directory.as_ptr())).ok_or("Cannot create editor safety canvas")?;
                ffi::libpd_closefile(self.patch.as_ptr());self.patch=safety;
                let next=NonNull::new(ffi::libpd_openfile(c"editor.pd".as_ptr(),directory.as_ptr()));
                if let Some(next)=next{ffi::libpd_closefile(safety.as_ptr());self.patch=next;}
                self.samples.fill(0.);self.cursor=64;
                ffi::libpd_set_instance(ffi::libpd_main_instance());
                if next.is_none(){self.document=None;return Err("Pd could not open the editor document".into());}
            }
        }
        let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        unsafe{
            ffi::libpd_set_instance(self.instance.as_ptr());
            for binding in self.bindings.drain(..){ffi::libpd_unbind(binding);}
            ffi::libpd_set_floathook(Some(feedback));
            if self.editor.is_null(){self.editor=ffi::gpui_pd_context_new();}
            if self.editor.is_null(){ffi::libpd_set_instance(ffi::libpd_main_instance());return Err("Cannot allocate editor state".into());}
            ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());
            ffi::gpui_pd_begin();
            let result:Result<(),String>=(||{for n in &doc.nodes{check(ffi::gpui_pd_register(n.id,n.parent,n.index as i32))?;}for n in &doc.nodes{check(ffi::gpui_pd_bridge(n.id,n.flags as i32))?;}Ok(())})();
            ffi::gpui_pd_end();ffi::libpd_set_instance(ffi::libpd_main_instance());result?;
        }
        drop(_guard);self.bind_feedback(&doc)?;
        self.document=Some(doc);Ok(())
    }
    /// Incrementally update objects and connections without restarting DSP.
    pub fn editor_sync(&mut self,doc:LiveDocument,directory:&std::path::Path)->Result<(),String>{
        if doc.replace_document||self.document.is_none(){return self.editor_load(doc,directory);}
        let old=self.document.as_ref().unwrap();
        let replaced:std::collections::HashSet<_>=doc.nodes.iter().filter(|n|old.nodes.iter().any(|p|p.id==n.id&&(p.kind!=n.kind||p.text!=n.text||p.parent!=n.parent))).map(|n|n.id).collect();
        // Replacing a canvas also replaces all its descendant objects.
        let mut removed=replaced;
        for n in &old.nodes{if removed.contains(&n.parent)||!doc.nodes.iter().any(|p|p.id==n.id){removed.insert(n.id);}}
        let created:Vec<_>=doc.nodes.iter().filter(|n|removed.contains(&n.id)||!old.nodes.iter().any(|p|p.id==n.id)).collect();
        let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        unsafe{
            ffi::libpd_set_instance(self.instance.as_ptr());ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());ffi::gpui_pd_begin();
            let result:Result<(),String>=(||{
                // Reconnect all fanouts in saved order, preserving Pd message order.
                for w in &old.wires{check(ffi::gpui_pd_wire(w.from,w.outlet as i32,w.to,w.inlet as i32,0))?;}
                for n in old.nodes.iter().rev().filter(|n|removed.contains(&n.id)){check(ffi::gpui_pd_remove(n.id))?;}
                for n in created{check(ffi::gpui_pd_create(n.id,n.parent,c(&n.fragment)?.as_ptr()))?;check(ffi::gpui_pd_bridge(n.id,n.flags as i32))?;}
                for n in &doc.nodes{check(ffi::gpui_pd_move(n.id,n.x as i32,n.y as i32))?;}
                for w in &doc.wires{check(ffi::gpui_pd_wire(w.from,w.outlet as i32,w.to,w.inlet as i32,1))?;}Ok(())
            })();
            ffi::gpui_pd_end();ffi::libpd_set_instance(ffi::libpd_main_instance());result?;
        }
        drop(_guard);self.bind_feedback(&doc)?;self.document=Some(doc);Ok(())
    }
    fn bind_feedback(&mut self,doc:&LiveDocument)->Result<(),String>{
        let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());unsafe{
            ffi::libpd_set_instance(self.instance.as_ptr());for binding in self.bindings.drain(..){ffi::libpd_unbind(binding);}
            for n in &doc.nodes{if n.flags&5!=0{let name=c(&format!("__gpui_out_{}",n.id))?;self.bindings.push(ffi::libpd_bind(name.as_ptr()));}if n.flags&4!=0{let name=c(&format!("__gpui_out_{}_peak",n.id))?;self.bindings.push(ffi::libpd_bind(name.as_ptr()));}}
            ffi::libpd_set_instance(ffi::libpd_main_instance());
        }Ok(())
    }
    pub fn message(&mut self,receiver:&str,selector:&str,values:&[serde_json::Value])->Result<(),String>{
        let receiver=c(receiver)?;let selector=c(selector)?;
        let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        let result=unsafe{ffi::libpd_set_instance(self.instance.as_ptr());ffi::libpd_start_message(values.len() as i32);for value in values{if let Some(number)=value.as_f64(){ffi::libpd_add_float(number as f32);}else{ffi::libpd_add_symbol(c(value.as_str().ok_or("Invalid Pd message atom")?)?.as_ptr());}}let result=ffi::libpd_finish_message(receiver.as_ptr(),selector.as_ptr());ffi::libpd_set_instance(ffi::libpd_main_instance());result};
        check(result)
    }
}
fn check(result:i32)->Result<(),String>{if result<0{Err(format!("Pd editor operation failed ({result})"))}else{Ok(())}}
#[cfg(test)]
mod tests{
    use super::*;
    fn document(source:&str)->LiveDocument{let mut patch=crate::model::Patch::parse(source).unwrap();let mut id=1;patch.ensure_ids(&mut id);LiveDocument::new(&patch,false,false)}
    #[test]
    fn editor_demo_trigger_cycles_waveforms_and_gain_gate_control_audio() {
        let mut engine = Engine::new(48000).unwrap();
        engine.editor_load(document(include_str!("../../patches/editor-demo.pd")), &std::env::temp_dir()).unwrap();
        let energy = |engine: &mut Engine| -> f32 {
            (0..4096).map(|_| { let sample = engine.next_stereo(); assert_eq!(sample[0], sample[1]); sample[0] * sample[0] }).sum::<f32>() / 4096.
        };
        assert!(energy(&mut engine) > 0.);
        engine.message("__gpui_in_4", "float", &[serde_json::json!(1)]).unwrap();
        let sine = energy(&mut engine);
        assert!(sine > 0.00005 && sine < 0.0002, "{sine}");
        let initial=engine.editor_arrays();
        assert_eq!(initial.len(),1);
        assert_eq!(initial[0].1.len(),256);
        for expected in [1., 2., 3., 4., 0.] {
            engine.message("__gpui_in_3", "bang", &[]).unwrap();
            assert!(energy(&mut engine) > 0.);
            let arrays=engine.editor_arrays();
            assert!(arrays[0].1.iter().all(|v|v.is_finite()));
            assert!(arrays[0].1.iter().any(|v|v.abs()>0.5));
            if expected==1. {assert_ne!(arrays[0].1,initial[0].1);}
            assert!(engine.editor_feedback().iter().any(|(id, value)| id == "7" && *value == expected));
        }
        engine.message("__gpui_in_6", "float", &[serde_json::json!(0.25)]).unwrap();
        let quiet = energy(&mut engine);
        assert!((quiet / sine - 0.25).abs() < 0.02);
        engine.message("__gpui_in_4", "float", &[serde_json::json!(0)]).unwrap();
        assert_eq!(energy(&mut engine), 0.);
    }
    #[test]
    fn native_editor_audio_widgets_live_replacement_and_isolation(){
        let source="#N canvas 0 0 400 300 12;\n#X obj 20 20 sig~ 0.25;\n#X obj 20 80 dac~;\n#X connect 0 0 1 0;\n#X connect 0 0 1 1;\n";
        let mut a=Engine::new(48000).unwrap();let mut b=Engine::new(48000).unwrap();
        a.editor_load(document(source),&std::env::temp_dir()).unwrap();
        b.editor_load(document(&source.replace("0.25","0.5")),&std::env::temp_dir()).unwrap();
        for _ in 0..256{assert_eq!(a.next_stereo(),[0.25;2]);assert_eq!(b.next_stereo(),[0.5;2]);}
        a.editor_sync(document(&source.replace("0.25","0.125")),&std::env::temp_dir()).unwrap();
        for _ in 0..256{assert_eq!(a.next_stereo(),[0.125;2]);assert_eq!(b.next_stereo(),[0.5;2]);}
        let controls="#N canvas 0 0 400 300 12;\n#X floatatom 20 20 5 0 0 0 - - - 0;\n#X obj 20 60 sig~;\n#X obj 20 100 dac~;\n#X connect 0 0 1 0;\n#X connect 1 0 2 0;\n#X connect 1 0 2 1;\n";
        a.editor_load(document(controls),&std::env::temp_dir()).unwrap();
        a.message("__gpui_in_1","float",&[serde_json::json!(0.375)]).unwrap();
        for _ in 0..256{assert_eq!(a.next_stereo(),[0.375;2]);}
        assert!(a.editor_feedback().iter().any(|(key,value)|key=="1"&&*value==0.375));
    }
}
