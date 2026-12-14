//! Shared, validated workspace UI commands for native, browser and MCP hosts.
use serde::{Deserialize,Serialize};
pub(crate) fn catalog_path(entries:&[crate::library::CatalogEntry],target:usize)->Option<Vec<(String,String)>>{
    for entry in entries{match entry{
        crate::library::CatalogEntry::Example(i)if *i==target=>return Some(vec![]),
        crate::library::CatalogEntry::Folder{name,key,entries}=>if let Some(mut path)=catalog_path(entries,target){path.insert(0,(key.clone(),name.clone()));return Some(path);},
        _=>{}
    }}None
}
#[derive(Clone,Debug,Serialize)]
pub(crate) struct SidebarState{pub visible:bool,pub width:f32}
impl Default for SidebarState{fn default()->Self{Self{visible:true,width:220.}}}
impl SidebarState{
    pub fn apply(&mut self,argument:&str)->Result<(),String>{
        #[derive(Deserialize)]#[serde(deny_unknown_fields)]
        struct Request{visible:Option<bool>,width:Option<f32>,#[serde(default)]toggle:bool}
        let r:Request=serde_json::from_str(argument).map_err(|e|e.to_string())?;
        if r.toggle&&r.visible.is_some(){return Err("Use visible or toggle, not both".into());}
        if r.width.is_some_and(|w|!w.is_finite()||!(140.0..=720.0).contains(&w)){return Err("Sidebar width must be 140..720 pixels".into());}
        if let Some(w)=r.width{self.width=w;}if let Some(v)=r.visible{self.visible=v;}if r.toggle{self.visible=!self.visible;}Ok(())
    }
}
#[derive(Clone,Copy,Debug,Default,Serialize,Deserialize)]#[serde(rename_all="kebab-case")]
pub(crate) enum StatusLevel{#[default]Info,Success,Warning,Error}
#[derive(Clone,Debug,Serialize)]
pub(crate) struct StatusState{pub text:String,pub level:StatusLevel,pub progress:Option<f32>,pub visible:bool}
impl Default for StatusState{fn default()->Self{Self{text:String::new(),level:StatusLevel::Info,progress:None,visible:true}}}
impl StatusState{
    pub fn apply(&mut self,argument:&str)->Result<(),String>{
        let value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;
        if let Some(text)=value.as_str(){if text.len()>4096{return Err("Status text exceeds 4096 bytes".into());}self.text=text.into();self.progress=None;return Ok(());}
        #[derive(Deserialize)]#[serde(deny_unknown_fields)]
        struct Request{text:Option<String>,level:Option<StatusLevel>,progress:Option<f32>,visible:Option<bool>}
        let r:Request=serde_json::from_value(value.clone()).map_err(|e|e.to_string())?;
        if r.text.as_ref().is_some_and(|s|s.len()>4096){return Err("Status text exceeds 4096 bytes".into());}
        if r.progress.is_some_and(|p|!p.is_finite()||!(0.0..=1.0).contains(&p)){return Err("Status progress must be 0..1 or null".into());}
        if let Some(text)=r.text{self.text=text;}if let Some(level)=r.level{self.level=level;}if value.get("progress").is_some(){self.progress=r.progress;}if let Some(visible)=r.visible{self.visible=visible;}Ok(())
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn sidebar_commands_preserve_width_and_reject_partial_invalid_updates(){let mut s=SidebarState::default();s.apply(r#"{"width":310,"visible":false}"#).unwrap();s.apply(r#"{"toggle":true}"#).unwrap();assert!(s.visible);assert_eq!(s.width,310.);assert!(s.apply(r#"{"visible":false,"width":2}"#).is_err());assert!(s.visible);}
    #[test]fn toc_path_finds_deep_targets_without_revealing_other_branches(){use crate::library::CatalogEntry::{Folder,Example};let tree=vec![Folder{name:"Part 1".into(),key:"part1".into(),entries:vec![Example(0)]},Folder{name:"Part 6".into(),key:"part6".into(),entries:vec![Folder{name:"Wavetable".into(),key:"part6/wavetable".into(),entries:vec![Example(1),Example(2)]}]}];assert_eq!(catalog_path(&tree,2).unwrap(),vec![("part6".into(),"Part 6".into()),("part6/wavetable".into(),"Wavetable".into())]);assert!(catalog_path(&tree,9).is_none());}
    #[test]fn status_progress_can_be_cleared_and_invalid_updates_are_atomic(){let mut s=StatusState::default();s.apply(r#"{"text":"Loading","progress":0.4,"level":"info"}"#).unwrap();assert_eq!(s.progress,Some(0.4));assert!(s.apply(r#"{"text":"Bad","progress":2}"#).is_err());assert_eq!(s.text,"Loading");s.apply(r#"{"progress":null,"text":"Ready","level":"success"}"#).unwrap();assert!(s.progress.is_none());assert!(s.apply(r#"{"level":"surprise"}"#).is_err());}
}
