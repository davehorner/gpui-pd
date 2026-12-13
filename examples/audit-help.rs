//! One isolated help audition. The Python driver applies timeouts and saves failures.
#[path="../src/help_audition.rs"]
mod help_audition;
use pd_runtime::{model::Patch,live::LiveDocument,native::Engine};
fn main(){
    let args=std::env::args().skip(1).collect::<Vec<_>>();
    let result=(||->Result<serde_json::Value,String>{
        if args.len()!=5{return Err("Expected path, id, source hash, output directory and seconds".into());}
        let path=std::path::PathBuf::from(&args[0]);let seconds:u64=args[4].parse().map_err(|_|"Invalid seconds")?;
        if !(1..=30).contains(&seconds){return Err("Audit seconds must be 1..30".into());}
        let source=pd_runtime::model::decode_source(&std::fs::read(&path).map_err(|e|e.to_string())?).into_owned();
        let mut patch=Patch::parse(&source)?;patch.ensure_ids(&mut 1);
        let mut engine=Engine::new(48000)?;
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for shared in ["upstream/pure-data/extra","upstream/pure-data/doc/3.audio.examples","upstream/pure-data/doc/7.stuff/synth","patches/extensions/else/Documentation/Extra-files","patches/extensions/else/Documentation/Extra-files/audio","patches/extensions/cyclone/documentation/extra_files"]{engine.search_path(&root.join(shared))?;}
        let _=engine.take_prints();
        let started=help_audition::now_ms();
        engine.editor_load(LiveDocument::new(&patch,false,true),path.parent().ok_or("No parent")?)?;
        engine.editor_output_level(0.55);engine.set_dsp(true)?;
        let mut console=help_audition::Console::default();console.push(&engine.take_prints());
        let mut audio=help_audition::Audio::new(48000,seconds);
        let mut controls=0;let mut array_finite=true;
        // Pace actual DSP time for asynchronous media decoders and child workers.
        let clock=std::time::Instant::now();let frames=seconds*48000;let blocks=frames.div_ceil(64);
        for block in 0..blocks{
            for frame in engine.render_block(){audio.push(frame);}
            console.push(&engine.take_prints());
            if block%750==0{if let Some(raw)=engine.editor_gops()?{controls=pd_runtime::gop::View::parse(&raw)?.iter().map(|v|v.controls.len()).sum();}for(_,data)in engine.editor_arrays(){array_finite&=data.iter().all(|v|v.is_finite());}}
            if block%75==74{let due=std::time::Duration::from_secs_f64((block+1) as f64*64./48000.);if let Some(wait)=due.checked_sub(clock.elapsed()){std::thread::sleep(wait);}}
        }
        console.push(&engine.take_prints());
        let mut report=console.value();report.as_object_mut().unwrap().extend(serde_json::json!({"kind":"help-audition","schema_version":1,"id":args[1],"source_sha256":args[2],"platform":"native","editor_version":env!("CARGO_PKG_VERSION"),"started_at_ms":started,"finished_at_ms":help_audition::now_ms(),"loaded":true,"completed":true,"reason":"duration_elapsed","selected_seconds":seconds,"elapsed_seconds":seconds,"modified":false,"interactions":[],"interaction_dropped":0,"runtime_controls":controls,"array_finite":array_finite,"audit_mode":"isolated_realtime","scope":"Isolated native help load plus paced stereo render; original patch and companions, 0.55 audition gain, DSP enabled, no manual interactions. Not full GUI/device testing."}).as_object().unwrap().clone());
        if !array_finite{report["load_error"]=serde_json::json!("Nonfinite array snapshot");}
        help_audition::save_result(std::path::Path::new(&args[3]),report,Some(audio))
    })();
    println!("HELP_AUDIT_RESULT:{}",match result{Ok(value)=>help_audition::summary(&value),Err(error)=>serde_json::json!({"loaded":false,"error":error})});
}
