//! Workspace-level arrangement capture and transactional replacement.
use super::*;
use crate::arrangement::{Arrangement,Document,Folder,Pane};
pub(super) struct Pending{layout:Option<crate::split_view::Layout>,stop:Vec<u64>,tasks:Vec<(u64,serde_json::Value)>,deadline:web_time::Instant,master_muted:bool}
impl Workspace{
 pub(super) fn audio_routes_snapshot(&self)->Result<Vec<crate::session_document::AudioRoute>,String>{
  let Some(state)=self.split_hosts.base.session_audio_routes("")?else{return Ok(vec![])};let value:serde_json::Value=serde_json::from_str(&state).map_err(|e|e.to_string())?;serde_json::from_value(value["routes"].clone()).map_err(|e|e.to_string())
 }

 pub(crate) fn arrangement_snapshot(&mut self,cx:&mut Context<Self>)->Result<Arrangement,String>{
  if self.split_loading.is_some()||!self.split_queue.is_empty(){return Err("Wait for the documents to finish loading before saving an arrangement".into());}
  let routes=self.audio_routes_snapshot()?;let rows=self.session_document_items(cx);let channels=self.split_panes.iter().map(|p|(p.key,(p.host.gain.get(),p.host.muted.get()))).collect::<std::collections::BTreeMap<_,_>>();let master=self.split_hosts.master();let mut folders:Vec<Folder>=Vec::new();let mut panes=Vec::new();
  for pane in &self.split_panes{
   let mut documents=Vec::new();let mut selected=false;
   for(reference,_,is_selected,key,tab)in rows.iter().filter(|r|r.3==pane.key){
    let snapshot=pane.editor.update(cx,|e,_|e.document_snapshot(*tab))?;
    let context=pane.host.local.companion_context(snapshot.context);
    let folder=if let Some(context)=context{let id=folders.iter().find(|f|f.context.as_deref()==Some(&context)).map(|f|f.id).unwrap_or(folders.len()as u32);if id as usize==folders.len(){folders.push(Folder{id,context:Some(context)});}Some(id)}else{None};
    documents.push(Document{id:reference.clone(),name:snapshot.name,source:crate::session_document::with_routes_and_levels(&snapshot.source,&channels,master,&routes)?,dirty:snapshot.dirty,folder,active:pane.editor.read(cx).document_id()==*tab});selected|=*is_selected;let _=key;
   }
   if documents.is_empty(){continue;}
   let mut controls:Vec<serde_json::Value>=serde_json::from_str(&pane.editor.update(cx,|e,cx|e.command("controls","",cx))?).map_err(|e|e.to_string())?;
   for control in &mut controls{if let Some(value)=control["text"].as_str().and_then(|text|crate::session_document::route_value(text,&routes).or_else(||crate::session_document::bus_value(text,&channels,master))){control["value"]=serde_json::json!(value);}}
   panes.push(Pane{key:pane.key,tag:pane.example.clone().unwrap_or_else(||format!("arrangement:{}",pane.key)),selected,gain:pane.host.gain.get(),muted:pane.host.muted.get(),running:pane.host.local.output_levels().is_some_and(|v|v[0]>0.),documents,controls});
  }
  panes.sort_by_key(|p|self.split_visible.iter().position(|key|*key==p.key).unwrap_or(usize::MAX));
  let(volume,muted)=self.split_hosts.master();let layout=if self.split_focus.is_none()&&panes.iter().any(|p|p.selected){self.split_layout.clone()}else{None};let arrangement=Arrangement{format:"gpui-pd-arrangement".into(),version:1,folders,panes,session_template:Some(self.session_source.clone()),audio_routes:self.audio_routes_snapshot()?,active:self.split_active(),master_volume:volume,master_muted:muted,layout};arrangement.validate()?;Ok(arrangement)
 }
 pub(crate) fn arrangement_command(&mut self,argument:&str,window:&mut Window,cx:&mut Context<Self>)->Result<String,String>{
  let mut request:serde_json::Value=if argument.is_empty(){serde_json::json!({})}else{serde_json::from_str(argument).map_err(|e|e.to_string())?};
  match request["action"].as_str().unwrap_or("snapshot"){
   "snapshot"=>serde_json::to_string(&self.arrangement_snapshot(cx)?).map_err(|e|e.to_string()),
   "import"=>{let arrangement:Arrangement=serde_json::from_value(request["arrangement"].take()).map_err(|e|e.to_string())?;self.restore_arrangement(arrangement,request["replace"]==true,window,cx)?;Ok("restoring".into())},
   "save"=>{
    #[cfg(all(feature="native-host",not(any(target_family="wasm",target_os="android"))))]
    if let Some(path)=request["path"].as_str().map(str::to_owned){let snapshot=if request["arrangement"].is_object(){serde_json::from_value(request["arrangement"].take()).map_err(|e|e.to_string())?}else{self.arrangement_snapshot(cx)?};crate::arrangement_archive::save(std::path::Path::new(&path),&snapshot)?;return Ok("saved".into());}
    self.arrangement_file(true,window,cx);Ok("accepted".into())
   },
   "open"=>{
    #[cfg(all(feature="native-host",not(any(target_family="wasm",target_os="android"))))]
    if let Some(path)=request["path"].as_str(){let arrangement=crate::arrangement_archive::open(std::path::Path::new(path))?;self.restore_arrangement(arrangement,request["replace"]==true,window,cx)?;return Ok("restoring".into());}
    self.arrangement_file(false,window,cx);Ok("accepted".into())
   },_=>Err("Arrangement action must be snapshot, save, open or import".into())
  }
 }
 pub(super) fn restore_arrangement(&mut self,arrangement:Arrangement,replace:bool,window:&mut Window,cx:&mut Context<Self>)->Result<(),String>{
  arrangement.validate()?;
  if !replace&&self.session_document_items(cx).iter().any(|row|row.1.ends_with(" *")){return Err("Current documents have unsaved changes; confirm replacement first".into());}
  let base=self.split_hosts.base.fork_session(0)?;let hosts=crate::split_view::Hosts::new(base);hosts.restoring.set(true);hosts.set_mute(true);hosts.set_volume(arrangement.master_volume);
  if !arrangement.audio_routes.is_empty(){hosts.base.session_audio_routes(&serde_json::json!({"action":"restore","routes":arrangement.audio_routes}).to_string())?;}
  let mut panes=Vec::new();let mut tasks=Vec::new();
  // Prepare every new editor before releasing the old workspace.
  for saved in &arrangement.panes{
   let host=crate::split_view::Host::new(hosts.clone(),saved.key)?;host.gain.set(saved.gain);host.muted.set(saved.muted);
   let editor=cx.new(|cx|{let mut e=Editor::with_host(host.clone(),window,cx);e.auto_start=false;e.shared_toolbar=true;e.workspace_overlay=true;e.pane_active=false;e.content_bounded=saved.key>=crate::split_view::ASSISTANT_SESSION;e});
   let mut active=1;
   for(i,document)in saved.documents.iter().enumerate(){let context=document.folder.and_then(|id|arrangement.folders.iter().find(|f|f.id==id)).and_then(|f|f.context.as_deref());let id=editor.update(cx,|e,cx|e.restore_arrangement_document(document,context,i==0,cx))?;if document.active{active=id;}}
   editor.update(cx,|e,cx|e.command("documents",&serde_json::json!({"action":"select","id":active}).to_string(),cx))?;
   cx.observe(&editor,|_,_,cx|cx.notify()).detach();let owner=cx.entity().downgrade();let view=cx.new(|_|crate::split_view::PanelView{key:saved.key,editor:editor.clone(),workspace:owner,bounds:Default::default(),drop_preview:None});
   for control in &saved.controls{if !arrangement.audio_routes.is_empty()&&control["text"].as_str().is_some_and(|s|crate::session_document::route_value(s,&arrangement.audio_routes).is_some()){continue;}let name=control["text"].as_str().unwrap_or("").split_whitespace().next().unwrap_or("");let kind=control["kind"].as_str().unwrap_or("");
    if kind=="msg"&&control["text"].as_str().is_some_and(|s|s.starts_with("connect localhost ")||s.starts_with("connect 127.0.0.1 ")){tasks.push((saved.key,control.clone()));}
    else if (kind=="floatatom"||matches!(name,"hsl"|"vsl"|"nbx"|"tgl"|"hradio"|"vradio"))&&control["actions"].as_array().is_some_and(|a|a.iter().any(|v|v=="value"))&&(control["index"].is_number()||control["label"]=="volume"||name=="tgl"){tasks.push((saved.key,control.clone()));}
   }
   panes.push(crate::split_view::Pane{key:saved.key,example:Some(saved.tag.clone()),editor,host,view,loaded:true});
  }
  self.assistant_panel.update(cx,|p,cx|p.stop(cx));
  self.split_hosts.set_mute(true);for pane in &self.split_panes{pane.host.local.release_session()?;}
  self.group=None;self.leave_help(cx);self.help_catalog_open=false;self.split_hosts=hosts;self.split_panes=panes;self.split_loading=None;self.split_queue.clear();self.split_materialized_reset();
  self.split_selection.ids=arrangement.panes.iter().filter(|p|p.selected).map(|p|p.tag.clone()).collect();self.split_selection_explicit=true;self.split_visible.clear();self.split_layout=None;self.split_focus=None;self.split_focus_request=None;self.split_activate_request=None;self.assistant_auto=None;self.assistant_layout_key=0;self.split_fit.clear();self.split_next=arrangement.panes.iter().filter(|p|p.key<crate::split_view::ASSISTANT_SESSION).map(|p|p.key).max().unwrap_or(0)+1;
  self.session_keys=arrangement.panes.iter().filter(|p|p.selected&&p.key!=crate::split_view::ASSISTANT_SESSION).map(|p|p.key).collect();self.session_source=arrangement.session_template.clone().unwrap_or_else(||arrangement.panes.iter().find(|p|p.key==crate::split_view::ASSISTANT_SESSION).and_then(|p|p.documents.iter().find(|d|d.active)).map(|d|d.source.clone()).unwrap_or_default());self.session_dismissed=false;self.scratch_dismissed=false;self.assistant_canvas=crate::split_view::ASSISTANT_SCRATCH;
  if let Some(session)=self.split_panes.iter().find(|p|p.key==crate::split_view::ASSISTANT_SESSION){let editor=session.editor.clone();self.assistant_panel.update(cx,|p,cx|{p.conversation_editor=Some(editor);cx.notify();});}
  // Force rebinding source, console and assistant panels even when pane key stays zero.
  self.split_hosts.active.set(u64::MAX);self.activate_split_pane(arrangement.active,false,window,cx)?;
  for saved in &arrangement.panes{if let Some(pane)=self.split_panes.iter().find(|p|p.key==saved.key){if saved.running{pane.editor.update(cx,|e,cx|e.host("start",cx));}}}
  self.arrangement_pending=Some(Pending{layout:arrangement.layout.clone(),stop:arrangement.panes.iter().filter(|p|!p.running).map(|p|p.key).collect(),tasks,deadline:web_time::Instant::now()+std::time::Duration::from_secs(20),master_muted:arrangement.master_muted});cx.notify();Ok(())
 }
 fn split_materialized_reset(&mut self){self.session_materialized.clear();self.scratch_template.clear();}
 pub(super) fn arrangement_tick(&mut self,window:&mut Window,cx:&mut Context<Self>){
  let Some(mut pending)=self.arrangement_pending.take()else{return};let mut remaining=Vec::new();
  // Control identities stay stable within this frame; query each pane once, even for large mixers.
  let mut current=std::collections::BTreeMap::new();
  for(key,_)in &pending.tasks{if current.contains_key(key){continue;}if let Some(pane)=self.split_panes.iter().find(|p|p.key==*key){let controls=pane.editor.update(cx,|e,cx|e.command("controls","",cx)).ok().and_then(|v|serde_json::from_str::<Vec<serde_json::Value>>(&v).ok()).unwrap_or_default();current.insert(*key,controls);}}
  for(key,old)in pending.tasks{let Some(pane)=self.split_panes.iter().find(|p|p.key==key)else{continue};let Some(controls)=current.get(&key)else{continue};
   let candidates=controls.iter().filter(|v|v["kind"]==old["kind"]&&v["index"]==old["index"]&&v["path"]==old["path"]&&(old["index"].is_number()||v["label"]==old["label"]&&v["text"].as_str().unwrap_or("").split_whitespace().next()==old["text"].as_str().unwrap_or("").split_whitespace().next())).collect::<Vec<_>>();
   if candidates.len()!=1{remaining.push((key,old));continue;}
   let action=if old["kind"]=="msg"{"bang"}else{"value"};let request=serde_json::json!({"id":candidates[0]["id"],"action":action,"value":old["value"]});let _=pane.editor.update(cx,|e,cx|e.command("interact",&request.to_string(),cx));
  }
  pending.tasks=remaining;if pending.tasks.is_empty()&&(!self.split_visible.is_empty()||self.split_selection.ids.is_empty()){
   if let Some(layout)=pending.layout.take(){let views=self.split_visible.iter().filter_map(|key|self.split_panes.iter().find(|p|p.key==*key).map(|p|p.view.clone())).collect::<Vec<_>>();self.document_area.update(cx,|area,cx|area.configure(layout.clone(),views,cx));self.split_layout=Some(layout);}
   for key in &pending.stop{if let Some(p)=self.split_panes.iter().find(|p|p.key==*key){let _=crate::EditorHost::dispatch(&*p.host,"stop","");}}
   self.split_hosts.restoring.set(false);self.split_hosts.set_mute(pending.master_muted);self.status.text="Arrangement restored".into();cx.notify();}
  else if web_time::Instant::now()>pending.deadline{self.split_hosts.restoring.set(false);self.split_hosts.set_mute(pending.master_muted);self.editor.update(cx,|e,cx|{let _=e.command("event","error: Some arrangement controls could not be restored",cx);});}
  else{self.arrangement_pending=Some(pending);window.request_animation_frame();}
 }
 pub(super) fn arrangement_file(&mut self,save:bool,window:&mut Window,cx:&mut Context<Self>){
  #[cfg(all(feature="native-host",not(any(target_family="wasm",target_os="android"))))]
  {
   if save{let picker=cx.prompt_for_new_path(&std::env::current_dir().unwrap_or_default(),Some("arrangement.pdarr.zip"));cx.spawn(async move|w,cx|{if let Ok(Ok(Some(path)))=picker.await{let _=w.update(cx,|w,cx|{let result=crate::arrangement_archive::save(&path,&match w.arrangement_snapshot(cx){Ok(s)=>s,Err(e)=>{w.split_error(e,cx);return;}});if let Err(error)=result{w.split_error(error,cx);}else{w.status.text=format!("Saved arrangement: {}",path.display());cx.notify();}});}}).detach();}
   else{let picker=cx.prompt_for_paths(PathPromptOptions{files:true,directories:false,multiple:false,prompt:Some("Open Pd arrangement".into())});let handle=window.window_handle();
    cx.spawn(async move|w,cx|{if let Ok(Ok(Some(paths)))=picker.await{if let Some(path)=paths.first(){let path=path.clone();let _=handle.update(cx,|_,window,cx|{let _=w.update(cx,|w,cx|w.confirm_open_arrangement(path,window,cx));});}}}).detach();}

   let _=window;return;
  }
  #[cfg(any(target_family="wasm",target_os="android",not(feature="native-host")))]
  {let argument=if save{match self.arrangement_snapshot(cx).and_then(|a|serde_json::to_string(&a).map_err(|e|e.to_string())){Ok(s)=>s,Err(e)=>{self.split_error(e,cx);return;}}}else{String::new()};if let Err(error)=self.editor.read(cx).host_bridge.dispatch(if save{"arrangement-save"}else{"arrangement-open"},&argument){self.split_error(error,cx);}let _=window;}
 }
 #[cfg(all(feature="native-host",not(any(target_family="wasm",target_os="android"))))]
 fn confirm_open_arrangement(&mut self,path:std::path::PathBuf,window:&mut Window,cx:&mut Context<Self>){
  if self.session_document_items(cx).iter().any(|r|r.1.ends_with(" *")){
   let owner=cx.entity().downgrade();window.open_dialog(cx,move|dialog,_,_|{let owner=owner.clone();let path=path.clone();dialog.title("Replace current arrangement?").child("Changes not saved in an arrangement will be lost.").footer(div().h_flex().gap_2().child(Button::new("cancel-arrangement-open").label("Cancel").on_click(|_,window,cx|window.close_dialog(cx))).child(Button::new("confirm-arrangement-open").label("Open arrangement").on_click(move|_,window,cx|{window.close_dialog(cx);let _=owner.update(cx,|w,cx|{let result=crate::arrangement_archive::open(&path).and_then(|a|w.restore_arrangement(a,true,window,cx));if let Err(e)=result{w.split_error(e,cx);}});}))) });
  }else if let Err(error)=crate::arrangement_archive::open(&path).and_then(|a|self.restore_arrangement(a,true,window,cx)){self.split_error(error,cx);}
 }

}
