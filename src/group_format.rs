//! Content-addressed Group storage. Instance edits refer to immutable base-line identities.
use std::collections::{BTreeMap,BTreeSet};
use serde_json::{Value,json};
use sha2::{Digest,Sha256};
pub(crate) fn hash(bytes:&[u8])->String{Sha256::digest(bytes).iter().map(|byte|format!("{byte:02x}")).collect()}
fn lines(s:&str)->Vec<&str>{s.split_inclusive('\n').collect()}
fn identities(source:&str)->Vec<String>{let mut count=BTreeMap::new();lines(source).iter().map(|s|{let h=hash(s.as_bytes());let n=count.entry(h.clone()).or_insert(0);let id=format!("{}-{}",&h[..16],n);*n+=1;id}).collect()}
pub(crate) fn difference(base:&str,next:&str)->Value{
 let a=lines(base);let b=lines(next);let ids=identities(base);let mut edits=Vec::new();let(mut i,mut j)=(0,0);
 let mut positions:BTreeMap<&str,Vec<usize>>=BTreeMap::new();for(k,s)in a.iter().enumerate(){positions.entry(s).or_default().push(k);}
 while i<a.len()||j<b.len(){if i<a.len()&&j<b.len()&&a[i]==b[j]{i+=1;j+=1;continue;}
  let start=i;let mut inserted=Vec::new();let mut anchor=None;
  while j<b.len(){if let Some(k)=positions.get(b[j]).and_then(|v|v.iter().copied().find(|k|*k>=i)){anchor=Some(k);break;}inserted.push(b[j]);j+=1;}
  i=anchor.unwrap_or(a.len());edits.push(json!({"after":if start==0{None}else{Some(&ids[start-1])},"remove":ids[start..i],"insert":inserted}));
 }
 Value::Array(edits)
}
pub(crate) fn apply(base:&str,delta:&Value)->Result<String,String>{
 let mut rows=identities(base).into_iter().zip(lines(base).into_iter().map(str::to_owned)).collect::<Vec<_>>();
 for(n,edit)in delta.as_array().ok_or("Invalid instance differences")?.iter().enumerate(){let start=if edit["after"].is_null(){0}else{rows.iter().position(|r|Some(r.0.as_str())==edit["after"].as_str()).ok_or("Unknown difference anchor")?+1};
  let removed=edit["remove"].as_array().ok_or("Invalid removals")?;if start+removed.len()>rows.len()||rows[start..start+removed.len()].iter().zip(removed).any(|(r,id)|id.as_str()!=Some(r.0.as_str())){return Err("Base patch does not match instance differences".into());}
  let inserted=edit["insert"].as_array().ok_or("Invalid insertions")?.iter().enumerate().map(|(k,s)|Ok((format!("new-{n}-{k}"),s.as_str().ok_or("Invalid inserted source")?.to_owned()))).collect::<Result<Vec<_>,String>>()?;
  rows.splice(start..start+removed.len(),inserted);
 }Ok(rows.into_iter().map(|(_,s)|s).collect())
}
pub(crate) struct Encoded{pub manifest:Value,pub blobs:BTreeMap<String,Vec<u8>>}
pub(crate) fn encode(mut workspace:Value,bases:&BTreeMap<String,String>,assets:&BTreeMap<String,Vec<u8>>,delivered:&BTreeMap<String,Vec<u8>>,id:&str,name:&str)->Result<Encoded,String>{
 let available=delivered.iter().map(|(p,b)|(hash(b),p.clone())).collect::<BTreeMap<_,_>>();let mut blobs=BTreeMap::new();let mut records=BTreeMap::new();
 let mut store=|bytes:&[u8]|{let sha=hash(bytes);let value=if let Some(path)=available.get(&sha){json!({"sha256":sha,"delivered":path})}else{blobs.entry(sha.clone()).or_insert_with(||bytes.to_vec());json!({"sha256":sha,"blob":format!("assets/{sha}")})};value};
 for pane in workspace["panes"].as_array_mut().ok_or("Missing Group panes")?{for doc in pane["documents"].as_array_mut().ok_or("Missing Group instances")?{
  let source=doc.as_object_mut().ok_or("Invalid instance")?.remove("source").ok_or("Missing instance source")?.as_str().ok_or("Missing instance source")?.to_owned();let base=bases.get(doc["id"].as_str().unwrap_or("")).unwrap_or(&source);let sha=hash(base.as_bytes());records.entry(sha.clone()).or_insert_with(||store(base.as_bytes()));
  doc["base"]=json!(sha);doc["differences"]=difference(base,&source);doc["source_sha256"]=json!(hash(source.as_bytes()));
 }}
 let mut companions=BTreeMap::new();for(path,bytes)in assets{crate::patch_folder::relative(path)?;companions.insert(path.clone(),store(bytes));}
 for folder in workspace["folders"].as_array_mut().ok_or("Missing companion folders")?{folder.as_object_mut().ok_or("Invalid folder")?.remove("context");}
 Ok(Encoded{manifest:json!({"format":"pd-group","version":1,"id":id,"name":name,"workspace":workspace,"bases":records,"companions":companions}),blobs})
}
pub(crate) fn decode(manifest:&Value,blobs:&BTreeMap<String,Vec<u8>>,delivered:&BTreeMap<String,Vec<u8>>)->Result<(Value,BTreeMap<String,Vec<u8>>,BTreeMap<String,String>),String>{
 if manifest["format"]!="pd-group"||manifest["version"]!=1||manifest["id"].as_str().is_none()||manifest["name"].as_str().is_none(){return Err("Unsupported pd-group.json".into());}
 let available=delivered.values().map(|b|(hash(b),b)).collect::<BTreeMap<_,_>>();
 let resolve=|r:&Value|->Result<Vec<u8>,String>{let sha=r["sha256"].as_str().ok_or("Missing asset hash")?;let bytes=if let Some(path)=r["blob"].as_str(){crate::patch_folder::relative(path)?;blobs.get(path).ok_or_else(||format!("Missing Group asset {path}"))?}else{available.get(sha).copied().ok_or_else(||format!("Missing delivered asset {} ({sha})",r["delivered"].as_str().unwrap_or("unknown")))?};if hash(bytes)!=sha{return Err("Group asset checksum failed".into());}Ok(bytes.clone())};
 let mut bases=BTreeMap::new();for(sha,record)in manifest["bases"].as_object().ok_or("Missing Group bases")?{let source=String::from_utf8(resolve(record)?).map_err(|_|"Invalid base patch encoding")?;if hash(source.as_bytes())!=*sha{return Err("Base patch hash mismatch".into());}bases.insert(sha.clone(),source);}
 let mut workspace=manifest["workspace"].clone();let mut member_bases=BTreeMap::new();let mut ids=BTreeSet::new();
 for pane in workspace["panes"].as_array_mut().ok_or("Missing panes")?{for doc in pane["documents"].as_array_mut().ok_or("Missing documents")?{let id=doc["id"].as_str().ok_or("Missing instance ID")?.to_owned();if !ids.insert(id.clone()){return Err("Duplicate instance ID".into());}let base=bases.get(doc["base"].as_str().ok_or("Missing base ID")?).ok_or("Unknown Group base")?;let source=apply(base,&doc["differences"])?;if Some(hash(source.as_bytes()).as_str())!=doc["source_sha256"].as_str(){return Err("Instance source checksum failed".into());}member_bases.insert(id,base.clone());doc["source"]=json!(source);for key in ["base","differences","source_sha256"]{doc.as_object_mut().unwrap().remove(key);}}}
 let mut files=BTreeMap::new();for(path,record)in manifest["companions"].as_object().ok_or("Missing companions")?{crate::patch_folder::relative(path)?;files.insert(path.clone(),resolve(record)?);}
 Ok((workspace,files,member_bases))
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn hashes_keep_the_portable_sha256_encoding(){assert_eq!(hash(b""),"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");assert_eq!(hash(b"abc"),"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");}
 #[test]fn differences_survive_insert_delete_reorder_and_unicode(){for(a,b)in [("a\nb\nc\n","a\nnew\nc\n"),("a\nb\nc","c\na\nb"),("same\nsame\n","same\n"),("","new"),("a",""),("é\n","é\nx\n")]{assert_eq!(apply(a,&difference(a,b)).unwrap(),b);}}
}
