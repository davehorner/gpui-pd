//! App-owned help metadata and catalog. Upstream patch files are never edited.
use gpui_kit::{prelude::*, *, component::{*, button::Button, input::{Input, InputState, InputEvent}, link::Link, searchable_list::{SearchableGroup, SearchableListItem}}};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Deserialize, serde::Serialize)]
pub(crate) struct TestResult {
    pub status:String, pub scope:String,
    pub console_message_count:Option<usize>, pub console_error_count:Option<usize>,
    pub diagnostics:Vec<String>,
}
#[derive(Clone, Deserialize, serde::Serialize)]
pub(crate) struct Inventory {
    node_count:usize, object_count:usize, interactive_control_count:usize,
    connection_count:usize, subpatch_count:usize, array_count:usize,
}
#[derive(Clone, Deserialize, serde::Serialize)]
pub(crate) struct InteractionTest {
    status:String, controls_exercised:usize, steps_executed:usize,
}
#[derive(Clone, Deserialize, serde::Serialize)]
struct FileDependency { reference:String, kind:String, usage:String, status:String, resolved:Option<String>, direct:bool }
#[derive(Clone, Deserialize, serde::Serialize)]
struct FileDependencies { file_count:usize, direct_file_count:usize, missing_file_count:usize, unbundled_file_count:usize, dynamic_reference_count:usize, output_file_count:usize, dialog_count:usize, files:Vec<FileDependency> }
#[derive(Clone, Deserialize, serde::Serialize)]
pub(crate) struct Metadata {
    pub source_sha256:Option<String>, pub id:String, pub name:String, pub filename:String, pub library:String,
    pub description:String, pub sound_behavior:String, pub sound_evidence:String,
    pub native_test:TestResult,
    #[serde(default)] sound_tests:BTreeMap<String,serde_json::Value>,
    #[serde(default)] audition_tests:BTreeMap<String,serde_json::Value>,
    file_dependencies:Option<FileDependencies>, inventory:Option<Inventory>, interaction_tests:BTreeMap<String,InteractionTest>,
}
impl Metadata {
    fn sound_for(&self,platform:&str)->&str{
        let latest=self.audition_tests.get(platform).filter(|r|r["modified"]!=true).and_then(|r|r["sound_behavior"].as_str()).filter(|s|*s!="unknown");
        let positive=self.sound_tests.get(platform).and_then(|r|r["sound_behavior"].as_str()).or_else(||(platform=="native"&&matches!(self.sound_behavior.as_str(),"on_load"|"after_interaction")).then_some(self.sound_behavior.as_str()));
        if matches!(latest,Some("on_load"|"after_interaction")){latest.unwrap()}else{positive.or(latest).unwrap_or(if platform=="native"{&self.sound_behavior}else{"unknown"})}
    }
    fn console_for(&self,platform:&str)->(Option<usize>,Option<usize>){if let Some(r)=self.audition_tests.get(platform){(r["console_message_count"].as_u64().map(|v|v as usize),r["console_error_count"].as_u64().map(|v|v as usize))}else if platform=="native"{(self.native_test.console_message_count,self.native_test.console_error_count)}else{(None,None)}}
}
#[derive(Clone,Deserialize)]
struct File { schema_version:u32, entries:Vec<Metadata>, #[serde(default)] search:BTreeMap<String,String> }
thread_local!{static HOST_METADATA:std::cell::RefCell<Option<File>>=const{std::cell::RefCell::new(None)};}
pub(crate) fn set_host_metadata(source:&str)->Result<(),String>{
    let file:File=serde_json::from_str(source).map_err(|e|e.to_string())?;
    if file.schema_version!=1{return Err("Unsupported help metadata schema".into());}
    HOST_METADATA.with(|slot|*slot.borrow_mut()=Some(file));Ok(())
}
pub(crate) fn host_search()->BTreeMap<String,String>{HOST_METADATA.with(|slot|slot.borrow().as_ref().map(|file|file.search.clone()).unwrap_or_default())}
struct Record { metadata:Metadata, search:crate::help_search::HelpItem }
fn example_metadata(example:&crate::library::Example)->Metadata{
    let interaction=serde_json::json!({"status":"not_tested","controls_exercised":0,"steps_executed":0});
    serde_json::from_value(serde_json::json!({
        "id":example.id,"name":example.title,"filename":example.path.rsplit('/').next().unwrap_or(&example.path),
        "library":if example.category=="Tests"{"Tests"}else{"Examples"},"description":example.description,"source_sha256":null,
        "sound_behavior":"unknown","sound_evidence":"Not auditioned in this catalog yet.",
        "native_test":{"status":"not_tested","scope":"No catalog audition recorded.","console_message_count":null,"console_error_count":null,"diagnostics":[]},
        "file_dependencies":null,"inventory":null,
        "interaction_tests":{"native":interaction,"android":interaction,"wasm":interaction}
    })).expect("Valid example catalog metadata")
}
pub(crate) enum Event { Open(String), Play, Duration(u64), Back }
pub(crate) struct HelpCatalog {
    pub(crate) targets:crate::virtual_pointer::Targets,pointer_reveal:Option<(String,std::rc::Rc<std::cell::Cell<u8>>)>,
    results_scroll:ScrollHandle, duration:u64, sync_query:bool, records:Vec<Record>, input:Entity<InputState>, query:String,
    library:String, sound:String, status:String, controls:String, console:String, interaction:String, platform:String, files:String, audition:String, filters_open:bool, expanded:Option<String>,
}
impl EventEmitter<Event> for HelpCatalog {}
fn sound_label(value:&str)->&str {match value {"on_load"=>"Sound on load","after_interaction"=>"Sound after interaction","silent"=>"Silent / control","no_sound_observed"=>"No sound observed","unknown"=>"Sound unknown",_=>value}}
fn status_label(value:&str)->&str {match value {"pass"=>"Pass","ok"=>"OK — load checked","fail"=>"Fail","not_tested"=>"Not tested",_=>value}}
impl HelpCatalog {
    pub(crate) fn new(groups:&[SearchableGroup<crate::help_search::HelpItem>],examples:&[crate::library::Example],window:&mut Window,cx:&mut Context<Self>)->Self {
        let file:File=HOST_METADATA.with(|slot|slot.borrow().clone()).unwrap_or_else(||File{schema_version:1,entries:vec![],search:BTreeMap::new()});
        assert_eq!(file.schema_version,1);
        let mut metadata:BTreeMap<_,_>=file.entries.into_iter().map(|entry|(entry.id.clone(),entry)).collect();
        for example in examples.iter().filter(|e|!e.id.starts_with("pd-help-")&&!e.id.starts_with("else-help-")&&!e.id.starts_with("cyclone-help-")){
            metadata.entry(example.id.clone()).or_insert_with(||example_metadata(example));
        }
        let mut records=groups.iter().flat_map(|group|&group.items).filter_map(|item|metadata.remove(item.value()).map(|metadata|Record{metadata,search:item.clone()})).collect::<Vec<_>>();
        records.sort_by(|a,b|a.metadata.name.to_lowercase().cmp(&b.metadata.name.to_lowercase()).then_with(||a.metadata.library.cmp(&b.metadata.library)));
        let input=cx.new(|cx|InputState::new(window,cx).placeholder("Search patches — try osc, filter, reverb…"));
        cx.subscribe(&input,|page,input,event,cx|{
            match event {
                InputEvent::Change=>{page.query=input.read(cx).value().to_string();cx.notify();}
                InputEvent::PressEnter{..}=>{if let Some(record)=page.records.iter().find(|r|page.matches(r)){cx.emit(Event::Open(record.metadata.id.clone()));}}
                _=>{}
            }
        }).detach();
        Self{targets:Default::default(),pointer_reveal:None,results_scroll:ScrollHandle::new(),duration:5,sync_query:false,records,input,query:String::new(),library:"All".into(),sound:"all".into(),status:"all".into(),controls:"all".into(),console:"all".into(),interaction:"all".into(),platform:"native".into(),files:"all".into(),audition:"all".into(),filters_open:false,expanded:None}
    }
    pub(crate) fn scroll_offset(&self)->[f32;2]{let p=self.results_scroll.offset();[f32::from(p.x),f32::from(p.y)]}
    pub(crate) fn scroll_to(&mut self,y:f32,cx:&mut Context<Self>)->Result<(),String>{if !y.is_finite()||y<0.{return Err("Expected nonnegative scroll position".into());}self.results_scroll.set_offset(point(px(0.),px(-y)));cx.notify();Ok(())}
    pub(crate) fn source_hash(&self,id:&str)->Option<String>{self.records.iter().find(|r|r.metadata.id==id)?.metadata.source_sha256.clone()}
    pub(crate) fn add_examples(&mut self,examples:&[crate::library::Example],cx:&mut Context<Self>){
        let groups=crate::help_search::groups(examples);
        if let Some(file)=HOST_METADATA.with(|slot|slot.borrow().clone()){
            for metadata in file.entries{if !self.records.iter().any(|r|r.metadata.id==metadata.id){if let Some(search)=groups.iter().flat_map(|g|&g.items).find(|i|i.value()==&metadata.id){self.records.push(Record{metadata,search:search.clone()});}}}
        }
        self.records.sort_by_key(|r|r.metadata.name.to_lowercase());cx.notify();
    }
    pub(crate) fn refresh_metadata(&mut self,cx:&mut Context<Self>){
        if let Some(file)=HOST_METADATA.with(|slot|slot.borrow().clone()){
            let mut entries:BTreeMap<_,_>=file.entries.into_iter().map(|e|(e.id.clone(),e)).collect();
            for record in &mut self.records{if let Some(metadata)=entries.remove(&record.metadata.id){record.metadata=metadata;}}
            cx.notify();
        }
    }
    pub(crate) fn apply_result(&mut self,result:&serde_json::Value,cx:&mut Context<Self>){
        let Some(id)=result["id"].as_str() else{return;};let Some(platform)=result["platform"].as_str().filter(|p|["native","android","wasm"].contains(p)) else{return;};
        if self.source_hash(id).as_deref()!=result["source_sha256"].as_str(){return;}
        let Some(record)=self.records.iter_mut().find(|r|r.metadata.id==id) else{return;};
        if result["modified"]!=true&&matches!(result["sound_behavior"].as_str(),Some("on_load"|"after_interaction")){record.metadata.sound_tests.insert(platform.into(),crate::help_audition::summary(result));}
        if result["evidence_only"]==true{return;}
        let prior=record.metadata.audition_tests.get(platform);
        if prior.is_some_and(|r|r["completed"]==true)&&result["completed"]!=true&&result["status"]!="fail"{return;}
        if prior.is_some_and(|r|r["finished_at_ms"].as_u64()>result["finished_at_ms"].as_u64())&&result["completed"]==true{return;}
        record.metadata.audition_tests.insert(platform.into(),crate::help_audition::summary(result));
        if platform=="native"&&result["modified"]!=true{if let Some(sound)=result["sound_behavior"].as_str().filter(|v|*v!="unknown"){record.metadata.sound_behavior=if sound=="no_sound_observed"{record.metadata.sound_tests.get(platform).and_then(|r|r["sound_behavior"].as_str()).unwrap_or(sound).into()}else{sound.into()};record.metadata.sound_evidence="Captured timed native audition; see audition details and WAV evidence.".into();}}
        cx.notify();
    }
    pub(crate) fn set_duration(&mut self,seconds:u64,cx:&mut Context<Self>){self.duration=seconds;cx.notify();}
    pub(crate) fn prepare_pointer(&mut self,id:&str,cx:&mut Context<Self>)->Result<(),String>{let record=self.records.iter().find(|r|r.metadata.id==id).ok_or("This entry is not in the visual catalog")?;let query=record.metadata.filename.clone();let library=record.metadata.library.clone();self.filter(&serde_json::json!({"query":query,"library":library,"sound":"all","status":"all","controls":"all","console":"all","interaction":"all","files":"all","audition":"all"}),cx)?;self.pointer_reveal=Some((id.into(),std::rc::Rc::new(std::cell::Cell::new(4))));cx.notify();Ok(())}
    pub(crate) fn assistant_details(&self,id:&str)->Option<serde_json::Value>{self.records.iter().find(|r|r.metadata.id==id).and_then(|r|serde_json::to_value(&r.metadata).ok())}
    pub(crate) fn route_filters(&self)->serde_json::Value{serde_json::json!({"query":self.query,"library":self.library,"sound":self.sound,"status":self.status,"controls":self.controls,"console":self.console,"interaction":self.interaction,"audition":self.audition,"platform":self.platform,"files":self.files})}
    pub(crate) fn filtered_items(&self)->Vec<crate::help_playback::Item>{self.records.iter().filter(|r|self.matches(r)).map(|r|crate::help_playback::Item{id:r.metadata.id.clone(),title:r.metadata.filename.clone()}).collect()}
    pub(crate) fn filter(&mut self,value:&serde_json::Value,cx:&mut Context<Self>)->Result<(),String>{
        for (key,allowed) in [("library",vec!["All","Examples","Tests","ELSE","Cyclone","Vanilla"]),("sound",vec!["all","on_load","after_interaction","silent","no_sound_observed","unknown"]),("status",vec!["all","pass","ok","fail","not_tested"]),("controls",vec!["all","with","without"]),("console",vec!["all","errors","clean","unknown"]),("interaction",vec!["all","pass","fail","recorded","not_tested"]),("audition",vec!["all","pass","fail","incomplete","not_tested"]),("platform",vec!["native","android","wasm"]),("files",vec!["all","with","without","missing","unbundled","runtime"])]{if let Some(v)=value.get(key){if !v.as_str().is_some_and(|v|allowed.contains(&v)){return Err(format!("Invalid {key} filter"));}}}
        if let Some(v)=value.get("query"){let query=v.as_str().ok_or("Query must be text")?;self.query=query.into();self.sync_query=true;}
        for (key,target) in [("library",&mut self.library),("sound",&mut self.sound),("status",&mut self.status),("controls",&mut self.controls),("console",&mut self.console),("interaction",&mut self.interaction),("audition",&mut self.audition),("platform",&mut self.platform),("files",&mut self.files)]{if let Some(v)=value[key].as_str(){*target=v.into();}}
        cx.notify();Ok(())
    }
    fn matches(&self,record:&Record)->bool {
        let m=&record.metadata;
        (self.library=="All"||self.library==m.library)&&(self.sound=="all"||self.sound==m.sound_for(&self.platform))&&(self.status=="all"||self.status==m.native_test.status)
            && (match self.controls.as_str(){"with"=>m.inventory.as_ref().is_some_and(|v|v.interactive_control_count>0),"without"=>m.inventory.as_ref().is_some_and(|v|v.interactive_control_count==0),_=>true})
            && (match self.console.as_str(){"errors"=>m.console_for(&self.platform).1.is_some_and(|v|v>0),"clean"=>m.console_for(&self.platform).1==Some(0),"unknown"=>m.console_for(&self.platform).1.is_none(),_=>true})
            && (self.interaction=="all"||m.interaction_tests.get(&self.platform).is_some_and(|test|self.interaction==test.status))
            && (match self.files.as_str(){"with"=>m.file_dependencies.as_ref().is_some_and(|d|d.file_count>0||d.dynamic_reference_count>0||d.dialog_count>0||d.output_file_count>0),"without"=>m.file_dependencies.as_ref().is_some_and(|d|d.file_count==0&&d.dynamic_reference_count==0&&d.dialog_count==0&&d.output_file_count==0),"missing"=>m.file_dependencies.as_ref().is_some_and(|d|d.missing_file_count>0),"unbundled"=>m.file_dependencies.as_ref().is_some_and(|d|d.unbundled_file_count>0),"runtime"=>m.file_dependencies.as_ref().is_some_and(|d|d.dynamic_reference_count>0||d.dialog_count>0),_=>true})
            && (self.audition=="all"||m.audition_tests.get(&self.platform).and_then(|r|r["status"].as_str()).unwrap_or("not_tested")==self.audition)
            && self.query.to_lowercase().split_whitespace().all(|word|record.search.matches(word)||format!("{} {} {} {}",m.name,m.description,m.library,m.filename).to_lowercase().contains(word))
    }
}
fn tag(text:impl Into<SharedString>,color:u32)->impl IntoElement {
    div().px_2().py_1().rounded_md().text_size(px(11.)).text_color(rgb(color)).bg(rgb(color).opacity(0.08)).child(text.into())
}
impl Render for HelpCatalog {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement {
        if self.sync_query{self.sync_query=false;self.input.update(cx,|input,cx|input.set_value(self.query.clone(),window,cx));}
        let available=(f32::from(window.viewport_size().width)-240.).max(240.);
        let columns=if available>1000.{3}else if available>620.{2}else{1};
        use gpui_kit::component::menu::{DropdownMenu,PopupMenuItem};
        let duration=self.duration;let target=cx.entity().downgrade();
        let filtered=self.records.iter().filter(|r|self.matches(r)).collect::<Vec<_>>();
        let matched=filtered.len();
        let rows=filtered.chunks(columns).enumerate().map(|(row,records)|{
            div().h_flex().items_stretch().w_full().children(records.iter().map(|record|{
                let m=&record.metadata;let interaction=m.interaction_tests.get(&self.platform).expect("Platform test metadata");let id=m.id.clone();let detail_id=m.id.clone();
                let targets=self.targets.clone();let reveal=self.pointer_reveal.as_ref().filter(|p|p.0==m.id).map(|p|p.1.clone());
                let color=match m.native_test.status.as_str(){"pass"=>0x15803d,"ok"=>0x0369a1,"fail"=>0xb91c1c,_=>0x64748b};
                let count=m.native_test.console_message_count.map(|v|v.to_string()).unwrap_or_else(||"—".into());
                let errors=m.native_test.console_error_count.map(|v|v.to_string()).unwrap_or_else(||"—".into());
                div().id(SharedString::from(format!("help-card-{}",m.id))).flex_1().min_w_0().p_5().border_1().border_color(rgb(0xe2e8f0)).bg(rgb(0xffffff))
                    .child(div().h_flex().justify_between().gap_2()
                        .child(div().on_prepaint({let id=m.id.clone();let label=m.name.clone();move|bounds,window,_|{targets.record("catalog",&id,&label,[f32::from(bounds.origin.x),f32::from(bounds.origin.y),f32::from(bounds.size.width),f32::from(bounds.size.height)],window.content_mask().bounds);if let Some(reveal)=&reveal{let remaining=reveal.get();if remaining>0{reveal.set(remaining-1);window.request_autoscroll(bounds);window.request_animation_frame();}}}}).child(Link::new(SharedString::from(format!("open-help-{}",m.id))).text_size(px(18.)).font_bold().text_color(rgb(0x0f172a)).child(m.name.clone()).on_click(cx.listener(move|_,_,_,cx|cx.emit(Event::Open(id.clone()))))))
                        .child(tag(m.library.clone(),match m.library.as_str(){"ELSE"=>0x9a3412,"Cyclone"=>0x1d4ed8,_=>0x0f766e})))
                    .child(div().mt_2().h(px(44.)).overflow_hidden().text_size(px(13.)).text_color(rgb(0x64748b)).child(m.description.clone()))
                    .child(div().h_flex().flex_wrap().gap_2().mt_3().child(tag(sound_label(m.sound_for(&self.platform)).to_owned(),0x64748b)).child(tag(status_label(&m.native_test.status).to_owned(),color)))
                    .child(div().mt_2().text_size(px(11.)).text_color(rgb(0x64748b)).child(m.inventory.as_ref().map(|v|format!("{} objects · {} controls · {} connections",v.object_count,v.interactive_control_count,v.connection_count)).unwrap_or_else(||"Inventory unavailable".into())))
                    .child(div().mt_1().text_size(px(11.)).text_color(rgb(0x64748b)).child(m.file_dependencies.as_ref().map(|d|format!("{} files · {} missing · {} unbundled · {} dynamic · {} dialogs",d.file_count,d.missing_file_count,d.unbundled_file_count,d.dynamic_reference_count,d.dialog_count)).unwrap_or_else(||"File dependencies unmeasured".into())))
                    .child(div().mt_1().text_size(px(11.)).text_color(rgb(0x64748b)).child(format!("{} interactions: {} · {} controls exercised · {} steps",self.platform,status_label(&interaction.status),interaction.controls_exercised,interaction.steps_executed)))
                    .when_some(m.audition_tests.get(&self.platform),|view,test|view.child(div().text_size(px(11.)).mt_1().text_color(rgb(0x0369a1)).child(format!("Audition: {} · {} messages · {} errors",test["status"].as_str().unwrap_or("unknown"),test["console_message_count"],test["console_error_count"]))))
                    .child(div().h_flex().justify_between().items_center().gap_2().mt_2().child(div().text_size(px(11.)).text_color(rgb(0x64748b)).child(format!("Console: {count} messages · {errors} errors · native audit"))).child(Button::new(SharedString::from(format!("help-details-{}",m.id))).label("Details").small().on_click(cx.listener(move|page,_,_,cx|{page.expanded=if page.expanded.as_ref()==Some(&detail_id){None}else{Some(detail_id.clone())};cx.notify();}))))
                    .when(self.expanded.as_deref()==Some(m.id.as_str()),|card|card.child(div().v_flex().gap_2().mt_3().text_size(px(12.)).text_color(rgb(0x475569)).child(m.sound_evidence.clone()).child(m.native_test.scope.clone()).when_some(m.audition_tests.get(&self.platform),|view,test|view.child(div().child(format!("Latest {} audition: {} · {} console messages · {} errors · {}s · {}",self.platform,test["status"].as_str().unwrap_or("unknown"),test["console_message_count"],test["console_error_count"],test["elapsed_seconds"],test["audio"]["path"].as_str().unwrap_or("audio evidence in host storage"))))).child(m.inventory.as_ref().map(|v|format!("{} total nodes · {} subpatches · {} arrays. Static source counts include nested subpatches; external abstractions are not expanded.",v.node_count,v.subpatch_count,v.array_count)).unwrap_or_default()).when_some(m.file_dependencies.as_ref(),|view,d|view.child(div().child(format!("Files: {} direct · {} total unique inputs/abstractions · {} output destinations. Static candidates, including conditional examples.",d.direct_file_count,d.file_count,d.output_file_count))).children(d.files.iter().map(|file|div().child(format!("{} · {} · {} · {} · {}{}",file.reference,file.kind,file.usage,file.status,file.resolved.as_deref().unwrap_or("unresolved"),if file.direct{""}else{" (indirect)"})))))
                    .children(m.native_test.diagnostics.iter().map(|line|div().text_color(rgb(0xb91c1c)).child(line.clone())))))
            })).children((records.len()..columns).map(|_|div().flex_1().min_w_0())).id(SharedString::from(format!("help-row-{row}")))
        }).collect::<Vec<_>>();
        div().v_flex().size_full().min_h_0().bg(rgb(0xfafafa)).text_color(rgb(0x0f172a))
            .child(div().id("help-catalog-filters").v_flex().gap_3().p_5().flex_shrink_0().max_h(px((f32::from(window.viewport_size().height)*0.6).max(160.))).overflow_y_scroll()
                .child(div().h_flex().gap_3().items_center().child(Input::new(&self.input).flex_1().rounded_full().bg(rgb(0xffffff)).text_color(rgb(0x0f172a))).child(Button::new("help-duration").label(format!("{duration}s ▾")).small().dropdown_menu(move|mut menu,_,_|{for seconds in [1u64,2,3,4,5,15,30,60,120,300]{let target=target.clone();menu=menu.item(PopupMenuItem::new(format!("{seconds} seconds")).checked(seconds==duration).on_click(move|_,_,cx|{let _=target.update(cx,|_,cx|cx.emit(Event::Duration(seconds)));}));}menu})).child(Button::new("help-play-results").label("Play results").small().disabled(matched==0).on_click(cx.listener(|_,_,_,cx|cx.emit(Event::Play)))).child(Button::new("help-back").label("Back to Pd").small().on_click(cx.listener(|_,_,_,cx|cx.emit(Event::Back)))))
                .child(div().h_flex().flex_wrap().gap_2().children(["All","Examples","Tests","ELSE","Cyclone","Vanilla"].into_iter().map(|library|{
                    let count=self.records.iter().filter(|r|library=="All"||r.metadata.library==library).count();
                    Button::new(SharedString::from(format!("help-library-{library}"))).label(format!("{library}  {count}")).small().rounded_full().bg(rgb(if self.library==library{0xe2e8f0}else{0xffffff})).text_color(rgb(0x0f172a)).on_click(cx.listener(move|page,_,_,cx|{page.library=library.into();cx.notify();}))
                })).child(Button::new("help-filters").label("Filters").small().on_click(cx.listener(|page,_,_,cx|{page.filters_open=!page.filters_open;cx.notify();}))))
                .when(self.filters_open,|view|view
                    .child(div().h_flex().flex_wrap().items_center().gap_2().child("Sound").children(["all","on_load","after_interaction","silent","no_sound_observed","unknown"].into_iter().map(|value|Button::new(SharedString::from(format!("sound-{value}"))).label(if value=="all"{"All sound states".into()}else{sound_label(value).to_owned()}).small().bg(rgb(if self.sound==value{0xe2e8f0}else{0xffffff})).text_color(rgb(0x0f172a)).on_click(cx.listener(move|page,_,_,cx|{page.sound=value.into();cx.notify();})))))
                    .child(div().h_flex().flex_wrap().items_center().gap_2().child("Native test").children(["all","pass","ok","fail","not_tested"].into_iter().map(|value|Button::new(SharedString::from(format!("status-{value}"))).label(if value=="all"{"All results".into()}else{status_label(value).to_owned()}).small().bg(rgb(if self.status==value{0xe2e8f0}else{0xffffff})).text_color(rgb(0x0f172a)).on_click(cx.listener(move|page,_,_,cx|{page.status=value.into();cx.notify();}))))))
                .when(self.filters_open,|view|view
                    .child(div().h_flex().flex_wrap().gap_2().child("Files").children([("all","All file states"),("with","Has file references"),("without","No file references"),("missing","Missing files"),("unbundled","Not bundled"),("runtime","Dynamic / dialogs")].into_iter().map(|(value,label)|Button::new(SharedString::from(format!("files-{value}"))).label(label).small().selected(self.files==value).on_click(cx.listener(move|page,_,_,cx|{page.files=value.into();cx.notify();})))))
                    .child(div().h_flex().flex_wrap().gap_2().child("Controls").children([("all","All controls"),("with","Has controls"),("without","No controls")].into_iter().map(|(value,label)|Button::new(SharedString::from(format!("controls-{value}"))).label(label).small().selected(self.controls==value).on_click(cx.listener(move|page,_,_,cx|{page.controls=value.into();cx.notify();})))))
                    .child(div().h_flex().flex_wrap().gap_2().child("Console").children([("all","All counts"),("clean","No errors"),("errors","Has errors"),("unknown","Unmeasured")].into_iter().map(|(value,label)|Button::new(SharedString::from(format!("console-{value}"))).label(label).small().selected(self.console==value).on_click(cx.listener(move|page,_,_,cx|{page.console=value.into();cx.notify();})))))
                    .child(div().h_flex().flex_wrap().gap_2().child("Audition test").children([("all","All auditions"),("pass","Pass"),("fail","Fail"),("incomplete","Incomplete"),("not_tested","Not tested")].into_iter().map(|(value,label)|Button::new(SharedString::from(format!("audition-{value}"))).label(label).small().selected(self.audition==value).on_click(cx.listener(move|page,_,_,cx|{page.audition=value.into();cx.notify();})))))
                    .child(div().h_flex().flex_wrap().gap_2().child("Test platform").children(["native","android","wasm"].into_iter().map(|value|Button::new(SharedString::from(format!("platform-{value}"))).label(value).small().selected(self.platform==value).on_click(cx.listener(move|page,_,_,cx|{page.platform=value.into();cx.notify();})))))
                    .child(div().h_flex().flex_wrap().gap_2().child("Interaction test").children([("all","All interactions"),("recorded","Recorded"),("pass","Pass"),("fail","Fail"),("not_tested","Not tested")].into_iter().map(|(value,label)|Button::new(SharedString::from(format!("interaction-{value}"))).label(label).small().selected(self.interaction==value).on_click(cx.listener(move|page,_,_,cx|{page.interaction=value.into();cx.notify();}))))))
                .child(div().text_size(px(13.)).text_color(rgb(0x64748b)).child(format!("{matched} / {} patches · Sound and console counts describe captured tests, not complete interactive coverage.",self.records.len()))))
            .child(div().id("help-catalog-results").track_scroll(&self.results_scroll).flex_1().min_h_0().overflow_y_scroll().px_5().children(rows).when(matched==0,|view|view.child(div().p_6().child("No patches match these filters."))))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test] fn metadata_is_unique_and_does_not_turn_missing_measurements_into_zero(){
        let file:File=serde_json::from_str(include_str!("help-metadata-test.json")).unwrap();assert_eq!(file.schema_version,1);
        let ids=file.entries.iter().map(|e|&e.id).collect::<std::collections::BTreeSet<_>>();assert_eq!(ids.len(),file.entries.len());
        for e in &file.entries{
            let files=e.file_dependencies.as_ref().expect("Every help patch has file dependency metadata");assert!(files.direct_file_count<=files.file_count);assert!(files.missing_file_count+files.unbundled_file_count<=files.file_count);
            let inventory=e.inventory.as_ref().expect("Every bundled help has a source inventory");assert!(inventory.node_count>=inventory.object_count);
            for platform in ["native","android","wasm"]{let result=e.interaction_tests.get(platform).expect("Every platform has an explicit result");assert!(["pass","fail","recorded","not_tested"].contains(&result.status.as_str()));if result.status=="not_tested"{assert_eq!(result.controls_exercised,0);assert_eq!(result.steps_executed,0);}}
            assert!(["ELSE","Cyclone","Vanilla"].contains(&e.library.as_str()));if e.native_test.status=="not_tested"{assert!(e.native_test.console_message_count.is_none());}if let (Some(messages),Some(errors))=(e.native_test.console_message_count,e.native_test.console_error_count){assert!(errors<=messages);}if e.native_test.status=="ok"{assert!(e.native_test.diagnostics.is_empty());}}

        assert_eq!(file.entries.iter().find(|e|e.id=="else-help-arpeggiator-help.pd").unwrap().sound_behavior,"after_interaction");
    }
}
