//! Thread-movable, serialized upstream Pd instances. Audio devices belong to the host.
use pd_engine_sys as ffi;
#[cfg(feature="media-gstreamer")]
mod gstreamer;
use std::{cell::Cell, ffi::CString, marker::PhantomData, path::PathBuf, ptr::NonNull,
    sync::{Mutex, OnceLock, atomic::{AtomicU64, Ordering}}};
static LOCK: Mutex<()> = Mutex::new(());
static INIT: OnceLock<()> = OnceLock::new();
static NEXT: AtomicU64 = AtomicU64::new(1);
/// Virtual channels for independently routed stereo document parts.
pub const AUDIO_CHANNELS:usize=64;

pub struct Engine {
    instance: NonNull<std::ffi::c_void>,
    patch: NonNull<std::ffi::c_void>,
    directory: PathBuf,
    samples: [f32; AUDIO_CHANNELS*64],
    cursor: usize,
    receiver: Option<CString>,
    transpose: i8,
    editor: *mut std::ffi::c_void,
    document: Option<crate::live::LiveDocument>,
    views:std::collections::HashMap<u32,crate::live::LiveDocument>,
    bindings:Vec<*mut std::ffi::c_void>,
    gops_dirty:bool,
    gops_snapshot:String,
    runtime_arrays:Vec<u32>,
    _not_sync: PhantomData<Cell<()>>,
}
// Every C call selects this owned instance under LOCK. No pointers escape.
unsafe impl Send for Engine {}
fn c(value: &str) -> Result<CString, String> { CString::new(value).map_err(|_| "Pd string contains NUL".into()) }
// Forced closes leave directories behind, and Windows can reuse their PIDs.
// Atomically claim a fresh name without touching another engine's files.
fn create_engine_directory(storage:&std::path::Path,next:&AtomicU64)->std::io::Result<PathBuf>{
    loop {
        let candidate=storage.join(format!("pd-runtime-{}-{}",std::process::id(),next.fetch_add(1,Ordering::Relaxed)));
        match std::fs::create_dir(&candidate){
            Ok(())=>return Ok(candidate),
            Err(error) if error.kind()==std::io::ErrorKind::AlreadyExists=>continue,
            Err(error)=>return Err(error),
        }
    }
}
impl Engine {
    /// Open a vanilla Pd file and its relative abstractions. Keeps the old patch
    /// active if the replacement cannot be opened; the host retains audio I/O.
    pub fn open_patch(&mut self, path: &std::path::Path) -> Result<(), String> {
        let path = path.canonicalize().map_err(|e|e.to_string())?;
        let name = c(path.file_name().and_then(|s|s.to_str()).ok_or("Invalid Pd filename")?)?;
        let directory = c(path.parent().and_then(|p|p.to_str()).ok_or("Invalid Pd directory")?)?;
        let _lock=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        unsafe {
            ffi::libpd_set_instance(self.instance.as_ptr());
            let next=NonNull::new(ffi::libpd_openfile(name.as_ptr(),directory.as_ptr()));
            if let Some(next)=next {
                ffi::libpd_closefile(self.patch.as_ptr());self.patch=next;
                self.receiver=Some(c(&format!("{}-events",ffi::libpd_getdollarzero(next.as_ptr())))?);
            }
            ffi::libpd_set_instance(ffi::libpd_main_instance());
            self.samples.fill(0.);self.cursor=64;
            next.map(|_|()).ok_or("Pd patch failed to open".into())
        }
    }
    pub fn send_float(&mut self, receiver:&str, value:f32) -> Result<(),String> {
        if !value.is_finite(){return Err("Pd float must be finite".into());}
        let receiver=c(receiver)?;let _lock=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        let result=unsafe{ffi::libpd_set_instance(self.instance.as_ptr());let result=ffi::libpd_float(receiver.as_ptr(),value);ffi::libpd_set_instance(ffi::libpd_main_instance());result};
        if result==0 {Ok(())}else{Err("Pd receiver not found".into())}
    }
    pub fn send_bang(&mut self, receiver:&str) -> Result<(),String> {
        let receiver=c(receiver)?;let _lock=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        let result=unsafe{ffi::libpd_set_instance(self.instance.as_ptr());let result=ffi::libpd_bang(receiver.as_ptr());ffi::libpd_set_instance(ffi::libpd_main_instance());result};
        if result==0 {Ok(())}else{Err("Pd receiver not found".into())}
    }
    pub fn render_block(&mut self) -> [[f32;2];64] { std::array::from_fn(|_|self.next_stereo()) }
    /// Materialize an owned asset bundle and load its entry patch. Paths are
    /// relative, never absolute or parent traversals; files live with this engine.
    pub fn load_assets(&mut self, entry:&str, assets:&[(&str,&[u8])]) -> Result<(),String> {
        for (name,bytes) in assets {
            let path=std::path::Path::new(name);
            if !path.components().all(|part|matches!(part,std::path::Component::Normal(_))) {return Err("Invalid Pd asset path".into());}
            let target=self.directory.join(path);
            std::fs::create_dir_all(target.parent().unwrap()).map_err(|e|e.to_string())?;
            std::fs::write(target,bytes).map_err(|e|e.to_string())?;
        }
        let path=std::path::Path::new(entry);
        if !path.components().all(|part|matches!(part,std::path::Component::Normal(_))) {return Err("Invalid Pd entry path".into());}
        self.open_patch(&self.directory.join(path))
    }
    pub fn new(sample_rate: u32) -> Result<Self, String> {
        Self::new_in(sample_rate,&std::env::temp_dir())
    }
    /// Android hosts provide their app-private cache or files directory.
    pub fn new_in(sample_rate:u32,storage:&std::path::Path)->Result<Self,String>{
        if !(8000..=192000).contains(&sample_rate) { return Err("Unsupported Pd sample rate".into()); }
        let directory=create_engine_directory(storage,&NEXT).map_err(|error|error.to_string())?;
        std::fs::write(directory.join("midi.pd"), crate::MIDI_PATCH).map_err(|e| e.to_string())?;
        std::fs::write(directory.join("emidi-voice.pd"), crate::MIDI_VOICE).map_err(|e| e.to_string())?;
        #[cfg(feature="ext-else")]
        {
            std::fs::create_dir_all(directory.join("else")).map_err(|e|e.to_string())?;
            for(name,bytes)in ffi::ELSE_ABSTRACTIONS{std::fs::write(directory.join("else").join(name),bytes).map_err(|e|e.to_string())?;}
        }
        #[cfg(feature="ext-cyclone")]
        {
            std::fs::create_dir_all(directory.join("cyclone")).map_err(|e|e.to_string())?;
            for(name,bytes)in ffi::CYCLONE_ABSTRACTIONS{std::fs::write(directory.join("cyclone").join(name),bytes).map_err(|e|e.to_string())?;}
        }
        let path = c(directory.to_str().ok_or("Pd directory must be UTF-8")?)?;
        let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            INIT.get_or_init(|| { ffi::libpd_init();ffi::gpui_js_setup();ffi::gpui_pd_child_setup();
                #[cfg(feature="media-gstreamer")]gstreamer::setup();ffi::bob_tilde_setup();ffi::lrshift_tilde_setup();
                #[cfg(feature="ext-else")]ffi::gpui_else_setup();
                #[cfg(feature="ext-cyclone")]ffi::gpui_cyclone_setup();
            });
            let instance = NonNull::new(ffi::libpd_new_instance()).ok_or("Pd instance allocation failed")?;
            ffi::libpd_set_instance(instance.as_ptr());
            #[cfg(any(feature="ext-else",feature="ext-cyclone"))]
            ffi::libpd_add_to_search_path(path.as_ptr());
            #[cfg(feature="ext-cyclone")]
            ffi::libpd_add_to_search_path(c(directory.join("cyclone").to_str().ok_or("Invalid Cyclone path")?)?.as_ptr());
            #[cfg(feature="ext-else")]
            {
                ffi::libpd_add_to_search_path(c(directory.join("else").to_str().ok_or("Invalid ELSE path")?)?.as_ptr());
            }
            ffi::libpd_set_printhook(Some(editor::capture_print));
            if ffi::libpd_init_audio(AUDIO_CHANNELS as i32,AUDIO_CHANNELS as i32,sample_rate as i32) != 0 {
                ffi::libpd_set_instance(ffi::libpd_main_instance());ffi::libpd_free_instance(instance.as_ptr());
                return Err("Pd audio initialization failed".into());
            }
            let patch = NonNull::new(ffi::libpd_openfile(c"midi.pd".as_ptr(), path.as_ptr()));
            ffi::libpd_start_message(1);ffi::libpd_add_float(1.);
            ffi::libpd_finish_message(c"pd".as_ptr(),c"dsp".as_ptr());
            ffi::libpd_set_instance(ffi::libpd_main_instance());
            if let Some(patch) = patch {
                Ok(Self { instance, patch, directory, samples:[0.;AUDIO_CHANNELS*64], cursor:64, receiver:None, transpose:0, editor:std::ptr::null_mut(),document:None,views:Default::default(), bindings:vec![], gops_dirty:false,gops_snapshot:String::new(),runtime_arrays:vec![], _not_sync:PhantomData })
            } else { ffi::libpd_free_instance(instance.as_ptr());Err("Pd MIDI patch failed to open".into()) }
        }
    }
    pub fn note(&mut self, key:u8, velocity:u8, duration_seconds:f32, program:u8, channel:u8) {
        if !duration_seconds.is_finite() || duration_seconds<=0. { return; }
        let _lock=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        unsafe {
            ffi::libpd_set_instance(self.instance.as_ptr());
            if let Some(receiver)=&self.receiver {
                let key=if channel<=2 {(key as i16+self.transpose as i16).clamp(0,127) as f32}else{key as f32};
                ffi::libpd_start_message(4);
                for value in [channel as f32,key,velocity.min(127) as f32,duration_seconds.clamp(0.015,12.)*1000.] {ffi::libpd_add_float(value);}
                ffi::libpd_finish_list(receiver.as_ptr());
            } else {
                ffi::libpd_start_message(5);
                for value in [key as f32,velocity.min(127) as f32,duration_seconds.clamp(0.015,12.)*1000.,program as f32,channel as f32] { ffi::libpd_add_float(value); }
                ffi::libpd_finish_list(c"emidi-note".as_ptr());
            }
            ffi::libpd_set_instance(ffi::libpd_main_instance());
        }
    }
    pub fn transpose(&mut self, semitones:i8) {
        self.transpose=semitones.clamp(-24,24);
        let _lock=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        unsafe { ffi::libpd_set_instance(self.instance.as_ptr());ffi::libpd_float(c"emidi-transpose".as_ptr(),semitones.clamp(-24,24) as f32);ffi::libpd_set_instance(ffi::libpd_main_instance()); }
    }
    pub fn clear(&mut self) {
        let _lock=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        unsafe { ffi::libpd_set_instance(self.instance.as_ptr());ffi::libpd_bang(c"emidi-clear".as_ptr());ffi::libpd_bang(c"pd-runtime-clear".as_ptr());ffi::libpd_set_instance(ffi::libpd_main_instance()); }
        self.samples.fill(0.);self.cursor=64;
    }
    pub fn next_stereo(&mut self) -> [f32;2] {
        if self.cursor==64 {
            let _lock=LOCK.lock().unwrap_or_else(|e|e.into_inner());
            unsafe { ffi::libpd_set_instance(self.instance.as_ptr());ffi::libpd_process_float(1,[0_f32;AUDIO_CHANNELS*64].as_ptr(),self.samples.as_mut_ptr());ffi::libpd_set_instance(ffi::libpd_main_instance()); }
            self.cursor=0;
        }
        let i=self.cursor*AUDIO_CHANNELS;self.cursor+=1;[self.samples[i],self.samples[i+1]]
    }
    /// Process a virtual multichannel block without summing independent parts.
    pub fn render_audio_input(&mut self,input:&[[f32;AUDIO_CHANNELS];64])->[[f32;AUDIO_CHANNELS];64]{
        let interleaved:[f32;AUDIO_CHANNELS*64]=std::array::from_fn(|i|input[i/AUDIO_CHANNELS][i%AUDIO_CHANNELS]);
        let _lock=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        unsafe{ffi::libpd_set_instance(self.instance.as_ptr());ffi::libpd_process_float(1,interleaved.as_ptr(),self.samples.as_mut_ptr());ffi::libpd_set_instance(ffi::libpd_main_instance());}
        self.cursor=64;
        std::array::from_fn(|i|std::array::from_fn(|c|self.samples[i*AUDIO_CHANNELS+c]))
    }
    /// Stereo convenience API; higher virtual channels receive silence.
    pub fn render_stereo_input(&mut self,input:&[[f32;2];64])->[[f32;2];64]{
        let input=std::array::from_fn(|i|std::array::from_fn(|c|if c<2{input[i][c]}else{0.}));
        let output=self.render_audio_input(&input);std::array::from_fn(|i|[output[i][0],output[i][1]])
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        let _lock=LOCK.lock().unwrap_or_else(|e|e.into_inner());
        unsafe { ffi::libpd_set_instance(self.instance.as_ptr());self.editor_cleanup();if !self.editor.is_null(){ffi::gpui_pd_context_select(self.editor,self.patch.as_ptr());ffi::gpui_pd_editor_reset();ffi::gpui_pd_context_free(self.editor);}ffi::libpd_closefile(self.patch.as_ptr());ffi::libpd_set_instance(ffi::libpd_main_instance());ffi::libpd_free_instance(self.instance.as_ptr()); }
        // Only this engine's uniquely created temporary asset directory.
        let _=std::fs::remove_dir_all(&self.directory);
    }
}
mod editor;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loader_cache_names_survive_switching_and_freeing_instances(){
        let first=Engine::new(48000).unwrap();let second=Engine::new(48000).unwrap();
        let check=|engine:&Engine|{
            let _lock=LOCK.lock().unwrap_or_else(|e|e.into_inner());
            unsafe{ffi::libpd_set_instance(engine.instance.as_ptr());
                let present=ffi::sys_onloadlist(c"gpui-loader-cache-sentinel".as_ptr());
                let missing=ffi::sys_onloadlist(c"gpui-loader-cache-unseen".as_ptr());
                ffi::libpd_set_instance(ffi::libpd_main_instance());(present,missing)}
        };
        {let _lock=LOCK.lock().unwrap_or_else(|e|e.into_inner());unsafe{ffi::libpd_set_instance(first.instance.as_ptr());ffi::sys_putonloadlist(c"gpui-loader-cache-sentinel".as_ptr());ffi::libpd_set_instance(ffi::libpd_main_instance());}}
        assert_eq!(check(&second),(1,0),"Load cache is process-wide; instance symbols are not valid cache keys");
        drop(first);assert_eq!(check(&second),(1,0));
        let third=Engine::new(48000).unwrap();assert_eq!(check(&third),(1,0));
    }
    #[test]
    fn stale_engine_directories_are_skipped_without_overwriting(){
        let root=std::env::temp_dir().join(format!("pd-runtime-directory-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let stale=root.join(format!("pd-runtime-{}-1",std::process::id()));
        std::fs::create_dir(&stale).unwrap();std::fs::write(stale.join("keep"),b"original").unwrap();
        let counter=AtomicU64::new(1);
        let first=create_engine_directory(&root,&counter).unwrap();let second=create_engine_directory(&root,&counter).unwrap();
        assert_ne!(first,stale);assert_ne!(first,second);assert_eq!(std::fs::read(stale.join("keep")).unwrap(),b"original");
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn real_pd_audio_release_and_instance_isolation() {
        let mut a=Engine::new(48000).unwrap();let mut b=Engine::new(48000).unwrap();
        a.note(69,110,0.2,0,0);
        let mut energy=0.;
        for _ in 0..12000 {let sample=a.next_stereo();assert!(sample.iter().all(|v|v.is_finite()));energy+=sample[0]*sample[0];assert_eq!(b.next_stereo(),[0.,0.]);}
        assert!(energy>0.1,"native Pd must generate audio");
        a.clear();for _ in 0..4800 {a.next_stereo();}
        assert!(a.next_stereo().iter().all(|v|v.abs()<0.0001));
    }
}
