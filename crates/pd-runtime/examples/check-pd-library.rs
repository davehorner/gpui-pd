//! Isolated-process checker for Pd libraries. Never edits inputs.
use pd_runtime::{model::Patch,live::LiveDocument,native::Engine};
fn main(){
    let path=std::path::PathBuf::from(std::env::args().nth(1).expect("patch path"));
    let result=(||->Result<serde_json::Value,String>{
        let bytes=std::fs::read(&path).map_err(|e|e.to_string())?;let source=pd_runtime::model::decode_source(&bytes);
        let mut patch=Patch::parse(&source)?;patch.ensure_ids(&mut 1);
        let mut engine=Engine::new(48000)?;
        for ancestor in path.ancestors().skip(1){for name in ["Extra-files","extra_files"]{let shared=ancestor.join(name);if shared.is_dir(){engine.search_path(&shared)?;let audio=shared.join("audio");if audio.is_dir(){engine.search_path(&audio)?;}}}}
        if let Some(shared)=std::env::var_os("PD_TUTORIAL_SHARED"){engine.search_path(&std::path::PathBuf::from(shared))?;}
        engine.editor_load(LiveDocument::new(&patch,false,true),path.parent().unwrap())?;
        engine.editor_output_level(0.25);
        let mut controls=0;let mut arrays=0;
        let mut energy=0f64;let mut peak=0f32;let mut finite=true;
        for block in 0..375{
            if block%125==0{if let Some(raw)=engine.editor_gops()?{let views=pd_runtime::gop::View::parse(&raw)?;controls=views.iter().map(|v|v.controls.len()).sum::<usize>();}for (_,data)in engine.editor_arrays(){finite&=data.iter().all(|v|v.is_finite());arrays+=1;}}
            for frame in engine.render_block(){for value in frame{finite&=value.is_finite();energy+=(value as f64).powi(2);peak=peak.max(value.abs());}}}
        Ok(serde_json::json!({"loaded":true,"nodes":patch.nodes.len(),"controls":controls,"array_snapshots":arrays,"finite":finite,"rms":(energy/48000.).sqrt(),"peak":peak,"prints":engine.take_prints()}))
    })();
    println!("PD_CHECK_RESULT:{}",match result{Ok(value)=>value,Err(error)=>serde_json::json!({"loaded":false,"error":error})});
}
