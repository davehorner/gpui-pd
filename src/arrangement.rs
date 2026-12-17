//! Versioned, portable multi-document arrangement metadata.
use serde::{Deserialize,Serialize};
#[derive(Clone,Serialize,Deserialize)]pub(crate) struct Folder{pub id:u32,#[serde(default,skip_serializing_if="Option::is_none")]pub context:Option<String>}
#[derive(Clone,Serialize,Deserialize)]pub(crate) struct Document{pub id:String,pub name:String,pub source:String,pub dirty:bool,pub folder:Option<u32>,pub active:bool}
#[derive(Clone,Serialize,Deserialize)]pub(crate) struct Pane{pub key:u64,pub tag:String,pub selected:bool,pub gain:f32,pub muted:bool,pub running:bool,pub documents:Vec<Document>,#[serde(default)]pub controls:Vec<serde_json::Value>}
#[derive(Clone,Serialize,Deserialize)]pub(crate) struct Arrangement{pub format:String,pub version:u32,pub folders:Vec<Folder>,pub panes:Vec<Pane>,#[serde(default)]pub session_template:Option<String>,#[serde(default)]pub audio_routes:Vec<crate::session_document::AudioRoute>,pub active:u64,pub master_volume:f32,pub master_muted:bool,#[serde(default)]pub layout:Option<crate::split_view::Layout>}
impl Arrangement{
 pub fn validate(&self)->Result<(),String>{
  if self.format!="gpui-pd-arrangement"||self.version!=1{return Err("Unsupported arrangement format or version".into());}
  if self.panes.is_empty()||self.panes.len()>256||self.folders.len()>1024{return Err("Invalid arrangement size".into());}
  let mut route_keys=std::collections::BTreeSet::new();let mut route_ports=std::collections::BTreeSet::new();
  for r in &self.audio_routes{if r.document>=crate::split_view::ASSISTANT_SESSION||!route_keys.insert(r.document)||r.channels[0]==0||r.channels[0]>=64||r.channels[0]%2!=1||r.channels[1]!=r.channels[0]+1||r.channels[1]>64||!route_ports.insert(r.channels[0])||!matches!(r.target.as_str(),"scratch"|"session"|"off"){return Err("Invalid arrangement audio routes".into());}}
  let mut keys=std::collections::BTreeSet::new();let mut ids=std::collections::BTreeSet::new();let folders=self.folders.iter().map(|f|f.id).collect::<std::collections::BTreeSet<_>>();if folders.len()!=self.folders.len(){return Err("Duplicate companion folder".into());}
  let valid_gain=|v:f32|v.is_finite()&&(0.0..=1.0).contains(&v);if !valid_gain(self.master_volume){return Err("Invalid master volume".into());}
  let mut total=0;for pane in &self.panes{
   if !keys.insert(pane.key)||!valid_gain(pane.gain)||pane.documents.is_empty()||pane.documents.len()>2048||pane.controls.len()>10000{return Err("Invalid document pane".into());}
   if pane.documents.iter().filter(|d|d.active).count()!=1{return Err("Each pane must have one active document".into());}
   for d in &pane.documents{if !ids.insert(d.id.clone())||d.name.is_empty()||d.name.contains(['/', '\\', ':', '\0'])||d.folder.is_some_and(|id|!folders.contains(&id)){return Err("Invalid arrangement document".into());}total+=d.source.len();if total>128*1024*1024{return Err("Arrangement patch sources are too large".into());}crate::model::Patch::parse(&d.source)?;}
  }
  if let Some(layout)=&self.layout{fn leaves(l:&crate::split_view::Layout,depth:usize,out:&mut Vec<usize>)->Result<(),String>{if depth>64{return Err("Arrangement layout is too deeply nested".into());}match l{crate::split_view::Layout::Pane(i)=>out.push(*i),crate::split_view::Layout::Split{first,second,..}=>{leaves(first,depth+1,out)?;leaves(second,depth+1,out)?;}}Ok(())}let mut indices=Vec::new();leaves(layout,0,&mut indices)?;indices.sort_unstable();let count=self.panes.iter().filter(|p|p.selected).count();if indices!=(0..count).collect::<Vec<_>>(){return Err("Arrangement layout does not match selected panes".into());}}
  if !keys.contains(&self.active){return Err("Arrangement root or active pane is missing".into());}
  Ok(())
 }
 pub fn portable(&self)->Self{let mut copy=self.clone();for f in &mut copy.folders{f.context=None;}copy}
}

pub(crate) fn browser_folder_context(context:Option<String>)->Option<String>{let value:serde_json::Value=serde_json::from_str(context.as_deref()?).ok()?;let directory=value["patchDirectory"].as_str()?;Some(serde_json::json!({"patchDirectory":directory,"currentExample":null}).to_string())}
