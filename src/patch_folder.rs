//! Lossless folder snapshots. Files are opaque bytes; only the active patch is replaced.
use std::{collections::BTreeMap,path::{Component,Path,PathBuf}};
pub(crate) fn relative(name:&str)->Result<PathBuf,String>{
 let path=Path::new(name);
 if name.split('/').any(|p|p.is_empty()||p=="."||p=="..")||name.contains(['\\',':'])||!path.components().all(|c|matches!(c,Component::Normal(_))){return Err(format!("Invalid companion path: {name}"));}
 Ok(path.to_path_buf())
}
pub(crate) fn files(root:&Path)->Result<BTreeMap<String,Vec<u8>>,String>{
 fn walk(root:&Path,dir:&Path,out:&mut BTreeMap<String,Vec<u8>>)->Result<(),String>{
  for entry in std::fs::read_dir(dir).map_err(|e|e.to_string())?{
   let entry=entry.map_err(|e|e.to_string())?;let kind=entry.file_type().map_err(|e|e.to_string())?;
   if kind.is_symlink(){return Err(format!("Cannot export symbolic link: {}",entry.path().display()));}
   if kind.is_dir(){walk(root,&entry.path(),out)?;}else if kind.is_file(){
    let path=entry.path();let name=path.strip_prefix(root).unwrap().to_str().ok_or("Companion filename is not UTF-8")?.replace('\\',"/");relative(&name)?;
    out.insert(name,std::fs::read(path).map_err(|e|e.to_string())?);
   }else{return Err("Patch folders may contain only regular files and directories".into());}
  }Ok(())
 }
 let mut files=BTreeMap::new();walk(root,root,&mut files)?;Ok(files)
}
pub(crate) fn snapshot(root:Option<&Path>,name:&str,source:&str)->Result<BTreeMap<String,Vec<u8>>,String>{
 relative(name)?;if name.contains('/'){return Err("Patch filename must not contain a directory".into());}
 let mut files=if let Some(root)=root{files(root)?}else{BTreeMap::new()};files.insert(name.into(),source.as_bytes().to_vec());Ok(files)
}
pub(crate) fn write_new(destination:&Path,files:&BTreeMap<String,Vec<u8>>)->Result<(),String>{
 for name in files.keys(){relative(name)?;}
 // A new directory avoids overwriting companion files in an existing project.
 std::fs::create_dir(destination).map_err(|e|format!("Choose a new folder: {e}"))?;
 for(name,bytes)in files{let path=destination.join(relative(name)?);std::fs::create_dir_all(path.parent().unwrap()).map_err(|e|e.to_string())?;std::fs::write(path,bytes).map_err(|e|e.to_string())?;}
 Ok(())
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn nested_companions_round_trip_with_live_source(){
  let base=std::env::temp_dir().join(format!("pd-folder-test-{}",std::process::id()));let _=std::fs::remove_dir_all(&base);let root=base.join("original");std::fs::create_dir_all(root.join("audio/drums")).unwrap();std::fs::create_dir_all(root.join("voices")).unwrap();
  std::fs::write(root.join("main.pd"),"old patch").unwrap();std::fs::write(root.join("voices/voice.pd"),"#N canvas 0 0 100 100 12;").unwrap();let bytes=vec![0,255,128,5];std::fs::write(root.join("audio/drums/hit.wav"),&bytes).unwrap();std::fs::write(root.join("onload.js"),"pd.command('start');").unwrap();std::fs::write(root.join("tour.assist.json"),"{}").unwrap();
  let files=snapshot(Some(&root),"main.pd","#N canvas 0 0 500 300 12;").unwrap();let target=base.join("export");write_new(&target,&files).unwrap();
  assert_eq!(std::fs::read(target.join("audio/drums/hit.wav")).unwrap(),bytes);assert_eq!(std::fs::read(target.join("voices/voice.pd")).unwrap(),files["voices/voice.pd"]);assert_eq!(std::fs::read_to_string(target.join("main.pd")).unwrap(),"#N canvas 0 0 500 300 12;");assert_eq!(std::fs::read_to_string(root.join("main.pd")).unwrap(),"old patch");assert!(write_new(&target,&files).is_err());std::fs::remove_dir_all(base).unwrap();
 }
 #[test]fn rejects_absolute_and_parent_paths(){for name in ["../secret","/tmp/file","C:/file","a/../../file","a\\file",""]{assert!(relative(name).is_err(),"{name}");}}
}
