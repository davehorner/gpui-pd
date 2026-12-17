//! Offline render of a self-contained Group folder, using the desktop's separate
//! stereo part -> Scratch -> Session routing. No audio device or GUI is opened.
//! cargo run --example render-group --features native-host -- <Group> <out.wav> <seconds>
use std::{collections::BTreeMap, io::Write, path::{Path,PathBuf}};
use pd_runtime::native::{Engine,AUDIO_CHANNELS as CHANNELS};
use serde_json::{Value,json};
#[allow(dead_code)] #[path="../src/group_format.rs"] mod group_format;
mod patch_folder {
    pub fn relative(value:&str)->Result<std::path::PathBuf,String>{
        let p=std::path::PathBuf::from(value);
        if p.components().all(|c|matches!(c,std::path::Component::Normal(_))){Ok(p)}else{Err("Unsafe Group asset path".into())}
    }
}
type Block=[[f32;CHANNELS];64];
const SESSION:u64=9_000_000;
const SCRATCH:u64=9_000_001;
struct Node{engine:Engine,gain:f32,input:bool,name:String,energy:f64,peak:f32,pair_energy:[f64;32],pair_peak:[f32;32],console:String}
fn render(n:&mut Node,input:&Block)->Block{
    let mut b=n.engine.render_audio_input(input);
    for frame in &mut b{for s in frame.iter_mut(){*s*=n.gain;}for s in &frame[..2]{n.energy+=(*s as f64).powi(2);n.peak=n.peak.max(s.abs());}if n.input{for(pair,samples)in frame.chunks_exact(2).enumerate(){for s in samples{n.pair_energy[pair]+=(*s as f64).powi(2);n.pair_peak[pair]=n.pair_peak[pair].max(s.abs());}}}}
    b
}
fn blob(root:&Path,record:&Value)->Result<Vec<u8>,String>{
    let path=record["blob"].as_str().ok_or("Only self-contained Groups are supported")?;
    std::fs::read(root.join(patch_folder::relative(path)?)).map_err(|e|e.to_string())
}
fn run()->Result<(),String>{
    let args=std::env::args().collect::<Vec<_>>();
    if !(4..=5).contains(&args.len()){return Err("Usage: render-group <Group folder or pd-group.json> <output.wav> <seconds> [delivered Pd asset root]".into());}
    let path=Path::new(&args[1]);let root=if path.is_dir(){path}else{path.parent().ok_or("Missing Group folder")?};
    let manifest:Value=serde_json::from_slice(&std::fs::read(root.join("pd-group.json")).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    let mut blobs=BTreeMap::new();let mut delivered=BTreeMap::new();
    for record in manifest["bases"].as_object().ok_or("Missing bases")?.values().chain(manifest["companions"].as_object().ok_or("Missing companions")?.values()){
        if let Some(name)=record["blob"].as_str(){blobs.insert(name.to_owned(),blob(root,record)?);}
        else if let Some(name)=record["delivered"].as_str(){let base=args.get(4).ok_or("Group references delivered library assets: supply the app's Pd asset root as the fourth argument")?;let relative=name.strip_prefix("/pd/").ok_or("Unknown delivered asset namespace")?;let bytes=std::fs::read(Path::new(base).join(patch_folder::relative(relative)?)).map_err(|e|format!("Delivered asset {name}: {e}"))?;delivered.insert(name.to_owned(),bytes);}
        else{return Err("Missing asset locator".into());}
    }
    let (workspace,assets,_)=group_format::decode(&manifest,&blobs,&delivered)?;
    let seconds=args[3].parse::<f64>().map_err(|e|e.to_string())?;
    if !seconds.is_finite()||seconds<=0.||seconds>3600.{return Err("Duration must be 0..3600 seconds".into());}
    let frames=(seconds*48000.).round() as u64;
    let target=std::env::current_dir().map_err(|e|e.to_string())?.join("target").canonicalize().map_err(|e|e.to_string())?;
    let work=target.join(format!("group-render-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&work).map_err(|e|e.to_string())?;
    for(name,bytes)in assets{let p=work.join(patch_folder::relative(&name)?);std::fs::create_dir_all(p.parent().unwrap()).map_err(|e|e.to_string())?;std::fs::write(p,bytes).map_err(|e|e.to_string())?;}
    let mut nodes=BTreeMap::new();
    for pane in workspace["panes"].as_array().ok_or("Missing panes")?{
        let key=pane["key"].as_u64().ok_or("Missing key")?;
        let doc=pane["documents"].as_array().and_then(|a|a.iter().find(|d|d["active"]==true).or_else(||a.first())).ok_or("No active document")?;
        let source=doc["source"].as_str().ok_or("Missing source")?;
        let directory=work.join(doc["folder"].as_u64().unwrap_or(999999).to_string());std::fs::create_dir_all(&directory).map_err(|e|e.to_string())?;
        let file=directory.join(format!("render-{key}.pd"));std::fs::write(&file,source).map_err(|e|e.to_string())?;
        let mut engine=Engine::new_in(48000,&work)?;
        let mut patch=pd_runtime::model::Patch::parse(source)?;patch.ensure_ids(&mut 1);
        engine.editor_load(pd_runtime::live::LiveDocument::new(&patch,true,true),&directory)?;engine.set_dsp(true)?;
        // Match the desktop's saved persistent controls, using source paths and
        // indices rather than ephemeral IDs. Session buses belong to the host.
        if let Some(controls)=pane["controls"].as_array(){for control in controls{
            let text=control["text"].as_str().unwrap_or("");let name=text.split_whitespace().next().unwrap_or("");
            if text.contains("gpui-session-")||!(control["kind"]=="floatatom"||matches!(name,"hsl"|"vsl"|"nbx"|"tgl"|"hradio"|"vradio")){continue;}
            let Some(index)=control["index"].as_u64()else{continue};let mut scope=Some(&patch);
            if let Some(path)=control["path"].as_array(){for index in path{scope=scope.and_then(|p|index.as_u64().and_then(|i|p.children.get(&(i as usize))));}}
            if let Some(id)=scope.and_then(|p|p.ids.get(index as usize)){if control["value"].is_number(){engine.message(&format!("__gpui_in_{id}"),"float",&[control["value"].clone()])?;}}
        }}
        let console=engine.take_prints();
        let gain=if pane["muted"]==true{0.}else{pane["gain"].as_f64().unwrap_or(1.) as f32};
        nodes.insert(key,Node{engine,gain,input:source.contains("adc~"),name:doc["name"].as_str().unwrap_or("Document").into(),energy:0.,peak:0.,pair_energy:[0.;32],pair_peak:[0.;32],console});
    }
    let routes=workspace["audio_routes"].as_array().ok_or("Group has no explicit audio routes")?;
    for n in nodes.values_mut(){if n.engine.send_bang("gpui-session-play").is_err(){/* Generated routing documents have no shared transport receiver. */}}
    let mut wav=hound::WavWriter::create(&args[2],hound::WavSpec{channels:2,sample_rate:48000,bits_per_sample:32,sample_format:hound::SampleFormat::Float}).map_err(|e|e.to_string())?;
    let master=if workspace["master_muted"]==true{0.}else{workspace["master_volume"].as_f64().unwrap_or(1.)as f32};
    let mut energy=0.;let mut peak=0_f32;let mut clipped=0u64;let mut nonfinite=0u64;
    let mut windows=Vec::new();let mut winenergy=0.;let mut wincount=0u64;
    for offset in (0..frames).step_by(64){
        let mut scratch_in=[[0.;CHANNELS];64];let mut session_in=[[0.;CHANNELS];64];
        let scratch_active=nodes.get(&SCRATCH).is_some_and(|n|n.input);
        for route in routes{
            let key=route["document"].as_u64().ok_or("Invalid route")?;
            let ports=[route["channels"][0].as_u64().ok_or("Invalid port")? as usize-1,route["channels"][1].as_u64().ok_or("Invalid port")? as usize-1];
            if ports.iter().any(|p|*p>=CHANNELS){return Err("Invalid route ports".into());}
            if let Some(n)=nodes.get_mut(&key){let block=render(n,&[[0.;CHANNELS];64]);let input=match route["target"].as_str(){Some("scratch")if scratch_active=>&mut scratch_in,Some("scratch"|"session")=>&mut session_in,_=>continue};for i in 0..64{for c in 0..2{input[i][ports[c]]+=block[i][c];}}}
        }
        if let Some(n)=nodes.get_mut(&SCRATCH){let output=render(n,&scratch_in);for route in routes.iter().filter(|r|r["target"]=="scratch"){for c in 0..2{let port=route["channels"][c].as_u64().unwrap()as usize-1;for i in 0..64{session_in[i][port]+=output[i][port];}}}}
        let mut mix:[[f32;2];64]=std::array::from_fn(|i|std::array::from_fn(|c|(c..CHANNELS).step_by(2).map(|p|session_in[i][p]).sum()));
        if let Some(n)=nodes.get_mut(&SESSION){let output=render(n,&session_in);if n.input{mix=std::array::from_fn(|i|[output[i][0],output[i][1]]);}else{for i in 0..64{for c in 0..2{mix[i][c]+=output[i][c];}}}}
        for frame in mix.iter().take((frames-offset).min(64)as usize){for raw in frame{let mut s=*raw*master;if !s.is_finite(){nonfinite+=1;s=0.;}energy+=(s as f64).powi(2);winenergy+=(s as f64).powi(2);peak=peak.max(s.abs());if s.abs()>1.{clipped+=1;}wav.write_sample(s).map_err(|e|e.to_string())?;}wincount+=1;if wincount==480000{windows.push(json!({"end_seconds":(offset+64)as f64/48000.,"rms":(winenergy/(wincount*2)as f64).sqrt()}));winenergy=0.;wincount=0;}}
    }
    wav.finalize().map_err(|e|e.to_string())?;
    let mut docs=Vec::new();let mut errors=0;
    for(key,n)in &mut nodes{n.console.push_str(&n.engine.take_prints());errors+=n.console.lines().filter(|s|s.contains("error:")||s.contains("couldn't create")||s.contains("connection failed")).count();let pairs=(0..32).filter(|i|n.pair_peak[*i]>0.).map(|i|json!({"channels":[i*2+1,i*2+2],"rms":(n.pair_energy[i]/(frames*2)as f64).sqrt(),"peak":n.pair_peak[i]})).collect::<Vec<_>>();docs.push(json!({"key":key,"name":n.name,"meter_channels":[1,2],"rms":(n.energy/(frames*2)as f64).sqrt(),"peak":n.peak,"active_output_pairs":pairs,"console":n.console}));}
    let report=json!({"passed":errors==0&&clipped==0&&nonfinite==0,"group":manifest["name"],"frames":frames,"sample_rate":48000,"duration_seconds":frames as f64/48000.,"rms":(energy/(frames*2)as f64).sqrt(),"peak":peak,"clipped_samples":clipped,"nonfinite_samples":nonfinite,"console_errors":errors,"documents":docs,"energy_windows":windows,"routes":routes});
    let report_path=PathBuf::from(&args[2]).with_extension("render.json");std::fs::File::create(&report_path).map_err(|e|e.to_string())?.write_all(serde_json::to_string_pretty(&report).unwrap().as_bytes()).map_err(|e|e.to_string())?;
    println!("Rendered {frames} frames, {:.3}s; peak {peak:.5}, RMS {:.5}, clipped {clipped}, console errors {errors}; {}",frames as f64/48000.,(energy/(frames*2)as f64).sqrt(),report_path.display());
    drop(nodes);
    // Verify the final resolved directory stays inside the intended target root.
    let resolved=work.canonicalize().map_err(|e|e.to_string())?;
    if resolved.parent()!=Some(target.as_path()){return Err("Render cleanup escaped workspace target".into());}
    std::fs::remove_dir_all(&resolved).map_err(|e|e.to_string())?;
    if errors>0||clipped>0||nonfinite>0{return Err("Render has console errors, clipping or non-finite samples; inspect report".into());}Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("{e}");std::process::exit(1);}}
