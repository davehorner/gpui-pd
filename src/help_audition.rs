//! Captured evidence from a timed help audition, independent of GUI hit testing.
use serde_json::{json,Value};
pub(crate) fn now_ms()->u64{web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64}
#[derive(Default)]
pub(crate) struct Console { pub lines:Vec<String>, pub messages:usize, pub errors:usize, pub dropped:usize }
impl Console {
    pub fn push(&mut self,text:&str){for line in text.lines().filter(|s|!s.trim().is_empty()){
        self.messages+=1;if line.starts_with("error:")||line.starts_with("Pd error:")||line.contains("couldn't create")||line.contains("connection failed"){self.errors+=1;}
        if self.lines.len()<10000{self.lines.push(line.into());}else{self.dropped+=1;}
    }}
    pub fn value(&self)->Value{json!({"console":self.lines,"console_message_count":self.messages,"console_error_count":self.errors,"console_dropped":self.dropped})}
}
/// Pre-master Pd signal, so monitor mute/volume do not conceal an active patch.
pub(crate) struct Audio {
    pub rate:u32, frames:u64, sum:[f64;2], peak:[f32;2], nonfinite:u64,
    first_signal_ms:Option<u64>, pub pcm:Vec<i16>, limit:usize,
}
impl Audio {
    pub fn new(rate:u32,seconds:u64)->Self{let capacity=rate as usize*seconds.clamp(1,300) as usize*2;let limit=rate as usize*300*2;Self{rate,frames:0,sum:[0.;2],peak:[0.;2],nonfinite:0,first_signal_ms:None,pcm:Vec::with_capacity(capacity),limit}}
    pub fn reset(&mut self){self.frames=0;self.sum=[0.;2];self.peak=[0.;2];self.nonfinite=0;self.first_signal_ms=None;self.pcm.clear();}
    pub fn push(&mut self,mut sample:[f32;2]){
        for c in 0..2{if !sample[c].is_finite(){self.nonfinite+=1;sample[c]=0.;}self.sum[c]+=(sample[c] as f64).powi(2);self.peak[c]=self.peak[c].max(sample[c].abs());}
        if self.first_signal_ms.is_none()&&sample.iter().any(|v|v.abs()>0.0001){self.first_signal_ms=Some(now_ms());}
        self.frames+=1;if self.pcm.len()<self.limit{self.pcm.extend(sample.map(|v|(v.clamp(-1.,1.)*32767.).round() as i16));}
    }
    pub fn metadata(&self)->Value{json!({"sample_rate":self.rate,"channels":2,"frames":self.frames,"recorded_frames":self.pcm.len()/2,"truncated":self.frames>self.pcm.len() as u64/2,"peak":self.peak,"rms":self.sum.map(|sum|if self.frames>0{(sum/self.frames as f64).sqrt()}else{0.}),"nonfinite_samples":self.nonfinite,"first_signal_ms":self.first_signal_ms,"scope":"Pd stereo signal before master volume/mute; not acoustic/device output. WAV is PCM16, capped at 300 seconds."})}
    pub fn wav(&self)->Vec<u8>{
        let len=(self.pcm.len()*2) as u32;let mut out=Vec::with_capacity(len as usize+44);
        out.extend(b"RIFF");out.extend((36+len).to_le_bytes());out.extend(b"WAVEfmt ");out.extend(16u32.to_le_bytes());out.extend(1u16.to_le_bytes());out.extend(2u16.to_le_bytes());out.extend(self.rate.to_le_bytes());out.extend((self.rate*4).to_le_bytes());out.extend(4u16.to_le_bytes());out.extend(16u16.to_le_bytes());out.extend(b"data");out.extend(len.to_le_bytes());for v in &self.pcm{out.extend(v.to_le_bytes());}out
    }
}
pub(crate) fn classify(report:&mut Value){
    let audio=&report["audio"];let measured=audio["frames"].as_u64().unwrap_or(0)>0;
    let first=audio["first_signal_ms"].as_u64();
    let interaction=report["interactions"].as_array().and_then(|v|v.iter().filter_map(|e|e["at_unix_ms"].as_u64()).min());
    report["sound_behavior"]=json!(match (first,interaction){(Some(sound),Some(action)) if sound>=action=>"after_interaction",(Some(_),_)=>"on_load",_ if measured&&report["completed"]==true=>"no_sound_observed",_=>"unknown"});
    report["status"]=json!(if report["console_error_count"].as_u64().unwrap_or(0)>0||report["audio"]["nonfinite_samples"].as_u64().unwrap_or(0)>0||report["load_error"].is_string(){"fail"}else if report["completed"]==true&&measured&&report["console_dropped"].as_u64().unwrap_or(0)==0&&report["modified"]!=true{"pass"}else{"incomplete"});
}
pub(crate) fn summary(report:&Value)->Value{let mut result=report.clone();for key in ["console","interactions"]{result.as_object_mut().unwrap().remove(key);}result}

#[cfg(not(target_family="wasm"))]
pub(crate) fn result_directory(storage:&std::path::Path)->std::path::PathBuf{
    if let Some(path)=std::env::var_os("GPUI_PD_HELP_RESULTS_DIR"){return path.into();}
    #[cfg(not(target_os="android"))]
    if let Some(path)=std::env::var_os("LOCALAPPDATA").or_else(||std::env::var_os("XDG_DATA_HOME")).or_else(||std::env::var_os("HOME").map(|p|std::path::PathBuf::from(p).join(".local/share").into_os_string())){return std::path::PathBuf::from(path).join("gpui-pd/help-auditions");}
    storage.join("help-auditions")
}
#[cfg(not(target_family="wasm"))]
pub(crate) fn read_results(directory:&std::path::Path)->Vec<Value>{
    std::fs::read_dir(directory).into_iter().flatten().filter_map(Result::ok).filter(|e|e.path().extension().is_some_and(|v|v=="json")&&e.metadata().is_ok_and(|m|m.len()<16*1024*1024)).filter_map(|e|std::fs::read_to_string(e.path()).ok()).filter_map(|s|serde_json::from_str::<Value>(&s).ok()).filter(|r|r["kind"]=="help-audition"&&r["id"].is_string()).map(|r|summary(&r)).collect()
}
#[cfg(not(target_family="wasm"))]
pub(crate) fn save_result(directory:&std::path::Path,mut report:Value,audio:Option<Audio>)->Result<Value,String>{
    use std::hash::{Hash,Hasher};
    let id=report["id"].as_str().ok_or("Missing help id")?;
    let platform=report["platform"].as_str().filter(|p|["native","android","wasm"].contains(p)).ok_or("Invalid platform")?;
    let mut hash=std::collections::hash_map::DefaultHasher::new();id.hash(&mut hash);
    let readable:String=id.chars().take(64).map(|c|if c.is_ascii_alphanumeric()||"-_.~".contains(c){c}else{'_'}).collect();
    let stem=format!("{readable}-{:016x}.{platform}{}{}",hash.finish(),if report["audit_mode"]=="isolated_realtime"{".baseline"}else{""},if report["completed"]==true||report["load_error"].is_string()||report["console_error_count"].as_u64().unwrap_or(0)>0{""}else{".incomplete"});
    std::fs::create_dir_all(directory).map_err(|e|e.to_string())?;
    if let Some(audio)=audio.filter(|_|report["loaded"]==true){
        report["audio"]=audio.metadata();let path=directory.join(format!("{stem}.wav"));
        std::fs::write(&path,audio.wav()).map_err(|e|e.to_string())?;
        report["audio"]["path"]=json!(path.to_string_lossy());report["audio"]["filename"]=json!(format!("{stem}.wav"));
    }
    classify(&mut report);report["saved"]=json!(true);
    let path=directory.join(format!("{stem}.json"));report["report_path"]=json!(path.to_string_lossy());
    let temporary=path.with_extension("json.tmp");std::fs::write(&temporary,serde_json::to_vec_pretty(&report).unwrap()).map_err(|e|e.to_string())?;
    std::fs::rename(&temporary,&path).map_err(|e|e.to_string())?;
    // Development hosts can also update the app-owned source metadata directly.
    // Published apps keep a persistent overlay in their application data directory.
    if let Some(path)=std::env::var_os("GPUI_PD_HELP_METADATA_FILE"){
        let path=std::path::PathBuf::from(path);
        let mut metadata:Value=serde_json::from_slice(&std::fs::read(&path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        if let Some(entry)=metadata["entries"].as_array_mut().and_then(|rows|rows.iter_mut().find(|row|row["id"]==report["id"]&&row["source_sha256"]==report["source_sha256"])){
            if !entry["sound_tests"].is_object(){entry["sound_tests"]=json!({});}
            if report["modified"]!=true&&matches!(report["sound_behavior"].as_str(),Some("on_load"|"after_interaction")){let platform=report["platform"].as_str().unwrap();entry["sound_tests"][platform]=summary(&report);}
            if !entry["audition_tests"].is_object(){entry["audition_tests"]=json!({});}
            let platform=report["platform"].as_str().unwrap();if entry["audition_tests"][platform]["completed"]!=true||report["completed"]==true||report["status"]=="fail"{entry["audition_tests"][platform]=summary(&report);}
            if platform=="native"&&report["modified"]!=true&&report["sound_behavior"]!="unknown"{entry["sound_behavior"]=if report["sound_behavior"]=="no_sound_observed"&&entry["sound_tests"][platform]["sound_behavior"].is_string(){entry["sound_tests"][platform]["sound_behavior"].clone()}else{report["sound_behavior"].clone()};entry["sound_evidence"]=json!("Captured timed native audition; see audition test scope, console and WAV evidence.");}
            let temporary=path.with_extension("json.tmp");std::fs::write(&temporary,serde_json::to_vec_pretty(&metadata).unwrap()).map_err(|e|e.to_string())?;std::fs::rename(temporary,path).map_err(|e|e.to_string())?;
        }
    }
    Ok(report)
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn audio_wav_and_nonfinite_evidence(){let mut a=Audio::new(48000,1);a.push([0.25,f32::NAN]);let bytes=a.wav();assert_eq!(&bytes[..4],b"RIFF");assert_eq!(bytes.len(),48);assert_eq!(a.metadata()["nonfinite_samples"],1);assert_eq!(a.metadata()["frames"],1);}
    #[test]fn silence_is_an_observation_and_partial_runs_stay_incomplete(){let mut r=json!({"completed":true,"console_error_count":0,"console_dropped":0,"audio":{"frames":48000,"nonfinite_samples":0}});classify(&mut r);assert_eq!(r["sound_behavior"],"no_sound_observed");assert_eq!(r["status"],"pass");r["completed"]=json!(false);classify(&mut r);assert_eq!(r["sound_behavior"],"unknown");assert_eq!(r["status"],"incomplete");r["audio"]["first_signal_ms"]=json!(200);r["interactions"]=json!([{"at_unix_ms":100}]);classify(&mut r);assert_eq!(r["sound_behavior"],"after_interaction");r["console_error_count"]=json!(1);classify(&mut r);assert_eq!(r["status"],"fail");}
    #[test]fn console_counts_survive_storage_limits_and_repeated_errors(){let mut c=Console::default();for _ in 0..10002{c.push("error: repeated\n");}assert_eq!(c.messages,10002);assert_eq!(c.errors,10002);assert_eq!(c.lines.len(),10000);assert_eq!(c.dropped,2);}
}
