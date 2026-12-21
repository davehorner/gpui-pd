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
unsafe extern "C" fn bang_feedback(receiver:*const std::ffi::c_char){unsafe{feedback(receiver,1.);}}
impl Engine {
    /// Report the visible canvas and actual host-window activation to GUI objects.
    pub fn editor_focus(&mut self,id:u32,active:bool){
        if self.editor.is_null(){return;}
        let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());unsafe{
            ffi::libpd_set_instance(self.instance.as_ptr());ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());
            ffi::gpui_pd_canvas_focus(id,active as i32);ffi::libpd_set_instance(ffi::libpd_main_instance());
        }
    }

    /// Actual embedded viewport state for canvas observers.
    pub fn editor_canvas_state(&mut self,id:u32,active:bool,visible:bool,editing:bool,bounds:[f32;4]){
        if self.editor.is_null()||!bounds.iter().all(|v|v.is_finite()){return;}
        let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());unsafe{ffi::libpd_set_instance(self.instance.as_ptr());ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());ffi::gpui_pd_canvas_state(id,active as i32,visible as i32,editing as i32,bounds[0],bounds[1],bounds[2],bounds[3]);ffi::libpd_set_instance(ffi::libpd_main_instance());}
    }
    /// Pointer phases: down, motion, up/cancel, wheel. Coordinates are Pd units.
    pub fn editor_canvas_mouse(&mut self,id:u32,phase:i32,position:[f32;2],screen:[f32;2],delta:[f32;2]){
        if self.editor.is_null()||!position.iter().chain(screen.iter()).chain(delta.iter()).all(|v|v.is_finite()){return;}
        let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());unsafe{ffi::libpd_set_instance(self.instance.as_ptr());ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());ffi::gpui_pd_canvas_mouse(id,phase,position[0],position[1],1,screen[0],screen[1],delta[0],delta[1]);ffi::libpd_set_instance(ffi::libpd_main_instance());}
    }

    /// Actual Pd DSP state, including changes made by a patch's own controls.
    pub fn dsp_active(&mut self)->bool{
        let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());unsafe{ffi::libpd_set_instance(self.instance.as_ptr());let active=ffi::pd_getdspstate()!=0;ffi::libpd_set_instance(ffi::libpd_main_instance());active}
    }
    pub fn set_dsp(&mut self,active:bool)->Result<(),String>{self.send_message("pd","dsp",&[crate::Atom::Float(if active{1.}else{0.})])}
    pub fn take_prints(&mut self)->String{PRINTS.get_or_init(Default::default).lock().unwrap().remove(&(self.instance.as_ptr() as usize)).unwrap_or_default()}
    pub fn editor_output_level(&mut self,level:f32){let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());unsafe{ffi::libpd_set_instance(self.instance.as_ptr());ffi::gpui_pd_output_level(self.patch.as_ptr(),level.clamp(0.,1.));if !self.editor.is_null(){ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());ffi::gpui_pd_gop_values();}ffi::libpd_set_instance(ffi::libpd_main_instance());}}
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
            for id in doc.nodes.iter().filter(|n|n.flags&82!=0).map(|n|n.id).chain(self.runtime_arrays.iter().copied()).collect::<std::collections::BTreeSet<_>>() {
                let count=ffi::gpui_pd_array_size(id);
                if (1..=1_000_000).contains(&count) {
                    let mut data=vec![0.;count as usize];
                    if ffi::gpui_pd_array_read(id,data.as_mut_ptr(),count)==0 {
                        arrays.push((id.to_string(),data));
                    }
                }
            }
            ffi::libpd_set_instance(ffi::libpd_main_instance());
        }
        arrays
    }
    pub fn editor_gops(&mut self)->Result<Option<String>,String>{
        if self.editor.is_null(){return Ok(None);}
        let force=self.gops_dirty;
        let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        let source=unsafe {
            ffi::libpd_set_instance(self.instance.as_ptr());
            ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());
            let source=std::ffi::CStr::from_ptr(ffi::gpui_pd_gop_snapshot()).to_string_lossy().into_owned();
            let parsed:serde_json::Value=serde_json::from_str(&source).map_err(|e|e.to_string())?;
            for view in parsed.as_array().ok_or("Invalid GOP views")? {
                for control in view["controls"].as_array().ok_or("Invalid GOP controls")? {
                    if let Some(id)=control["id"].as_u64().filter(|id|*id>0 && control["flags"].as_u64().unwrap_or(0)!=0){
                        if control["flags"].as_u64().unwrap_or(0)&82!=0{self.runtime_arrays.push(id as u32);}
                        let name=c(&format!("__gpui_out_{id}"))?;if ffi::libpd_exists(name.as_ptr())==0{self.bindings.push(ffi::libpd_bind(name.as_ptr()));}
                        if control["flags"].as_u64().unwrap_or(0)&4!=0 {let peak=c(&format!("__gpui_out_{id}_peak"))?;if ffi::libpd_exists(peak.as_ptr())==0{self.bindings.push(ffi::libpd_bind(peak.as_ptr()));}}
                    }
                }
            }
            ffi::gpui_pd_gop_values();
            ffi::libpd_set_instance(ffi::libpd_main_instance());source
        };
        self.runtime_arrays.sort_unstable();self.runtime_arrays.dedup();self.gops_dirty=false;
        if !force && self.gops_snapshot==source{return Ok(None);}
        self.gops_snapshot=source.clone();Ok(Some(source))
    }
    pub fn editor_view(&mut self,id:u32)->Result<String,String>{
        let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        unsafe{ffi::libpd_set_instance(self.instance.as_ptr());ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());
            let source=std::ffi::CStr::from_ptr(ffi::gpui_pd_view_snapshot(id)).to_string_lossy().into_owned();
            let parsed=crate::gop::RuntimeView::parse(&source);
            if let Ok(view)=&parsed{for control in view.nodes.iter().chain(view.gops.iter().flat_map(|v|v.controls.iter())){
                if control.flags&18!=0{self.runtime_arrays.push(control.id);}
                if control.flags&13!=0{let name=c(&format!("__gpui_out_{}",control.id))?;if ffi::libpd_exists(name.as_ptr())==0{self.bindings.push(ffi::libpd_bind(name.as_ptr()));}}
                if control.flags&4!=0{let name=c(&format!("__gpui_out_{}_peak",control.id))?;if ffi::libpd_exists(name.as_ptr())==0{self.bindings.push(ffi::libpd_bind(name.as_ptr()));}}
            }ffi::gpui_pd_gop_values();}
            ffi::libpd_set_instance(ffi::libpd_main_instance());let view=parsed?;self.views.insert(id,LiveDocument::scoped(&view.patch(),id,false));self.runtime_arrays.sort_unstable();self.runtime_arrays.dedup();Ok(source)
        }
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
            ffi::libpd_set_floathook(Some(feedback));ffi::libpd_set_banghook(Some(bang_feedback));
            if self.editor.is_null(){self.editor=ffi::gpui_pd_context_new();}
            if self.editor.is_null(){ffi::libpd_set_instance(ffi::libpd_main_instance());return Err("Cannot allocate editor state".into());}
            ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());
            ffi::gpui_pd_begin();
            let result:Result<(),String>=(||{for n in &doc.nodes{check(ffi::gpui_pd_register(n.id,n.parent,n.index as i32)).map_err(|error|format!("{error}: register {} {} (index {}, parent {})",n.kind,n.text,n.index,n.parent))?;}for n in &doc.nodes{check(ffi::gpui_pd_bridge(n.id,n.flags as i32))?;}Ok(())})();
            ffi::gpui_pd_end();ffi::libpd_set_instance(ffi::libpd_main_instance());result?;
        }
        drop(_guard);self.bind_feedback(&doc)?;
        self.document=Some(doc);self.gops_dirty=true;Ok(())
    }
    /// Incrementally update objects and connections without restarting DSP.
    pub fn editor_sync(&mut self,doc:LiveDocument,directory:&std::path::Path)->Result<(),String>{
        if doc.scope!=0{let scope=doc.scope;let old=self.views.remove(&scope).ok_or("Open the abstraction before editing it")?;let root=self.document.replace(old);let result=self.editor_sync_inner(doc);let updated=self.document.take();self.document=root;if let Some(updated)=updated{self.views.insert(scope,updated);}return result;}
        self.views.clear();
        if doc.replace_document||self.document.is_none(){return self.editor_load(doc,directory);}
        self.editor_sync_inner(doc)
    }
    fn editor_sync_inner(&mut self,doc:LiveDocument)->Result<(),String>{
        let old=self.document.as_ref().unwrap();
        let replaced:std::collections::HashSet<_>=doc.nodes.iter().filter(|n|old.nodes.iter().any(|p|p.id==n.id&&(p.kind!=n.kind||p.creation_signature()!=n.creation_signature()||p.parent!=n.parent))).map(|n|n.id).collect();
        // Replacing a canvas also replaces all its descendant objects.
        let mut removed=replaced;
        for n in &old.nodes{if removed.contains(&n.parent)||!doc.nodes.iter().any(|p|p.id==n.id){removed.insert(n.id);}}
        let created:Vec<_>=doc.nodes.iter().filter(|n|removed.contains(&n.id)||!old.nodes.iter().any(|p|p.id==n.id)).collect();
        let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        unsafe{
            ffi::libpd_set_instance(self.instance.as_ptr());ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());if doc.scope==0{ffi::gpui_pd_gop_reset();}ffi::gpui_pd_begin();
            let result:Result<(),String>=(||{
                // Reconnect all fanouts in saved order, preserving Pd message order.
                for w in &old.wires{check(ffi::gpui_pd_wire(w.from,w.outlet as i32,w.to,w.inlet as i32,0))?;}
                for n in old.nodes.iter().rev().filter(|n|removed.contains(&n.id)){check(ffi::gpui_pd_remove(n.id))?;}
                for n in created{check(ffi::gpui_pd_create(n.id,n.parent,c(&n.fragment)?.as_ptr()))?;check(ffi::gpui_pd_bridge(n.id,n.flags as i32))?;}
                for n in &doc.nodes{check(ffi::gpui_pd_move(n.id,n.x as i32,n.y as i32))?;}
                for canvas in &doc.canvases{if !old.canvases.iter().any(|c|c.id==canvas.id&&c.extra==canvas.extra){for record in &canvas.extra{if let Some(coords)=record.strip_prefix("#X coords "){check(ffi::gpui_pd_canvas_message(canvas.id,c"coords".as_ptr(),c(coords)?.as_ptr()))?;}}}}
                for w in &doc.wires{check(ffi::gpui_pd_wire(w.from,w.outlet as i32,w.to,w.inlet as i32,1))?;}
                if doc.restore_arrays{for node in doc.nodes.iter().filter(|n|n.flags&18!=0){if let Some(data)=&node.data{let count=(data.len() as i32).min(ffi::gpui_pd_array_size(node.id));if count>0{check(ffi::gpui_pd_array_write(node.id,data.as_ptr(),count))?;}}}}Ok(())
            })();
            ffi::gpui_pd_end();ffi::libpd_set_instance(ffi::libpd_main_instance());result?;
        }
        drop(_guard);if doc.scope!=0{self.runtime_arrays.extend(doc.nodes.iter().filter(|n|n.flags&18!=0).map(|n|n.id));}self.bind_feedback(&doc)?;self.document=Some(doc);self.gops_dirty=true;Ok(())
    }
    fn bind_feedback(&mut self,doc:&LiveDocument)->Result<(),String>{
        let _guard=LOCK.lock().unwrap_or_else(|e|e.into_inner());unsafe{
            ffi::libpd_set_instance(self.instance.as_ptr());if doc.scope==0{for binding in self.bindings.drain(..){ffi::libpd_unbind(binding);}}
            for n in &doc.nodes{if n.flags&13!=0{let name=c(&format!("__gpui_out_{}",n.id))?;if ffi::libpd_exists(name.as_ptr())==0{self.bindings.push(ffi::libpd_bind(name.as_ptr()));}}if n.flags&4!=0{let name=c(&format!("__gpui_out_{}_peak",n.id))?;if ffi::libpd_exists(name.as_ptr())==0{self.bindings.push(ffi::libpd_bind(name.as_ptr()));}}}
            ffi::libpd_set_instance(ffi::libpd_main_instance());
        }Ok(())
    }
    /// Check the current patch without waiting on another libpd instance.
    pub fn try_has_receiver(&mut self, receiver: &str) -> Option<bool> {
        let receiver = c(receiver).ok()?;
        let Ok(_guard) = LOCK.try_lock() else { return None };
        unsafe {
            ffi::libpd_set_instance(self.instance.as_ptr());
            let exists = ffi::libpd_exists(receiver.as_ptr()) != 0;
            ffi::libpd_set_instance(ffi::libpd_main_instance());
            Some(exists)
        }
    }
    pub fn message(&mut self,receiver:&str,selector:&str,values:&[serde_json::Value])->Result<(),String>{
        let atoms = values.iter().map(|v| serde_json::from_value(v.clone()).map_err(|e| e.to_string()))
            .collect::<Result<Vec<crate::Atom>, _>>()?;
        self.send_message(receiver, selector, &atoms)
    }
    pub fn send_message(&mut self, receiver: &str, selector: &str, values: &[crate::Atom]) -> Result<(), String> {
        use crate::Atom;
        let receiver = c(receiver)?;
        let selector = c(selector)?;
        let symbols = values.iter().filter_map(|v| match v {
            Atom::Symbol(text) => Some(c(text)),
            Atom::Float(_) => None,
        }).collect::<Result<Vec<_>, _>>()?;
        let mut symbols = symbols.iter();
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let result = unsafe {
            ffi::libpd_set_instance(self.instance.as_ptr());
            ffi::libpd_start_message(values.len() as i32);
            for value in values {
                match value {
                    Atom::Float(n) => { ffi::libpd_add_float(*n); }
                    Atom::Symbol(_) => { ffi::libpd_add_symbol(symbols.next().unwrap().as_ptr()); }
                }
            }
            let result = ffi::libpd_finish_message(receiver.as_ptr(), selector.as_ptr());
            if !self.editor.is_null() {
                ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());
                ffi::gpui_pd_gop_values();
            }
            ffi::libpd_set_instance(ffi::libpd_main_instance());
            result
        };
        check(result)
    }
}
fn check(result:i32)->Result<(),String>{if result<0{Err(format!("Pd editor operation failed ({result})"))}else{Ok(())}}
#[cfg(test)]
mod tests{
    use super::*;
    fn document(source:&str)->LiveDocument{let mut patch=crate::model::Patch::parse(source).unwrap();let mut id=1;patch.ensure_ids(&mut id);LiveDocument::new(&patch,false,false)}
    #[test] fn raw_comment_comma_reproduces_canvas_layered_error(){
        let mut engine=Engine::new(48000).unwrap();let directory=engine.directory.clone();
        let mut p=crate::model::Patch::parse("#N canvas 0 0 400 300 12;").unwrap();p.ensure_ids(&mut 1);
        engine.editor_load(crate::live::LiveDocument::new(&p,false,true),&directory).unwrap();engine.take_prints();
        p.nodes.push(crate::model::Node{kind:"text".into(),x:20.,y:20.,text:"DATA ROCKET, layered polygon artwork".into()});p.ensure_ids(&mut 1);
        engine.editor_sync(crate::live::LiveDocument::new(&p,false,false),&directory).unwrap();
        let logs=engine.take_prints();assert!(logs.contains("canvas: no method for 'layered'"),"{logs}");
    }
    #[test] fn edited_comment_comma_does_not_send_layered_to_canvas(){
        let mut engine=Engine::new(48000).unwrap();let directory=engine.directory.clone();
        let mut p=crate::model::Patch::parse("#N canvas 0 0 400 300 12;#X text 20 20 placeholder;").unwrap();p.ensure_ids(&mut 1);
        engine.editor_load(crate::live::LiveDocument::new(&p,false,true),&directory).unwrap();engine.take_prints();
        p.set_object_text(0,"DATA ROCKET, layered polygon artwork on one scalar").unwrap();
        engine.editor_sync(crate::live::LiveDocument::new(&p,false,false),&directory).unwrap();
        let logs=engine.take_prints();assert!(!logs.contains("error:")&&!logs.contains("layered'"),"{logs}");
        assert!(p.source().contains(r"DATA ROCKET\, layered"));
    }
    #[test]
    fn upstream_comment_display_matches_pd_binbuf(){
        let mut engine=Engine::new(48000).unwrap();let directory=engine.directory.clone();
        let source=r"#N canvas 0 0 800 600 12;#X text 20 20 hello world again \, yes, f 12;#X text 20 80 first \; second;#X text 20 140 first\nsecond;#X text 20 200 literal \\\\n;#X text 20 230 literal \, f 12;";
        let doc=document(source);let patch=crate::model::Patch::parse(source).unwrap();engine.editor_load(doc,&directory).unwrap();let view=crate::gop::RuntimeView::parse(&engine.editor_view(0).unwrap()).unwrap();
        for (i,control) in view.nodes.iter().enumerate(){assert_eq!(patch.display_text(i),control.display,"comment {i}");}
    }
    #[test]
    fn structural_edits_in_live_abstraction_keep_parent_audio_and_sibling_state(){
        let mut engine=Engine::new(48000).unwrap();let directory=engine.directory.clone();
        std::fs::write(directory.join("voice.pd"),"#N canvas 0 0 300 250 12;#X obj 20 20 osc~ 220;#X obj 20 80 outlet~;
#X connect 0 0 1 0;").unwrap();
        let source="#N canvas 0 0 500 400 12;#X obj 20 20 voice;#X obj 180 20 voice;#X obj 20 200 dac~;#X connect 0 0 2 0;#X connect 1 0 2 1;";
        engine.editor_load(document(source),&directory).unwrap();
        let view=crate::gop::RuntimeView::parse(&engine.editor_view(1).unwrap()).unwrap();let mut patch=view.patch();let original=patch.clone();let oscillator=patch.ids[0];
        patch.nodes.push(crate::model::Node{kind:"obj".into(),text:"*~ 0".into(),x:20.,y:50.});let mut next=100;patch.ensure_ids(&mut next);patch.wires=vec![crate::model::Wire{from:0,to:2,outlet:0,inlet:0},crate::model::Wire{from:2,to:1,outlet:0,inlet:0}];
        engine.editor_sync(LiveDocument::scoped(&patch,1,false),&directory).unwrap();
        let mut energy=[0.;2];for _ in 0..4096{let frame=engine.next_stereo();for i in 0..2{energy[i]+=frame[i]*frame[i];}}assert!(energy[0]<0.000001&&energy[1]>100.,"{energy:?}");
        let fresh=crate::gop::RuntimeView::parse(&engine.editor_view(1).unwrap()).unwrap();assert_eq!(fresh.patch().ids[0],oscillator);assert_eq!(fresh.nodes.len(),3);
        engine.editor_sync(LiveDocument::scoped(&original,1,false),&directory).unwrap();
        let mut difference=0.;for _ in 0..4096{let frame=engine.next_stereo();difference+=(frame[0]-frame[1]).abs();}assert!(difference<0.001,"unchanged oscillator phase must survive edits and undo: {difference}");
        assert_eq!(engine.document.as_ref().unwrap().source,document(source).source);
        assert_eq!(crate::gop::RuntimeView::parse(&engine.editor_view(2).unwrap()).unwrap().nodes.len(),2);
    }
    #[test]
    fn nested_abstraction_structural_edits_preserve_arrays_and_control_ids(){
        let mut engine=Engine::new(48000).unwrap();let directory=engine.directory.clone();std::fs::write(directory.join("runtime-view.pd"),include_bytes!("../../tests/fixtures/synth/runtime-view.pd")).unwrap();engine.editor_load(document("#N canvas 0 0 500 400 12;#X obj 20 20 runtime-view;"),&directory).unwrap();
        let view=crate::gop::RuntimeView::parse(&engine.editor_view(1).unwrap()).unwrap();let mut patch=view.patch();assert_eq!(patch.children.len(),1);let array=patch.children.values().next().unwrap().ids[0];let mut next=100;
        let toggle=patch.ids[0];engine.message(&format!("__gpui_in_{toggle}"),"float",&[serde_json::json!(1)]).unwrap();let mut atoms=crate::model::atoms(&patch.nodes[0].text);atoms[13]="1".into();patch.nodes[0].text=atoms.join(" ");
        let original=patch.clone();patch.nodes.push(crate::model::Node{kind:"obj".into(),text:"tgl 20 0 empty empty new 25 10 0 12 #ffffff #000000 #000000 0 1".into(),x:20.,y:60.});patch.ensure_ids(&mut next);engine.editor_sync(LiveDocument::scoped(&patch,1,false),&directory).unwrap();engine.editor_gops().unwrap();engine.message("__gpui_in_100","float",&[serde_json::json!(1)]).unwrap();let feedback=engine.editor_feedback();assert!(feedback.iter().any(|(key,value)|key=="100"&&*value==1.));assert!(feedback.iter().any(|(key,value)|key==&toggle.to_string()&&*value==1.),"an unrelated structural edit must retain the live toggle state");
        assert!(engine.editor_arrays().iter().any(|(key,data)|key==&array.to_string()&&data.len()==8));
        engine.editor_sync(LiveDocument::scoped(&original,1,false),&directory).unwrap();
        let graph=*original.children.keys().next().unwrap();let child=crate::gop::RuntimeView::parse(&engine.editor_view(original.ids[graph]).unwrap()).unwrap();let mut child_patch=child.patch();child_patch.nodes.push(crate::model::Node{kind:"text".into(),text:"nested edit".into(),x:10.,y:90.});child_patch.ensure_ids(&mut next);engine.editor_sync(LiveDocument::scoped(&child_patch,child.owner,false),&directory).unwrap();assert_eq!(crate::gop::RuntimeView::parse(&engine.editor_view(child.owner).unwrap()).unwrap().nodes.len(),2);
        let parent=crate::gop::RuntimeView::parse(&engine.editor_view(1).unwrap()).unwrap().patch();assert_eq!(parent.children[&graph].nodes.len(),2);assert_eq!(parent.children[&graph].ids[0],array);assert!(!parent.source().contains("__gpui_"));
    }
    #[test]
    fn editor_array_restore_keeps_live_gop_undo_data(){
        let mut engine=Engine::new(48000).unwrap();let source="#N canvas 0 0 400 300 12;#N canvas 0 0 150 100 graph 0;#X array undo-wave 4 float 3;#A 0 -1 0 1 0;#X coords 0 1 3 -1 120 60 1 0 0;#X restore 20 20 graph;";
        let mut doc=document(source);let id=doc.nodes.iter().find(|n|n.kind=="array").unwrap().id;let directory=engine.directory.clone();engine.editor_load(doc.clone(),&directory).unwrap();engine.editor_gops().unwrap();
        engine.message(&format!("__gpui_array_{id}"),"list",&[serde_json::json!(1),serde_json::json!(0.75)]).unwrap();
        assert_eq!(engine.editor_arrays().iter().find(|(key,_)|key==&id.to_string()).unwrap().1[1],0.75);
        doc.restore_arrays=true;engine.editor_sync(doc,&directory).unwrap();assert_eq!(engine.editor_arrays().iter().find(|(key,_)|key==&id.to_string()).unwrap().1[1],0.);
    }
    #[test]
    fn runtime_views_and_subpatch_graphs_keep_controls_and_arrays_live(){
        let mut engine=Engine::new(48000).unwrap();
        std::fs::write(engine.directory.join("runtime-view.pd"),include_bytes!("../../tests/fixtures/synth/runtime-view.pd")).unwrap();
        let source="#N canvas 0 0 600 500 12;#X obj 20 20 runtime-view;#N canvas 0 0 200 200 panel 0;#X obj 10 10 tgl 20 0 empty empty test 25 10 0 12 #ffffff #000000 #000000 0 1;#X coords 0 -1 1 1 100 70 1 0 0;#X restore 250 20 pd panel;";
        let directory=engine.directory.clone();engine.editor_load(document(source),&directory).unwrap();
        let graphs=crate::gop::View::parse(&engine.editor_gops().unwrap().unwrap()).unwrap();
        assert!(graphs.iter().any(|v|!v.abstraction&&v.graph&&v.controls.iter().any(|c|c.source.contains(" tgl "))));
        let abstraction=graphs.iter().find(|v|v.abstraction).unwrap();
        let array=abstraction.controls.iter().find(|c|c.flags&2!=0).unwrap().id;
        let view=crate::gop::RuntimeView::parse(&engine.editor_view(abstraction.owner).unwrap()).unwrap();
        let binding_count=engine.bindings.len();engine.editor_view(abstraction.owner).unwrap();assert_eq!(engine.bindings.len(),binding_count,"reopening a view must reuse its feedback receivers");
        assert_eq!(view.nodes.len(),3);assert_eq!(view.wires.len(),1);
        assert!(view.nodes.iter().all(|c|!c.source.contains("__gpui_")));
        let graph=view.nodes.iter().find(|c|c.node.as_ref().is_some_and(|n|n.kind=="restore")).unwrap().id;
        let nested=crate::gop::RuntimeView::parse(&engine.editor_view(graph).unwrap()).unwrap();
        assert_eq!(nested.nodes.iter().filter(|n|n.flags&2!=0).count(),1);
        engine.message(&format!("__gpui_array_{array}"),"list",&[serde_json::json!(2),serde_json::json!(0.75)]).unwrap();
        let arrays=engine.editor_arrays();assert_eq!(arrays.iter().find(|(key,_)|key==&array.to_string()).unwrap().1[2],0.75);
        let toggle=view.nodes.iter().find(|c|c.source.contains(" tgl ")).unwrap().id;
        engine.message(&format!("__gpui_in_{toggle}"),"float",&[serde_json::json!(1)]).unwrap();
        assert!(engine.editor_feedback().iter().any(|(key,value)|key==&toggle.to_string()&&*value==1.));
        assert_eq!(engine.document.as_ref().unwrap().source,document(source).source);
    }
    #[test]
    fn observing_gop_output_controls_does_not_mute_or_retrigger_audio(){
        let mut engine=Engine::new(48000).unwrap();
        std::fs::write(engine.directory.join("output~.pd"),include_bytes!("../../tests/fixtures/synth/output~.pd")).unwrap();
        let source="#N canvas 0 0 400 300 12;#X obj 20 20 osc~ 220;#X obj 20 80 output~;#X connect 0 0 1 0;";
        let directory=engine.directory.clone();engine.editor_load(document(source),&directory).unwrap();engine.editor_output_level(0.55);
        let energy=|engine:&mut Engine|(0..8192).map(|_|engine.next_stereo()[0].powi(2)).sum::<f32>();
        energy(&mut engine);let before=energy(&mut engine);assert!(before>0.1);
        assert!(engine.editor_gops().unwrap().is_some());
        engine.editor_view(2).unwrap();
        let after=energy(&mut engine);assert!(after/before>0.95&&after/before<1.05,"{before} -> {after}");
        engine.gops_dirty=true;let views=crate::gop::View::parse(&engine.editor_gops().unwrap().unwrap()).unwrap();
        let controls:Vec<_>=views.iter().flat_map(|v|v.controls.iter()).collect();
        let volume=controls.iter().find(|c|c.source.contains(" hsl ")).unwrap().id;
        let mute=controls.iter().find(|c|c.source.contains(" tgl ")).unwrap().id;
        let initial=engine.editor_feedback();assert!(initial.iter().any(|(key,value)|key==&volume.to_string()&&(*value-0.55).abs()<0.0001),"{initial:?}");
        let set=|engine:&mut Engine,id,value:f32|engine.message(&format!("__gpui_in_{id}"),"float",&[serde_json::json!(value)]).unwrap();
        set(&mut engine,volume,0.2);energy(&mut engine);let quiet=energy(&mut engine);
        set(&mut engine,volume,0.8);
        let number=controls.iter().find(|c|c.source.contains("floatatom")).unwrap().id;
        assert!(engine.editor_feedback().iter().any(|(key,value)|key==&number.to_string()&&(*value-0.8_f32.powi(4)).abs()<0.0001));
        energy(&mut engine);assert!(energy(&mut engine)>quiet*10.);
        set(&mut engine,mute,1.);energy(&mut engine);assert!(energy(&mut engine)<0.000001);
        set(&mut engine,mute,0.);energy(&mut engine);assert!(energy(&mut engine)>0.1);

    }
    #[test]
    fn gop_preset_store_recall_uses_real_abstraction_controls() {
        let mut engine=Engine::new(48000).unwrap();
        for (name,bytes) in [
            ("preset.pd",include_bytes!("../../tests/fixtures/synth/preset.pd").as_slice()),
            ("numset.pd",include_bytes!("../../tests/fixtures/synth/numset.pd").as_slice()),
            ("preset1.txt",include_bytes!("../../tests/fixtures/synth/preset1.txt").as_slice()),
        ] {std::fs::write(engine.directory.join(name),bytes).unwrap();}
        let source="#N canvas 0 0 500 400 12;#X obj 20 20 preset preset1 x;#X obj 20 100 numset amp x;#A saved 100;";
        let directory=engine.directory.clone();engine.editor_load(document(source),&directory).unwrap();
        let views=crate::gop::View::parse(&engine.editor_gops().unwrap().unwrap()).unwrap();
        assert_eq!(views.len(),2);
        let controls:Vec<_>=views.iter().flat_map(|v|v.controls.iter()).collect();
        let id=|needle:&str|controls.iter().find(|c|c.source.contains(needle)).unwrap().id;
        let number=id("floatatom");let store=id(" store ");let recall=id(" recall ");
        let send=|engine:&mut Engine,id,selector,values:&[serde_json::Value]|engine.message(&format!("__gpui_in_{id}"),selector,values).unwrap();
        send(&mut engine,number,"float",&[serde_json::json!(31.5)]);
        send(&mut engine,store,"bang",&[]);
        let saved=std::fs::read_to_string(engine.directory.join("preset1.txt")).unwrap();
        assert!(saved.contains("31.5"),"{saved}");
        send(&mut engine,number,"float",&[serde_json::json!(17)]);
        engine.editor_feedback();send(&mut engine,recall,"bang",&[]);
        assert!(engine.editor_feedback().iter().any(|(key,value)|key==&number.to_string()&&*value==31.5));
        let original=engine.document.as_ref().unwrap().source.clone();
        engine.editor_sync(document(source),&directory).unwrap();
        assert!(engine.editor_gops().unwrap().is_some());
        assert_eq!(engine.document.as_ref().unwrap().source,original);
    }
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
    fn invalid_expression_can_be_repaired_without_poisoning_live_edits(){
        let source="#N canvas 0 0 400 300 12;\n#X floatatom 20 20 5 0 0 0 - - - 0;\n#X obj 20 70 expr $f1 + 7;\n#X floatatom 20 120 5 0 0 0 - - - 0;\n#X obj 200 20 sig~ 0.125;\n#X obj 200 70 dac~;\n#X connect 0 0 1 0;\n#X connect 1 0 2 0;\n#X connect 3 0 4 0;\n#X connect 3 0 4 1;\n";
        let mut engine=Engine::new(48000).unwrap();engine.editor_load(document(source),&std::env::temp_dir()).unwrap();
        let broken=source.replace("expr $f1 + 7","expr if($f1 \\, 7");
        engine.editor_sync(document(&broken),&std::env::temp_dir()).unwrap();
        assert!(engine.take_prints().contains("syntax error"));
        engine.editor_sync(document(source),&std::env::temp_dir()).unwrap();
        engine.message("__gpui_in_1","float",&[serde_json::json!(5)]).unwrap();
        assert!(engine.editor_feedback().iter().any(|(key,value)|key=="3"&&*value==12.));
        for _ in 0..256{assert_eq!(engine.next_stereo(),[0.125;2]);}
        let again=source.replace("expr $f1 + 7","expr $f1 + 9");engine.editor_sync(document(&again),&std::env::temp_dir()).unwrap();engine.message("__gpui_in_1","float",&[serde_json::json!(5)]).unwrap();
        assert!(engine.editor_feedback().iter().any(|(key,value)|key=="3"&&*value==14.));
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
