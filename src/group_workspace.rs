//! Explicit Group membership; browsing and opening help never enrolls a document.
use super::*;
use crate::arrangement::{Arrangement,Document,Folder,Pane};
use std::collections::BTreeMap;
#[derive(Clone)]pub(super) struct Member{pub id:String,pub key:u64,pub tab:u64,pub base:String,pub origin:String}
#[derive(Clone)]pub(super) struct State{pub id:String,pub name:String,pub members:Vec<Member>,pub generated_bases:BTreeMap<u64,String>,pub path:Option<String>}
impl Workspace{
 pub(crate) fn group_command(&mut self,argument:&str,window:&mut Window,cx:&mut Context<Self>)->Result<String,String>{
  let mut r:serde_json::Value=if argument.is_empty(){serde_json::json!({})}else{serde_json::from_str(argument).map_err(|e|e.to_string())?};
  match r["action"].as_str().unwrap_or("status"){
   "new"=>{let name=r["name"].as_str().unwrap_or("Group").trim().to_owned();if name.is_empty()||name.len()>160{return Err("Group name must contain 1–160 bytes".into());}
    #[cfg(target_family="wasm")]let stamp=js_sys::Date::now()as u64;
    #[cfg(not(target_family="wasm"))]let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()as u64;
    self.group=Some(State{id:format!("group-{stamp}-{}",self.split_next),name,members:vec![],generated_bases:BTreeMap::new(),path:None});cx.notify();},
   "add"|"duplicate"=>{self.group_add(r["document"].as_str(),window,cx)?;},
   "remove"=>{let key=r["key"].as_u64().unwrap_or(self.split_active());let group=self.group.as_mut().ok_or("Create a Group first")?;group.members.retain(|m|m.key!=key);cx.notify();},
   "select"=>{self.group_select(cx)?;},
   "snapshot"=>return self.group_snapshot(cx).and_then(|v|serde_json::to_string(&v).map_err(|e|e.to_string())),
   "import"=>{let workspace:Arrangement=serde_json::from_value(r["workspace"].take()).map_err(|e|e.to_string())?;let bases=serde_json::from_value::<BTreeMap<String,String>>(r["bases"].take()).map_err(|e|e.to_string())?;let id=r["id"].as_str().ok_or("Missing Group ID")?.to_owned();let name=r["name"].as_str().ok_or("Missing Group name")?.to_owned();self.group_install(workspace,bases,id,name,None,r["replace"]==true,window,cx)?;return Ok("restoring".into());},
   "save"|"export"=>{
    let export=r["action"]=="export";
    #[cfg(all(feature="native-host",not(any(target_family="wasm",target_os="android"))))]
    if let Some(path)=r["path"].as_str().map(str::to_owned).or_else(||if export{None}else{self.group.as_ref().and_then(|g|g.path.clone())}){self.group_write(std::path::Path::new(&path),export,cx)?;return Ok("saved".into());}
    self.group_file(if export{"export"}else{"save"},window,cx);return Ok("accepted".into());
   },
   "open"=>{
    #[cfg(all(feature="native-host",not(any(target_family="wasm",target_os="android"))))]
    if let Some(path)=r["path"].as_str(){let(a,b,m)=crate::group_archive::open(std::path::Path::new(path),&self.split_hosts.base.delivered_assets())?;let saved_path=if std::path::Path::new(path).is_dir(){Some(path.to_owned())}else if std::path::Path::new(path).file_name().is_some_and(|n|n=="pd-group.json"){std::path::Path::new(path).parent().map(|p|p.to_string_lossy().into_owned())}else{None};self.group_install(a,b,m["id"].as_str().unwrap().into(),m["name"].as_str().unwrap().into(),saved_path,r["replace"]==true,window,cx)?;return Ok("restoring".into());}
    self.group_file("open",window,cx);return Ok("accepted".into());
   },"status"=>{},_=>return Err("Group action must be new, add, duplicate, remove, select, snapshot, save, export, open or import".into())
  }
  Ok(self.group.as_ref().map(|g|serde_json::json!({"id":g.id,"name":g.name,"path":g.path,"instances":g.members.iter().map(|m|serde_json::json!({"id":m.id,"key":m.key,"tab":m.tab})).collect::<Vec<_>>()})).unwrap_or(serde_json::Value::Null).to_string())
 }
 fn group_add(&mut self,reference:Option<&str>,window:&mut Window,cx:&mut Context<Self>)->Result<(),String>{
  let group=self.group.as_ref().ok_or("Create a Group before adding patches")?;let active=self.split_active();let tab=self.editor.read(cx).document_id();let row=self.session_document_items(cx).into_iter().find(|r|reference.map(|id|r.0==id).unwrap_or(r.3==active&&r.4==tab)).ok_or("Unknown patch document")?;
  if row.3>=crate::split_view::ASSISTANT_SESSION{return Err("Scratch and Session are included automatically in the Group".into());}
  let source_pane=self.split_panes.iter().find(|p|p.key==row.3).ok_or("Document closed")?;let snapshot=source_pane.editor.update(cx,|e,_|e.document_snapshot(row.4))?;let running=source_pane.host.local.output_levels().is_some_and(|v|v[0]>0.);
  let origin=format!("{}:{}",snapshot.context.as_deref().unwrap_or(""),snapshot.name);let base=group.members.iter().find(|m|(m.key==row.3&&m.tab==row.4)||m.origin==origin).map(|m|m.base.clone()).unwrap_or_else(||snapshot.source.clone());
  let key=self.split_next;self.split_next+=1;let host=crate::split_view::Host::new(self.split_hosts.clone(),key)?;if let Some(context)=&snapshot.context{crate::EditorHost::restore_document_context(&*host,context)?;}
  let toolbar=self.editor.read(cx).toolbar_visible;let editor=cx.new(|cx|{let mut e=Editor::with_host(host.clone(),window,cx);e.auto_start=false;e.shared_toolbar=true;e.workspace_overlay=true;e.pane_active=false;e.toolbar_visible=toolbar;e});
  editor.update(cx,|e,cx|{e.command("load",&snapshot.source,cx)?;e.document_name=snapshot.name;e.dirty=snapshot.dirty;if running{e.host("start",cx);}Ok::<_,String>(())})?;
  cx.observe(&editor,|_,_,cx|cx.notify()).detach();let owner=cx.entity().downgrade();let view=cx.new(|_|crate::split_view::PanelView{key,editor:editor.clone(),workspace:owner,bounds:Default::default(),drop_preview:None});let id=format!("{}-instance-{key}",self.group.as_ref().unwrap().id);
  self.split_panes.push(crate::split_view::Pane{key,example:Some(id.clone()),editor,host,view,loaded:true});self.group.as_mut().unwrap().members.push(Member{id,key,tab:1,base,origin});self.group_select(cx)?;self.activate_split_pane(key,false,window,cx)?;Ok(())
 }
 fn group_select(&mut self,cx:&mut Context<Self>)->Result<(),String>{let group=self.group.as_ref().ok_or("No active Group")?;self.split_selection.ids=group.members.iter().filter_map(|m|self.split_panes.iter().find(|p|p.key==m.key).and_then(|p|p.example.clone())).collect();self.split_selection_explicit=true;self.split_focus=None;self.split_layout=None;cx.notify();Ok(())}
 fn group_snapshot(&mut self,cx:&mut Context<Self>)->Result<serde_json::Value,String>{
  if self.group.is_none(){return Err("No active Group".into());}
  for(key,base)in [(crate::split_view::ASSISTANT_SESSION,self.session_source.clone()),(crate::split_view::ASSISTANT_SCRATCH,self.scratch_template.clone())]{
   if let Some(pane)=self.split_panes.iter().find(|p|p.key==key){let base=if base.is_empty(){pane.editor.read(cx).patch.source()}else{base};self.group.as_mut().unwrap().generated_bases.entry(key).or_insert(base);}
  }
  let group=self.group.clone().unwrap();if group.members.is_empty(){return Err("Add at least one patch instance to the Group".into());}let mut panes=Vec::new();let mut folders:Vec<Folder>=vec![];let mut bases=BTreeMap::new();let channels=self.split_panes.iter().map(|p|(p.key,(p.host.gain.get(),p.host.muted.get()))).collect::<BTreeMap<_,_>>();let master=self.split_hosts.master();
  let mut members=group.members.clone();
  for(key,id)in [(crate::split_view::ASSISTANT_SCRATCH,"session-scratch"),(crate::split_view::ASSISTANT_SESSION,"session-mixer")]{
   if self.split_panes.iter().any(|p|p.key==key){members.push(Member{id:id.into(),key,tab:1,base:group.generated_bases.get(&key).cloned().unwrap_or_default(),origin:String::new()});}
  }
  for member in members{let pane=self.split_panes.iter().find(|p|p.key==member.key).ok_or("A Group instance was closed; remove it from the Group before saving")?;let snapshot=pane.editor.update(cx,|e,_|e.document_snapshot(member.tab))?;let source=crate::session_document::with_routes_and_levels(&snapshot.source,&channels,master,&self.audio_routes_snapshot()?)?;
   let context=if member.key==crate::split_view::ASSISTANT_SESSION{None}else{pane.host.local.companion_context(snapshot.context)};let folder=context.map(|context|{if let Some(f)=folders.iter().find(|f|f.context.as_deref()==Some(&context)){f.id}else{let id=folders.len()as u32;folders.push(Folder{id,context:Some(context)});id}});
   bases.insert(member.id.clone(),if member.base.is_empty(){source.clone()}else{member.base});let mut controls:Vec<serde_json::Value>=if pane.editor.read(cx).document_id()==member.tab{serde_json::from_str(&pane.editor.update(cx,|e,cx|e.command("controls","",cx))?).map_err(|e|e.to_string())?}else{Vec::new()};
   for control in &mut controls{if let Some(value)=control["text"].as_str().and_then(|text|crate::session_document::route_value(text,&self.audio_routes_snapshot().unwrap_or_default()).or_else(||crate::session_document::bus_value(text,&channels,master))){control["value"]=serde_json::json!(value);}}
   panes.push(Pane{key:member.key,tag:member.id.clone(),selected:self.split_visible.contains(&member.key),gain:pane.host.gain.get(),muted:pane.host.muted.get(),running:pane.host.local.output_levels().is_some_and(|v|v[0]>0.),documents:vec![Document{id:member.id,name:snapshot.name,source,dirty:snapshot.dirty,folder,active:true}],controls});
  }
  panes.sort_by_key(|p|self.split_visible.iter().position(|k|*k==p.key).unwrap_or(usize::MAX));let keys=panes.iter().filter(|p|p.selected).map(|p|p.key).collect::<Vec<_>>();let active=if panes.iter().any(|p|p.key==self.split_active()){self.split_active()}else{panes[0].key};let a=Arrangement{format:"gpui-pd-arrangement".into(),version:1,folders,panes,session_template:Some(self.session_source.clone()),audio_routes:self.audio_routes_snapshot()?,active,master_volume:master.0,master_muted:master.1,layout:if keys==self.split_visible{self.split_layout.clone()}else{None}};a.validate()?;
  Ok(serde_json::json!({"id":group.id,"name":group.name,"workspace":a,"bases":bases}))
 }
 fn group_install(&mut self,a:Arrangement,bases:BTreeMap<String,String>,id:String,name:String,path:Option<String>,replace:bool,window:&mut Window,cx:&mut Context<Self>)->Result<(),String>{
  let generated_bases=a.panes.iter().filter(|p|p.key>=crate::split_view::ASSISTANT_SESSION).filter_map(|p|p.documents.iter().find(|d|d.active).map(|d|(p.key,bases.get(&d.id).cloned().unwrap_or_else(||d.source.clone())))).collect();
  let members=a.panes.iter().filter(|p|p.key<crate::split_view::ASSISTANT_SESSION).flat_map(|p|p.documents.iter().enumerate().map(|(i,d)|Member{id:d.id.clone(),key:p.key,tab:i as u64+1,base:bases.get(&d.id).cloned().unwrap_or_else(||d.source.clone()),origin:format!("group-base:{}",d.id)})).collect();self.restore_arrangement(a,replace,window,cx)?;self.group=Some(State{id,name,members,generated_bases,path});cx.notify();Ok(())
 }
 #[cfg(all(feature="native-host",not(any(target_family="wasm",target_os="android"))))]
 fn group_write(&mut self,path:&std::path::Path,zip:bool,cx:&mut Context<Self>)->Result<(),String>{
  let snapshot=self.group_snapshot(cx)?;let mut files=BTreeMap::new();for f in snapshot["workspace"]["folders"].as_array().unwrap(){if let Some(root)=f["context"].as_str(){for(p,b)in crate::patch_folder::files(std::path::Path::new(root))?{files.insert(format!("{}/{p}",f["id"].as_u64().unwrap()),b);}}}
  let bases=serde_json::from_value(snapshot["bases"].clone()).map_err(|e|e.to_string())?;let encoded=crate::group_format::encode(snapshot["workspace"].clone(),&bases,&files,&self.split_hosts.base.delivered_assets(),snapshot["id"].as_str().unwrap(),snapshot["name"].as_str().unwrap())?;crate::group_archive::write(path,&encoded,zip)?;if !zip{self.group.as_mut().unwrap().path=Some(path.to_string_lossy().into());}self.status.text=format!("Saved Group: {}",path.display());cx.notify();Ok(())
 }
 fn group_file(&mut self,action:&str,window:&mut Window,cx:&mut Context<Self>){
  #[cfg(all(feature="native-host",not(any(target_family="wasm",target_os="android"))))]{
   let handle=window.window_handle();if action=="open"{let picker=cx.prompt_for_paths(PathPromptOptions{files:true,directories:true,multiple:false,prompt:Some("Open pd-group.json, Group folder or ZIP".into())});cx.spawn(async move|w,cx|{if let Ok(Ok(Some(paths)))=picker.await{if let Some(path)=paths.first(){let path=path.clone();let _=handle.update(cx,|_,window,cx|{let _=w.update(cx,|w,cx|w.confirm_group_open(path,window,cx));});}}}).detach();}
   else{let zip=action=="export";let picker=cx.prompt_for_new_path(&std::env::current_dir().unwrap_or_default(),Some(if zip{"Group.pd-group.zip"}else{"Group"}));cx.spawn(async move|w,cx|{if let Ok(Ok(Some(path)))=picker.await{let _=w.update(cx,|w,cx|{if let Err(e)=w.group_write(&path,zip,cx){w.split_error(e,cx);}});}}).detach();}return;
  }
  #[cfg(any(target_family="wasm",target_os="android",not(feature="native-host")))]{let argument=if action=="open"{String::new()}else{match self.group_snapshot(cx){Ok(v)=>v.to_string(),Err(e)=>{self.split_error(e,cx);return;}}};if let Err(e)=self.editor.read(cx).host_bridge.dispatch(if action=="open"{"group-open"}else{"group-save"},&argument){self.split_error(e,cx);}let _=window;}
 }
 #[cfg(all(feature="native-host",not(any(target_family="wasm",target_os="android"))))]
 fn confirm_group_open(&mut self,path:std::path::PathBuf,window:&mut Window,cx:&mut Context<Self>){
  let argument=serde_json::json!({"action":"open","path":path,"replace":true}).to_string();if self.session_document_items(cx).iter().any(|r|r.1.ends_with(" *")){let owner=cx.entity().downgrade();window.open_dialog(cx,move|dialog,_,_|{let owner=owner.clone();let argument=argument.clone();dialog.title("Open Group?").child("Replace the open documents? Save their changes before continuing.").footer(div().h_flex().gap_2().child(Button::new("cancel-group-open").label("Cancel").on_click(|_,w,cx|w.close_dialog(cx))).child(Button::new("confirm-group-open").label("Open Group").on_click(move|_,window,cx|{window.close_dialog(cx);let _=owner.update(cx,|w,cx|{if let Err(e)=w.group_command(&argument,window,cx){w.split_error(e,cx);}});}))) });}else if let Err(e)=self.group_command(&argument,window,cx){self.split_error(e,cx);}
 }
}
