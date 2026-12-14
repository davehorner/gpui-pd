//! Opt-in help downloads. Catalog first; patch/media packs only on opening help.
use std::{io::Read,path::{Path,PathBuf}};
use serde_json::{Value,json};
use sha2::{Digest,Sha256};
pub(crate) struct Bundle{pub manifest:Value,pub bytes:Vec<u8>,pub examples:Vec<crate::library::Example>,pub metadata:String}
const LIMIT:u64=64*1024*1024;
fn pin()->Value{serde_json::from_str(include_str!("../help-release.json")).expect("Pinned help release")}
fn cache()->PathBuf{
    if let Some(path)=std::env::var_os("GPUI_PD_HELP_CACHE"){return path.into();}
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).or_else(||std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from)).unwrap_or_else(||std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(".cache")).join("gpui-pd/pd-help")
}
fn obtain(record:&Value)->Result<Vec<u8>,String>{
    let digest=record["sha256"].as_str().ok_or("Missing help hash")?;
    if digest.len()!=64||!digest.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Invalid help hash".into());}
    let size=record["bytes"].as_u64().filter(|n|*n<=LIMIT).ok_or("Invalid help size")?;
    let root=cache();std::fs::create_dir_all(&root).map_err(|e|e.to_string())?;
    let path=root.join(digest);
    let alternate=if record["file"]=="catalog.json"{root.join("catalog.json")}else{root.join("packs").join(format!("{digest}.zip"))};
    let verify=|data:&[u8]|data.len() as u64==size&&format!("{:x}",Sha256::digest(data))==digest;
    let existing=if path.is_file(){Some(&path)}else if alternate.is_file(){Some(&alternate)}else{None};
    if let Some(existing)=existing{let data=std::fs::read(existing).map_err(|e|e.to_string())?;return if verify(&data){Ok(data)}else{Err("Cached help hash mismatch".into())};}
    if std::env::var_os("GPUI_PD_HELP_OFFLINE").is_some(){return Err("Help is not cached; fetch the pinned release first".into());}
    let url=record["url"].as_str().filter(|u|u.starts_with("https://github.com/davehorner/pd-help/releases/download/")).ok_or("Unexpected help download URL")?;
    let client=help_http::blocking::Client::builder().timeout(std::time::Duration::from_secs(45)).user_agent("gpui-pd help loader").build().map_err(|e|e.to_string())?;
    let response=client.get(url).send().and_then(|r|r.error_for_status()).map_err(|e|e.to_string())?;
    let mut data=Vec::new();response.take(size+1).read_to_end(&mut data).map_err(|e|e.to_string())?;
    if !verify(&data){return Err("Downloaded help hash/size mismatch".into());}
    let temp=root.join(format!("{digest}-{}.tmp",std::process::id()));std::fs::write(&temp,&data).map_err(|e|e.to_string())?;
    if path.exists(){let _=std::fs::remove_file(&temp);}else{std::fs::rename(&temp,&path).map_err(|e|e.to_string())?;}
    Ok(data)
}
pub(crate) fn load_selected()->Result<Bundle,String>{
    let pin=pin();let data=obtain(&pin["catalog"])?;let catalog:Value=serde_json::from_slice(&data).map_err(|e|e.to_string())?;
    if catalog["version"]!=pin["version"]{return Err("Help catalog version mismatch".into());}
    let examples:Vec<crate::library::Example>=serde_json::from_value(catalog["examples"].clone()).map_err(|e|e.to_string())?;
    let ids=examples.iter().map(|e|e.id.as_str()).collect::<std::collections::BTreeSet<_>>();
    let mut metadata=catalog["metadata"].clone();metadata["entries"]=Value::Array(metadata["entries"].as_array().ok_or("Missing help metadata")?.iter().filter(|e|ids.contains(e["id"].as_str().unwrap_or(""))).cloned().collect());
    Ok(Bundle{manifest:json!({"examples":examples,"files":[]}),bytes:vec![],examples,metadata:metadata.to_string()})
}
fn valid_path(path:&str)->bool{!path.is_empty()&&!path.contains('\\')&&!path.contains(':')&&!Path::new(path).is_absolute()&&Path::new(path).components().all(|c|matches!(c,std::path::Component::Normal(_)))}
pub(crate) fn load_for(example:&crate::library::Example)->Result<Bundle,String>{
    let library=if example.id.starts_with("pd-help-"){"vanilla"}else if example.id.starts_with("else-help-"){"else"}else if example.id.starts_with("cyclone-help-"){"cyclone"}else{return Err("Not a help example".into());};
    load_library(library)
}
pub(crate) fn load_library(library:&str)->Result<Bundle,String>{
    let pin=pin();let data=obtain(&pin["packs"][library])?;
    let mut archive=help_zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e|e.to_string())?;
    if archive.len()>10000{return Err("Too many help members".into());}
    let mut total=0u64;
    for i in 0..archive.len(){let file=archive.by_index(i).map_err(|e|e.to_string())?;total=total.checked_add(file.size()).ok_or("Help size overflow")?;if total>LIMIT||!valid_path(file.name()){return Err("Unsafe help archive".into());}}
    let mut read=|name:&str|->Result<Vec<u8>,String>{let mut out=vec![];archive.by_name(name).map_err(|e|e.to_string())?.take(LIMIT+1).read_to_end(&mut out).map_err(|e|e.to_string())?;if out.len() as u64>LIMIT{return Err("Help member exceeds limit".into());}Ok(out)};
    let manifest:Value=serde_json::from_slice(&read("manifest.json")?).map_err(|e|e.to_string())?;
    if manifest["version"]!=pin["version"]||manifest["library"]!=library{return Err("Help manifest mismatch".into());}
    let mut bytes=vec![];let mut files=vec![];
    for file in manifest["files"].as_array().ok_or("Missing help files")?{
        let path=file["path"].as_str().filter(|p|valid_path(p)).ok_or("Invalid help path")?;let content=read(&format!("assets/{path}"))?;
        if content.len() as u64!=file["bytes"].as_u64().unwrap_or(u64::MAX)||format!("{:x}",Sha256::digest(&content))!=file["sha256"].as_str().unwrap_or(""){return Err("Help companion hash mismatch".into());}
        files.push(json!({"path":format!("/pd/{path}"),"offset":bytes.len(),"length":content.len()}));bytes.extend_from_slice(&content);
    }
    let metadata=String::from_utf8(read("metadata.json")?).map_err(|e|e.to_string())?;
    Ok(Bundle{manifest:json!({"examples":[],"files":files}),bytes,examples:vec![],metadata})
}
#[cfg(test)]mod tests{#[test]fn paths_cannot_escape_the_help_mount(){for p in ["../x","/tmp/x","C:/x","x\\y","a/../b",""]{assert!(!super::valid_path(p));}assert!(super::valid_path("extensions/else/Help/a.pd"));}}
