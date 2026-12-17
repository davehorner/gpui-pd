//! Native window placement, kept separate from patch data and preferences.
use gpui_kit::*;
use serde::{Deserialize,Serialize};
use std::{cell::RefCell,collections::BTreeMap};
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub(crate) struct Placement{pub rect:Option<[f32;4]>,pub maximized:bool,pub detached:bool,pub visible:bool,pub overlay:Option<[f32;2]>}
impl Placement{
 fn valid(&self)->bool{self.rect.is_none_or(|r|r.iter().all(|v|v.is_finite())&&r[2]>=100.&&r[3]>=80.&&r[2]<=32768.&&r[3]<=32768.)&&self.overlay.is_none_or(|p|p.iter().all(|v|v.is_finite()))}
}
#[derive(Default,Serialize,Deserialize)]#[serde(default)]struct Saved{version:u32,windows:BTreeMap<String,Placement>}
#[derive(Default)]struct Store{loaded:bool,data:Saved,pending:bool}
thread_local!{static STORE:RefCell<Store>=RefCell::new(Store::default());}
fn supported()->bool{!cfg!(test)&&crate::overlay_window::Breakout::supported()}
#[cfg(not(target_family="wasm"))]
fn path()->std::path::PathBuf{
 if let Some(path)=std::env::var_os("GPUI_PD_WINDOW_STATE_PATH"){return path.into();}
 let exe=std::env::current_exe().ok();let name=exe.as_ref().and_then(|p|p.file_stem()).and_then(|s|s.to_str()).unwrap_or("gpui-pd");
 // Shell apps share a runner, so keep their project directories independent.
 let name=if name.contains("shell"){use std::hash::{Hash,Hasher};let mut h=std::collections::hash_map::DefaultHasher::new();std::env::current_dir().ok().hash(&mut h);format!("{name}-{:x}",h.finish())}else{name.into()};
 crate::settings::path().with_file_name("windows").join(format!("{name}.json"))
}
fn load(store:&mut Store){if store.loaded{return;}store.loaded=true;
 #[cfg(not(target_family="wasm"))]if let Ok(text)=std::fs::read_to_string(path()){if let Ok(saved)=serde_json::from_str::<Saved>(&text){if saved.version==1{store.data.windows=saved.windows.into_iter().filter(|(_,v)|v.valid()).collect();}}}
}
pub(crate) fn get(key:&str)->Placement{if !supported(){return Placement::default();}STORE.with(|s|{let mut s=s.borrow_mut();load(&mut s);s.data.windows.get(key).cloned().unwrap_or_default()})}
pub(crate) fn update(key:&str,cx:&mut App,change:impl FnOnce(&mut Placement)){
 if !supported(){return;}let schedule=STORE.with(|s|{let mut s=s.borrow_mut();load(&mut s);let entry=s.data.windows.entry(key.into()).or_default();let old=entry.clone();change(entry);if *entry==old{return false;}if !entry.valid(){*entry=old;return false;}if s.pending{false}else{s.pending=true;true}});
 if schedule{let timer=cx.background_executor().timer(std::time::Duration::from_millis(250));cx.spawn(async move|_|{timer.await;flush();}).detach();}
}
pub(crate) fn flush(){if !supported(){return;}
 #[cfg(not(target_family="wasm"))]STORE.with(|s|{let mut s=s.borrow_mut();s.pending=false;s.data.version=1;let result=(||{let path=path();std::fs::create_dir_all(path.parent().ok_or("Missing window state directory")?).map_err(|e|e.to_string())?;let temporary=path.with_extension(format!("{}.tmp",std::process::id()));std::fs::write(&temporary,serde_json::to_vec_pretty(&s.data).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;std::fs::rename(temporary,path).map_err(|e|e.to_string())})();if let Err(error)=result{eprintln!("Window placement: {error}");}});
}
pub(crate) fn record(key:&str,window:&Window,cx:&mut App){let bounds=window.window_bounds();let b=bounds.get_bounds();let rect=[f32::from(b.origin.x),f32::from(b.origin.y),f32::from(b.size.width),f32::from(b.size.height)];update(key,cx,|p|{p.rect=Some(rect);p.maximized=matches!(bounds,WindowBounds::Maximized(_));});}
fn reachable(mut r:[f32;4],screens:&[[f32;4]])->[f32;4]{
 if screens.is_empty(){return r;}
 let screen=screens.iter().max_by(|a,b|{let area=|s:&&[f32;4]|((r[0]+r[2]).min(s[0]+s[2])-r[0].max(s[0])).max(0.)*((r[1]+r[3]).min(s[1]+s[3])-r[1].max(s[1])).max(0.);area(a).total_cmp(&area(b))}).unwrap();
 r[2]=r[2].min(screen[2]);r[3]=r[3].min(screen[3]);r[0]=r[0].clamp(screen[0],screen[0]+screen[2]-r[2]);r[1]=r[1].clamp(screen[1],screen[1]+screen[3]-r[3]);r
}
pub(crate) fn bounds(key:&str,cx:&App)->Option<WindowBounds>{let p=get(key);let screens=cx.displays().iter().map(|d|{let b=d.visible_bounds();[f32::from(b.origin.x),f32::from(b.origin.y),f32::from(b.size.width),f32::from(b.size.height)]}).collect::<Vec<_>>();let r=reachable(p.rect?,&screens);let b=Bounds::new(point(px(r[0]),px(r[1])),size(px(r[2]),px(r[3])));Some(if p.maximized{WindowBounds::Maximized(b)}else{WindowBounds::Windowed(b)})}
#[cfg(test)]mod tests{use super::{Placement,reachable};
 #[test]fn placement_round_trip_preserves_detached_and_negative_monitor_coordinates(){let p=Placement{rect:Some([-1100.,80.,800.,600.]),maximized:true,detached:true,visible:true,overlay:Some([35.,90.])};assert!(p.valid());assert_eq!(serde_json::from_str::<Placement>(&serde_json::to_string(&p).unwrap()).unwrap(),p);}
 #[test]fn missing_display_and_smaller_screen_keep_windows_reachable(){assert_eq!(reachable([2500.,200.,1200.,900.],&[[0.,0.,1000.,700.]]),[0.,0.,1000.,700.]);assert_eq!(reachable([-1000.,30.,800.,600.],&[[-1200.,0.,1200.,900.],[0.,0.,1920.,1080.]]),[-1000.,30.,800.,600.]);}
 #[test]fn invalid_geometry_is_rejected(){for r in [[0.,0.,0.,600.],[f32::NAN,0.,600.,400.],[0.,0.,50000.,400.]]{assert!(!Placement{rect:Some(r),..Default::default()}.valid());}}
}



