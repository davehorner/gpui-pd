//! Native Group folders and ZIPs use exactly the same pd-group.json and content store.
use std::{collections::BTreeMap,path::{Path,PathBuf},io::{Read,Write}};
use serde_json::Value;
use crate::group_format::{self,Encoded};
pub(crate) type Files=BTreeMap<String,Vec<u8>>;
const LIMIT:u64=512*1024*1024;
pub(crate) fn write(path:&Path,encoded:&Encoded,zip:bool)->Result<(),String>{
 let mut files=encoded.blobs.iter().map(|(sha,b)|(format!("assets/{sha}"),b.clone())).collect::<Files>();files.insert("pd-group.json".into(),serde_json::to_vec_pretty(&encoded.manifest).map_err(|e|e.to_string())?);
 if files.values().map(|b|b.len()as u64).sum::<u64>()>LIMIT{return Err("Group exceeds 512 MiB".into());}
 if zip{let temporary=path.with_extension(format!("{}-{}.tmp",std::process::id(),nonce()));let result=(||{let mut z=help_zip::ZipWriter::new(std::fs::File::create(&temporary).map_err(|e|e.to_string())?);for(p,b)in &files{z.start_file(format!("group/{p}"),help_zip::write::SimpleFileOptions::default().compression_method(help_zip::CompressionMethod::Stored)).map_err(|e|e.to_string())?;z.write_all(b).map_err(|e|e.to_string())?;}z.finish().map_err(|e|e.to_string())?.sync_all().map_err(|e|e.to_string())?;std::fs::rename(&temporary,path).map_err(|e|e.to_string())})();if result.is_err(){let _=std::fs::remove_file(temporary);}return result;}
 if path.exists()&&!path.join("pd-group.json").is_file(){return Err("Choose a new folder or an existing Pd Group folder".into());}std::fs::create_dir_all(path).map_err(|e|e.to_string())?;
 for(p,b)in files.iter().filter(|(p,_)|p.as_str()!="pd-group.json"){let target=path.join(crate::patch_folder::relative(p)?);if target.exists(){if std::fs::read(&target).map_err(|e|e.to_string())?!=*b{return Err("Existing Group asset checksum failed".into());}continue;}std::fs::create_dir_all(target.parent().unwrap()).map_err(|e|e.to_string())?;std::fs::write(target,b).map_err(|e|e.to_string())?;}
 let temporary=path.join(format!(".pd-group-{}.tmp",nonce()));std::fs::write(&temporary,&files["pd-group.json"]).map_err(|e|e.to_string())?;std::fs::rename(temporary,path.join("pd-group.json")).map_err(|e|e.to_string())
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn javascript_zip_native_directory_and_zip_roundtrip(){
  let fixture=Path::new("target/group-codec-tests/javascript.pd-group.zip");
  let base="#N canvas 0 0 400 300 12;\n#X obj 20 20 osc~ 440;\n";
  let pane=|key:u64,source:&str|serde_json::json!({"key":key,"tag":format!("instance-{key}"),"selected":true,"gain":if key==1{0.25}else{0.5},"muted":key==2,"running":false,"controls":[],"documents":[{"id":format!("instance-{key}"),"name":"main.pd","source":source,"dirty":true,"folder":key-1,"active":true}]});
  let expected=serde_json::json!({"format":"gpui-pd-arrangement","version":1,"folders":[{"id":0},{"id":1}],"panes":[pane(1,base),pane(2,&base.replace("440","660"))],"active":2,"master_volume":0.3,"master_muted":true,"layout":null});
  let initial_bases=BTreeMap::from([("instance-1".into(),base.into()),("instance-2".into(),base.into())]);let initial_assets=Files::from([("0/audio/nested/hit.wav".into(),vec![0,255,128,5]),("1/audio/nested/hit.wav".into(),vec![0,255,128,5]),("1/edited.wav".into(),vec![0,255,128,7])]);let initial=group_format::encode(expected.clone(),&initial_bases,&initial_assets,&Files::new(),"test-group","Duplicate voices").unwrap();
  let(m,blobs)=if fixture.is_file(){read(fixture).unwrap()}else{(initial.manifest,initial.blobs.into_iter().map(|(k,v)|(format!("assets/{k}"),v)).collect())};let(w,assets,bases)=group_format::decode(&m,&blobs,&Files::new()).unwrap();
  assert_eq!(w["panes"],expected["panes"]);assert_eq!(bases.len(),2);assert_eq!(m["bases"].as_object().unwrap().len(),1);assert_eq!(blobs.len(),3);assert_eq!(assets["0/audio/nested/hit.wav"],assets["1/audio/nested/hit.wav"]);
  let encoded=group_format::encode(w,&bases,&assets,&Files::new(),"test-group","Duplicate voices").unwrap();assert_eq!(m,encoded.manifest);
  let root=std::env::temp_dir().join(format!("pd-group-test-{}",nonce()));let folder=root.join("saved");std::fs::create_dir_all(&root).unwrap();write(&folder,&encoded,false).unwrap();let blob=folder.join(format!("assets/{}",encoded.blobs.keys().next().unwrap()));let modified=std::fs::metadata(&blob).unwrap().modified().unwrap();write(&folder,&encoded,false).unwrap();assert_eq!(modified,std::fs::metadata(&blob).unwrap().modified().unwrap());
  for path in [&folder,&folder.join("pd-group.json")]{let(a,b,_)=open(path,&Files::new()).unwrap();assert_eq!(a.panes.len(),2);assert_eq!(b,bases);let companion=PathBuf::from(a.folders[0].context.as_ref().unwrap()).join("audio/nested/hit.wav");assert_eq!(std::fs::read(companion).unwrap(),assets["0/audio/nested/hit.wav"]);}
  let zip=root.join("native.pd-group.zip");write(&zip,&encoded,true).unwrap();assert_eq!(read(&zip).unwrap().0,m);assert_eq!(open(&zip,&Files::new()).unwrap().0.panes.len(),2);
  let delivered=Files::from([("/pd/base.pd".into(),bases.values().next().unwrap().as_bytes().to_vec()),("/pd/hit.wav".into(),assets["0/audio/nested/hit.wav"].clone())]);let thin=group_format::encode(expected,&bases,&assets,&delivered,"test-group","Duplicate voices").unwrap();assert_eq!(thin.blobs.len(),1);let files=thin.blobs.iter().map(|(k,v)|(format!("assets/{k}"),v.clone())).collect();assert!(group_format::decode(&thin.manifest,&files,&Files::new()).unwrap_err().contains("Missing delivered asset"));assert!(group_format::decode(&thin.manifest,&files,&delivered).is_ok());
  std::fs::create_dir_all("target/group-codec-tests").unwrap();write(Path::new("target/group-codec-tests/native.pd-group.zip"),&encoded,true).unwrap();
 }
}
fn nonce()->u128{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()}
pub(crate) fn read(path:&Path)->Result<(Value,Files),String>{
 let mut files=Files::new();if path.is_dir()||path.file_name().is_some_and(|n|n=="pd-group.json"){let root=if path.is_dir(){path}else{path.parent().ok_or("Missing Group directory")?};for(p,b)in crate::patch_folder::files(root)?{if p=="pd-group.json"||p.starts_with("assets/"){files.insert(p,b);}}}
 else{let mut z=help_zip::ZipArchive::new(std::fs::File::open(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;if z.len()>20000{return Err("Too many Group files".into());}let mut total=0;for i in 0..z.len(){let f=z.by_index(i).map_err(|e|e.to_string())?;if f.is_dir(){continue;}let name=f.name().map_err(|e|e.to_string())?.strip_prefix("group/").ok_or("Invalid Group ZIP root")?.to_owned();crate::patch_folder::relative(&name)?;if f.unix_mode().is_some_and(|m|m&0o170000==0o120000)||f.size()>LIMIT-total{return Err("Unsafe or oversized Group entry".into());}let mut bytes=Vec::new();f.take(LIMIT-total+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;total+=bytes.len()as u64;if total>LIMIT||files.insert(name,bytes).is_some(){return Err("Oversized or duplicate Group entry".into());}}}
 let manifest=serde_json::from_slice(files.get("pd-group.json").ok_or("pd-group.json is missing")?).map_err(|e|e.to_string())?;files.remove("pd-group.json");Ok((manifest,files))
}
pub(crate) fn open(path:&Path,delivered:&Files)->Result<(crate::arrangement::Arrangement,BTreeMap<String,String>,Value),String>{
 let(m,blobs)=read(path)?;let(w,assets,bases)=group_format::decode(&m,&blobs,delivered)?;let mut a:crate::arrangement::Arrangement=serde_json::from_value(w).map_err(|e|e.to_string())?;a.validate()?;
 let root=std::env::temp_dir().join(format!("gpui-pd-group-{}-{}",std::process::id(),nonce()));std::fs::create_dir(&root).map_err(|e|e.to_string())?;
 for(p,b)in assets{let target=root.join(crate::patch_folder::relative(&p)?);std::fs::create_dir_all(target.parent().unwrap()).map_err(|e|e.to_string())?;std::fs::write(target,b).map_err(|e|e.to_string())?;}
 let empty=a.folders.iter().map(|f|f.id).max().unwrap_or(0).checked_add(1).ok_or("Invalid folder ID")?;
 if a.panes.iter().any(|p|p.documents.iter().any(|d|d.folder.is_none())){a.folders.push(crate::arrangement::Folder{id:empty,context:None});for p in &mut a.panes{for d in &mut p.documents{if d.folder.is_none(){d.folder=Some(empty);}}}}
 for f in &mut a.folders{let directory:PathBuf=root.join(f.id.to_string());std::fs::create_dir_all(&directory).map_err(|e|e.to_string())?;f.context=Some(directory.to_string_lossy().into());}Ok((a,bases,m))
}
