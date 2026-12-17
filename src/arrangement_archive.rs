//! Native portable arrangement archives. Extraction never follows archive paths outside a fresh cache.
use std::{collections::BTreeMap,path::{Path},io::{Read,Write}};
use crate::arrangement::Arrangement;
const LIMIT:u64=512*1024*1024;
pub(crate) fn save(path:&Path,arrangement:&Arrangement)->Result<(),String>{
 arrangement.validate()?;let destination=std::path::absolute(path).map_err(|e|e.to_string())?;let mut files=BTreeMap::new();
 for folder in &arrangement.folders{if let Some(context)=&folder.context{for(name,bytes)in crate::patch_folder::files(Path::new(context))?{if std::path::absolute(Path::new(context).join(&name)).map_err(|e|e.to_string())?==destination{continue;}files.insert(format!("arrangement/assets/{}/{name}",folder.id),bytes);}}}
 files.insert("arrangement/arrangement.json".into(),serde_json::to_vec_pretty(&arrangement.portable()).map_err(|e|e.to_string())?);
 for pane in &arrangement.panes{for(i,d)in pane.documents.iter().enumerate(){files.insert(format!("arrangement/documents/{}/{i}/{}",pane.key,d.name),d.source.as_bytes().to_vec());}}
 let total=files.values().map(|v|v.len()as u64).sum::<u64>();if total>LIMIT{return Err("Arrangement exceeds the 512 MiB export limit".into());}
 let temporary=path.with_file_name(format!(".pd-arrangement-{}-{}.tmp",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 let result=(||{let file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary).map_err(|e|e.to_string())?;let mut zip=help_zip::ZipWriter::new(file);
  let options=help_zip::write::SimpleFileOptions::default().compression_method(help_zip::CompressionMethod::Stored);
  for(name,bytes)in files{zip.start_file(name,options).map_err(|e|e.to_string())?;zip.write_all(&bytes).map_err(|e|e.to_string())?;}
  zip.finish().map_err(|e|e.to_string())?.sync_all().map_err(|e|e.to_string())?;
  std::fs::rename(&temporary,path).map_err(|e|e.to_string())
 })();if result.is_err(){let _=std::fs::remove_file(temporary);}result
}
pub(crate) fn open(path:&Path)->Result<Arrangement,String>{
 let file=std::fs::File::open(path).map_err(|e|e.to_string())?;let mut zip=help_zip::ZipArchive::new(file).map_err(|e|e.to_string())?;
 if zip.len()>20000{return Err("Too many arrangement files".into());}let mut files=BTreeMap::new();let mut total=0;
 for i in 0..zip.len(){let file=zip.by_index(i).map_err(|e|e.to_string())?;let name=file.name().map_err(|e|e.to_string())?.into_owned();if file.is_dir(){continue;}crate::patch_folder::relative(&name)?;
  if !name.starts_with("arrangement/")||file.unix_mode().is_some_and(|m|m&0o170000==0o120000){return Err("Invalid arrangement archive entry".into());}
  let remaining=LIMIT-total;if file.size()>remaining{return Err("Arrangement expands beyond 512 MiB".into());}let mut bytes=Vec::new();file.take(remaining+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;if bytes.len()as u64>remaining{return Err("Arrangement expands beyond 512 MiB".into());}total+=bytes.len()as u64;if files.insert(name,bytes).is_some(){return Err("Duplicate arrangement archive path".into());}
 }
 let mut arrangement:Arrangement=serde_json::from_slice(files.get("arrangement/arrangement.json").ok_or("Arrangement manifest is missing")?).map_err(|e|e.to_string())?;arrangement.validate()?;
 let directory=std::env::temp_dir().join(format!("gpui-pd-arrangement-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));std::fs::create_dir(&directory).map_err(|e|e.to_string())?;
 let result=(||{for(name,bytes)in files{if let Some(relative)=name.strip_prefix("arrangement/assets/"){let target=directory.join(crate::patch_folder::relative(relative)?);std::fs::create_dir_all(target.parent().unwrap()).map_err(|e|e.to_string())?;std::fs::write(target,bytes).map_err(|e|e.to_string())?;}}
  if arrangement.panes.iter().any(|p|p.documents.iter().any(|d|d.folder.is_none())){let id=arrangement.folders.iter().map(|f|f.id).max().unwrap_or(0).checked_add(1).ok_or("Invalid companion folder id")?;arrangement.folders.push(crate::arrangement::Folder{id,context:None});for pane in &mut arrangement.panes{for d in &mut pane.documents{if d.folder.is_none(){d.folder=Some(id);}}}}
  for folder in &mut arrangement.folders{let root=directory.join(folder.id.to_string());std::fs::create_dir_all(&root).map_err(|e|e.to_string())?;folder.context=Some(root.to_string_lossy().into_owned());}Ok(arrangement)
 })();if result.is_err(){let _=std::fs::remove_dir_all(&directory);}result
}

#[cfg(test)]mod tests{
 use super::*;use crate::arrangement::{Document,Folder,Pane};
 fn fixture()->(PathBuf,Arrangement){let root=std::env::temp_dir().join(format!("arrangement-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));std::fs::create_dir_all(root.join("assets/audio/nested")).unwrap();std::fs::write(root.join("assets/audio/nested/sample.wav"),[0,255,128,5]).unwrap();std::fs::write(root.join("assets/script.js"),"console.log('companion');").unwrap();
 let pane=|key,name:&str,source:&str|Pane{key,tag:format!("document-{key}"),selected:true,gain:0.25,muted:key==1,running:true,documents:vec![Document{id:format!("doc-{key}"),name:name.into(),source:source.into(),dirty:true,folder:Some(0),active:true}],controls:vec![]};
 let mut mixer=pane(9000000,"Session.pd","#N canvas 0 0 200 200 12;\n#X text 10 10 Custom session mixer;");mixer.documents[0].folder=None;
 let a=Arrangement{format:"gpui-pd-arrangement".into(),version:1,folders:vec![Folder{id:0,context:Some(root.join("assets").to_string_lossy().into())}],session_template:None,audio_routes:vec![crate::session_document::AudioRoute{document:0,title:"Saved direct part".into(),channels:[3,4],target:"session".into()}],panes:vec![pane(0,"Unsaved.pd","#N canvas 0 0 200 200 12;\n#X obj 20 20 osc~ 440;"),pane(1,"Unsaved.pd","#N canvas 0 0 200 200 12;\n#X obj 20 20 osc~ 660;"),mixer],active:1,master_volume:0.4,master_muted:false,layout:None};(root,a)
 }
 use std::path::PathBuf;
 #[test]fn archive_round_trip_preserves_unsaved_variants_shared_assets_and_mixer(){let(root,a)=fixture();let path=root.join("song.pdarr.zip");save(&path,&a).unwrap();let restored=open(&path).unwrap();assert_eq!(restored.panes.len(),3);assert_eq!(restored.panes[0].documents[0].source,a.panes[0].documents[0].source);assert_ne!(restored.panes[0].documents[0].source,restored.panes[1].documents[0].source);assert!(restored.panes[1].muted);assert_eq!(restored.master_volume,0.4);assert!(restored.panes[2].documents[0].source.contains("Custom session mixer"));let folder=std::path::Path::new(restored.folders[0].context.as_ref().unwrap());assert_eq!(std::fs::read(folder.join("audio/nested/sample.wav")).unwrap(),[0,255,128,5]);let raw=help_zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();assert_eq!(raw.file_names().map(Result::unwrap).filter(|n|n.ends_with("sample.wav")).count(),1);let mut updated=a.clone();updated.master_volume=0.2;save(&path,&updated).unwrap();assert_eq!(open(&path).unwrap().master_volume,0.2);let previous=std::fs::read(&path).unwrap();updated.version=999;assert!(save(&path,&updated).is_err());assert_eq!(std::fs::read(&path).unwrap(),previous);std::fs::remove_dir_all(root).unwrap();}
 #[test]fn invalid_metadata_and_archive_paths_do_not_replace_existing_work(){let(root,mut a)=fixture();a.version=999;assert!(save(&root.join("invalid.zip"),&a).is_err());let path=root.join("hostile.zip");let mut z=help_zip::ZipWriter::new(std::fs::File::create(&path).unwrap());z.start_file("arrangement/assets/0/../../escape",help_zip::write::SimpleFileOptions::default()).unwrap();z.write_all(b"escape").unwrap();z.finish().unwrap();assert!(open(&path).is_err());assert!(!root.join("escape").exists());std::fs::remove_dir_all(root).unwrap();}
}
