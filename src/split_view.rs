//! Selection, space-aware splits, and independent audio hosts for multiple canvases.
use std::{cell::{Cell,RefCell},rc::Rc};
use gpui_kit::{prelude::*,*};
use gpui_kit::base::ElementExt;
use gpui_kit::component::StyledExt;

#[derive(Default)]
pub(crate) struct Selection{pub ids:Vec<String>,anchor:Option<String>}
impl Selection{
    pub fn click(&mut self,id:&str,order:&[String],toggle:bool,range:bool){
        if range{if let Some((a,b))=self.anchor.as_ref().and_then(|a|order.iter().position(|v|v==a)).zip(order.iter().position(|v|v==id)){
            let selected=order[a.min(b)..=a.max(b)].to_vec();
            if !toggle{self.ids.clear();}for value in selected{if !self.ids.contains(&value){self.ids.push(value);}}return;
        }}
        if toggle{if let Some(index)=self.ids.iter().position(|v|v==id){self.ids.remove(index);}else{self.ids.push(id.into());}}
        else{self.ids=vec![id.into()];}self.anchor=Some(id.into());
    }
}
#[derive(Clone,Debug,PartialEq,serde::Serialize,serde::Deserialize)]
pub(crate) enum Layout{Pane(usize),Split{horizontal:bool,first:Box<Layout>,second:Box<Layout>}}
/// Restore settings without firing bangs, buttons, or note events on focus changes.
pub(crate) fn persistent_control(node:&crate::model::Node)->bool{node.kind=="floatatom"||node.widget().is_some_and(|w|matches!(w.name.as_str(),"tgl"|"hsl"|"vsl"|"hradio"|"vradio"|"nbx"|"knob"|"slider"|"numbox~"))}
impl Layout{
    pub fn state(&self)->serde_json::Value{match self{Self::Pane(i)=>serde_json::json!({"pane":i}),Self::Split{horizontal,first,second}=>serde_json::json!({"axis":if *horizontal{"horizontal"}else{"vertical"},"first":first.state(),"second":second.state()})}}
}
/// Recursively compare the worst fitted scale. Balanced cuts also form useful grids.
pub(crate) fn arrange(size:[f32;2],patches:&[[f32;2]])->Option<Layout>{
    fn solve(size:[f32;2],patches:&[[f32;2]],start:usize)->(f32,Layout){
        if patches.len()==1{let p=patches[0];return ((size[0]/p[0].max(1.)).min((size[1]-100.).max(1.)/p[1].max(1.)),Layout::Pane(start));}
        let middle=patches.len()/2;let fraction=middle as f32/patches.len() as f32;
        let mut best=None;
        for horizontal in [true,false]{
            let axis=usize::from(!horizontal);let mut a=size;let mut b=size;a[axis]=(size[axis]-5.)*fraction;b[axis]=(size[axis]-5.)*(1.-fraction);
            let (sa,first)=solve(a,&patches[..middle],start);let(sb,second)=solve(b,&patches[middle..],start+middle);
            let score=sa.min(sb);if best.as_ref().is_none_or(|(s,_)|score>*s){best=Some((score,Layout::Split{horizontal,first:Box::new(first),second:Box::new(second)}));}
        }best.unwrap()
    }
    if patches.is_empty(){None}else{Some(solve(size,patches,0).1)}
}
impl Layout{
    fn remove(self,index:usize)->Option<Self>{match self{Self::Pane(i)=>if i==index{None}else{Some(Self::Pane(i))},Self::Split{horizontal,first,second}=>match(first.remove(index),second.remove(index)){(Some(first),Some(second))=>Some(Self::Split{horizontal,first:Box::new(first),second:Box::new(second)}),(a,b)=>a.or(b)}}}
    fn insert(self,index:usize,target:usize,side:&str)->Self{match self{Self::Pane(i)if i==target=>{let(horizontal,before)=match side{"left"=>(true,true),"right"=>(true,false),"top"=>(false,true),_=>(false,false)};let(a,b)=if before{(Self::Pane(index),Self::Pane(i))}else{(Self::Pane(i),Self::Pane(index))};Self::Split{horizontal,first:Box::new(a),second:Box::new(b)}},Self::Split{horizontal,first,second}=>Self::Split{horizontal,first:Box::new(first.insert(index,target,side)),second:Box::new(second.insert(index,target,side))},other=>other}}
    pub fn moved(&self,index:usize,target:usize,side:&str)->Self{if index==target{return self.clone();}self.clone().remove(index).map(|tree|tree.insert(index,target,side)).unwrap_or_else(||self.clone())}
}
pub(crate) struct DocumentArea{pub layout:Layout,pub views:Vec<Entity<PanelView>>}
impl DocumentArea{pub fn configure(&mut self,layout:Layout,views:Vec<Entity<PanelView>>,cx:&mut Context<Self>){if self.layout!=layout||self.views!=views{self.layout=layout;self.views=views;cx.notify();}}}
impl Render for DocumentArea{
 fn render(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement{
  fn build(layout:&Layout,views:&[Entity<PanelView>],path:usize)->AnyElement{match layout{
   Layout::Pane(i)=>div().size_full().min_w_0().min_h_0().child(views[*i].clone()).into_any_element(),
   Layout::Split{horizontal,first,second}=>{use gpui_kit::component::resizable::{h_resizable,v_resizable,resizable_panel};let id=("pd-document-split",path);(if *horizontal{h_resizable(id)}else{v_resizable(id)}).child(resizable_panel().child(build(first,views,path*2))).child(resizable_panel().child(build(second,views,path*2+1))).into_any_element()}
  }}
  div().id("pd-document-area").size_full().min_w_0().min_h_0().overflow_hidden().child(build(&self.layout,&self.views,1))
 }
}
#[derive(Clone)]pub(crate) struct TocDrag{pub id:String,pub title:String}
impl Render for TocDrag{fn render(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement{div().px_2().py_1().bg(rgb(0xe9f2ff)).child(self.title.clone())}}
pub(crate) const ASSISTANT_SESSION:u64=9_000_000;
pub(crate) const ASSISTANT_SCRATCH:u64=9_000_001;
pub(crate) struct Hosts{pub restoring:Cell<bool>,pub play_requests:RefCell<Vec<u64>>,pub base:Rc<dyn crate::EditorHost>,pub active:Cell<u64>,channels:RefCell<std::collections::BTreeMap<u64,std::rc::Weak<Host>>>,volume:Cell<f32>,muted:Cell<bool>}
impl Hosts{
    pub fn channel(&self,key:u64)->Option<Rc<Host>>{self.channels.borrow().get(&key).and_then(|h|h.upgrade())}
    pub fn master(&self)->(f32,bool){(self.volume.get(),self.muted.get())}
    pub fn new(base:Rc<dyn crate::EditorHost>)->Rc<Self>{let volume=base.output_levels().map(|v|v[6]).unwrap_or(0.4);Rc::new(Self{restoring:Cell::new(false),play_requests:Default::default(),base,active:Cell::new(0),channels:Default::default(),volume:Cell::new(volume),muted:Cell::new(false)})}
    pub fn select(&self,keys:&[u64]){for(id,host)in self.channels.borrow().iter(){if let Some(host)=host.upgrade(){host.set_enabled(host.controller.get()||*id==ASSISTANT_SCRATCH||keys.contains(id));}}}
    pub fn set_volume(&self,value:f32){self.volume.set(value.clamp(0.,1.));for host in self.channels.borrow().values().filter_map(|h|h.upgrade()){host.apply();}}
    pub fn set_mute(&self,value:bool){self.muted.set(value);for host in self.channels.borrow().values().filter_map(|h|h.upgrade()){host.apply();}}
    pub fn control(&self,key:Option<u64>,command:&str,value:f32)->Result<(),String>{
        if key.is_none(){match command{"volume"=>self.set_volume(value),"mute"=>self.set_mute(value!=0.),"start"|"stop"=>{for host in self.channels.borrow().values().filter_map(|h|h.upgrade()).filter(|h|h.enabled.get()&&!h.controller.get()){if command=="start"{self.play_requests.borrow_mut().push(host.id);}else{crate::EditorHost::dispatch(&*host,"stop","")?;}}},_=>return Err("Unknown session control".into())}return Ok(());}
        if command=="route"{return self.base.session_audio_routes(&serde_json::json!({"action":"connect","document":key.unwrap(),"to":if value!=0.{"scratch"}else{"session"}}).to_string())?.map(|_|()).ok_or("This host does not support document audio routing".into());}
        let host=self.channels.borrow().get(&key.unwrap()).and_then(|h|h.upgrade()).ok_or("Unknown session channel")?;
        match command{"volume"=>host.gain.set(value.clamp(0.,1.)),"mute"=>host.muted.set(value!=0.),"start"=>{self.play_requests.borrow_mut().push(host.id);return Ok(());},"stop"=>return crate::EditorHost::dispatch(&*host,"stop",""),_=>return Err("Unknown session control".into())}host.apply();Ok(())
    }
    pub fn control_event(&self,text:&str)->bool{let Some(text)=text.strip_prefix("__GPUI_SESSION__:")else{return false;};if self.restoring.get(){return true;}let mut fields=text.splitn(3,':');let Some(target)=fields.next()else{return true;};let Some(command)=fields.next()else{return true;};let value=fields.next().and_then(|s|s.trim().parse::<f32>().ok()).unwrap_or(1.);let key=if target=="all"{None}else{match target.parse(){Ok(key)=>Some(key),Err(_)=>return true}};let _=self.control(key,command,value);true}
    pub fn levels(&self)->[f32;7]{if let Some(levels)=self.base.session_mix_levels(){return levels;}let mut sum=[0.;2];let mut peak=[0.;2];let mut running=false;for host in self.channels.borrow().values().filter_map(|h|h.upgrade()).filter(|h|h.enabled.get()&&!h.controller.get()){if let Some(v)=host.local.output_levels(){running|=v[0]>0.;for c in 0..2{sum[c]+=10_f32.powf(v[2+c]/10.);peak[c]+=10_f32.powf(v[4+c]/20.);}}}let db=|v:f32|if v>0.00001{20.*v.log10()}else{-100.};[if running{1.}else{0.},if self.muted.get(){1.}else{0.},db(sum[0].sqrt()),db(sum[1].sqrt()),db(peak[0]),db(peak[1]),self.volume.get()]}
}
pub(crate) struct Host{pub shared:Rc<Hosts>,pub id:u64,pub local:Rc<dyn crate::EditorHost>,pub controller:Cell<bool>,pub enabled:Cell<bool>,pub muted:Cell<bool>,pub gain:Cell<f32>,wants_running:Cell<bool>}
impl Host{
    pub fn new(shared:Rc<Hosts>,id:u64)->Result<Rc<Self>,String>{let local=if id==0{shared.base.clone()}else{shared.base.fork_session(id)?};let host=Rc::new(Self{shared:shared.clone(),id,local,controller:Cell::new(id==ASSISTANT_SESSION),enabled:Cell::new(id==0||id==ASSISTANT_SESSION||id==ASSISTANT_SCRATCH),muted:Cell::new(false),gain:Cell::new(1.),wants_running:Cell::new(false)});shared.channels.borrow_mut().insert(id,Rc::downgrade(&host));host.apply();Ok(host)}
    pub fn activate(&self)->Result<(),String>{self.shared.active.set(self.id);Ok(())}
    pub fn active(&self)->bool{self.shared.active.get()==self.id}
    pub fn capture_context(&self){}
    fn apply(&self){if self.local.configure_session_mix(self.gain.get(),!self.enabled.get()||self.muted.get(),self.shared.volume.get(),self.shared.muted.get()){return;}self.local.volume_output(self.shared.volume.get()*self.gain.get());self.local.mute_output(!self.enabled.get()||self.muted.get()||self.shared.muted.get());}
    fn set_enabled(&self,value:bool){if self.enabled.get()==value{return;}if self.enabled.replace(value)!=value{if !value{let _=self.local.dispatch("stop","");}else if self.wants_running.get(){let _=self.local.dispatch("resume","");}}self.apply();}
}
impl crate::EditorHost for Host{
    fn delivered_assets(&self)->std::collections::BTreeMap<String,Vec<u8>>{self.local.delivered_assets()}
    fn prepare_playback(&self,name:&str,sample_id:Option<&str>){self.local.prepare_playback(name,sample_id);}
    fn fork_session(&self,id:u64)->Result<Rc<dyn crate::EditorHost>,String>{self.local.fork_session(id)}
    fn document_context(&self)->Option<String>{self.local.document_context()}
    fn restore_document_context(&self,context:&str)->Result<(),String>{self.local.restore_document_context(context)}
    fn load_settings(&self)->Result<Option<String>,String>{self.local.load_settings()}
    fn save_settings(&self,text:&str)->Result<(),String>{self.local.save_settings(text)}
    fn asset_bytes(&self,name:&str)->Option<Vec<u8>>{self.local.asset_bytes(name)}
    fn assist_asset_bytes(&self,name:&str)->Option<Vec<u8>>{self.local.assist_asset_bytes(name)}
    fn native_files(&self)->bool{self.local.native_files()}
    fn take_help_results(&self)->Vec<serde_json::Value>{self.local.take_help_results()}
    fn output_levels(&self)->Option<[f32;7]>{self.local.output_levels()}
    fn mute_output(&self,value:bool){self.shared.set_mute(value);}
    fn volume_output(&self,value:f32){self.shared.set_volume(value);}
    fn send_message(&self, receiver: &str, selector: &str, values: &[crate::Atom]) -> Result<(), String> {
        self.local.send_message(receiver, selector, values)
    }
    fn dispatch(&self,command:&str,argument:&str)->Result<(),String>{if matches!(command,"start"|"resume"|"example"|"example-document"){self.wants_running.set(true);if command=="example"{self.enabled.set(true);self.apply();}}if command=="stop"{self.wants_running.set(false);}self.local.dispatch(command,argument)}
    fn poll(&self)->Vec<(String,String)>{self.local.poll().into_iter().map(|(command,value)|if command=="event"&&self.shared.control_event(&value){("redraw".into(),String::new())}else{(command,value)}).collect()}
}
#[derive(Clone)]pub(crate) struct PaneDrag{pub key:u64}
impl Render for PaneDrag{fn render(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement{div().px_2().py_1().bg(rgb(0xe9f2ff)).child("Move Pd document")}}
pub(crate) fn drop_side(bounds:[f32;4],position:[f32;2])->&'static str{
 let x=((position[0]-bounds[0])/bounds[2].max(1.)).clamp(0.,1.);let y=((position[1]-bounds[1])/bounds[3].max(1.)).clamp(0.,1.);
 if x.min(1.-x)<y.min(1.-y){if x<0.5{"left"}else{"right"}}else if y<0.5{"top"}else{"bottom"}
}
pub(crate) struct Pane{pub key:u64,pub example:Option<String>,pub editor:Entity<crate::Editor>,pub host:Rc<Host>,pub view:Entity<PanelView>,pub loaded:bool}
pub(crate) struct PanelView{pub key:u64,pub editor:Entity<crate::Editor>,pub workspace:WeakEntity<crate::Workspace>,pub bounds:Rc<Cell<Option<[f32;4]>>>,pub drop_preview:Option<&'static str>}
impl Focusable for PanelView{fn focus_handle(&self,cx:&App)->FocusHandle{self.editor.read(cx).focus_handle(cx)}}
impl Render for PanelView{
    fn render(&mut self,_:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
        let active=self.workspace.upgrade().is_some_and(|w|w.read(cx).split_active()==self.key);
        let rearrange=self.workspace.upgrade().is_some_and(|w|w.read(cx).split_rearrange_enabled());let title=self.editor.read(cx).save_name();let drop_owner=self.workspace.clone();let drop_bounds=self.bounds.clone();
        let workspace=self.workspace.clone();let key=self.key;
        let bounds=self.bounds.clone();
        div().relative().id("split-pd-pane").v_flex().size_full().min_h_0().min_w_0().border_1().border_color(if active{rgb(0x4185cd)}else{rgba(0x88888844)})
            .on_prepaint(move|b,_,_|bounds.set(Some([f32::from(b.origin.x),f32::from(b.origin.y),f32::from(b.size.width),f32::from(b.size.height)])))
            .capture_any_mouse_down(move|event,window,cx|{let double=event.click_count>=2;let _=workspace.update(cx,|w,cx|{let result=if double{w.focus_document(key,window,cx)}else{w.activate_split_pane(key,true,window,cx)};if let Err(error)=result{w.split_error(error,cx);}});})
            .when(key==ASSISTANT_SESSION,|v|v.rounded_lg().bg(rgba(0xe9f2ffe0)))
            .on_drag_move(cx.listener(|this,event:&DragMoveEvent<TocDrag>,_,cx|{if let Some(bounds)=this.bounds.get(){let p=event.event.position;this.drop_preview=Some(drop_side(bounds,[f32::from(p.x),f32::from(p.y)]));cx.notify();}}))
            .on_drop(cx.listener(|this,drag:&TocDrag,window,cx|{this.drop_preview=None;let Some(bounds)=this.bounds.get()else{return;};let p=window.mouse_position();let side=drop_side(bounds,[f32::from(p.x),f32::from(p.y)]);let _=this.workspace.update(cx,|w,cx|{if let Err(error)=w.drop_toc_document(&drag.id,this.key,side,cx){w.split_error(error,cx);}});cx.notify();}))
            .on_mouse_up_out(MouseButton::Left,cx.listener(|this,_,_,cx|{if this.drop_preview.take().is_some(){cx.notify();}}))
            .when(rearrange,|d|d.on_drop(move|drag:&PaneDrag,window,cx|{let Some(bounds)=drop_bounds.get()else{return;};let position=window.mouse_position();let side=drop_side(bounds,[f32::from(position.x),f32::from(position.y)]);let _=drop_owner.update(cx,|w,cx|{let _=w.move_split_document(drag.key,key,side,window,cx);});})
                .child(div().id(SharedString::from(format!("move-document-{key}"))).h(px(25.)).flex_shrink_0().px_2().h_flex().items_center().bg(rgba(0xe9f2ffdd)).text_size(px(11.)).cursor_move().child(title)
                    .on_drag(PaneDrag{key},|drag,_,_,cx|{cx.stop_propagation();cx.new(|_|drag.clone())})))
            .child(div().flex_1().min_h_0().child(self.editor.clone()))
            .when_some(self.drop_preview,|d,side|d.child(div().absolute().bg(rgba(0x4185cd33)).border_2().border_color(rgb(0x4185cd)).when(matches!(side,"left"|"right"),|d|d.top_0().bottom_0().w(relative(0.5)).when(side=="left",|d|d.left_0()).when(side=="right",|d|d.right_0())).when(matches!(side,"top"|"bottom"),|d|d.left_0().right_0().h(relative(0.5)).when(side=="top",|d|d.top_0()).when(side=="bottom",|d|d.bottom_0()))))
    }
}
#[cfg(test)]
mod tests{
    use super::{Selection,Layout,arrange,Host,Hosts,persistent_control};
    use std::{cell::{Cell,RefCell},rc::Rc};
    #[test]fn moving_documents_preserves_every_leaf(){
        fn leaves(l:&Layout,out:&mut Vec<usize>){match l{Layout::Pane(i)=>out.push(*i),Layout::Split{first,second,..}=>{leaves(first,out);leaves(second,out);}}}
        let original=arrange([1400.,900.],&[[400.,300.];4]).unwrap();
        for side in ["left","right","top","bottom"]{let moved=original.moved(0,3,side);let mut ids=vec![];leaves(&moved,&mut ids);ids.sort();assert_eq!(ids,vec![0,1,2,3]);}
    }
    #[test]fn switching_focus_does_not_retrigger_bangs(){let node=|text:&str|crate::model::Node{kind:"obj".into(),text:text.into(),x:0.,y:0.};assert!(!persistent_control(&node("bng 20")));assert!(!persistent_control(&node("else/button")));assert!(!persistent_control(&node("else/keyboard")));assert!(persistent_control(&node("tgl 20")));assert!(persistent_control(&node("hsl 128 20 0 1")));}
    #[test]fn modifier_selection_supports_ranges_and_toggling(){let order=["a","b","c","d"].map(str::to_owned);let mut s=Selection::default();s.click("b",&order,false,false);s.click("d",&order,true,false);assert_eq!(s.ids,["b","d"]);s.click("d",&order,true,false);assert_eq!(s.ids,["b"]);s.click("a",&order,false,true);assert_eq!(s.ids,["a","b","c","d"]);s.click("c",&order,false,false);assert_eq!(s.ids,["c"]);}
    #[test]fn spacing_accounts_for_patch_shape_and_window_shape(){let portrait=[[400.,800.];2];let landscape=[[1000.,250.];2];assert!(matches!(arrange([1400.,900.],&portrait),Some(Layout::Split{horizontal:true,..})));assert!(matches!(arrange([800.,1100.],&landscape),Some(Layout::Split{horizontal:false,..})));let grid=arrange([1400.,900.],&[[500.,300.];4]).unwrap();assert!(grid.state().to_string().contains("vertical"));assert!(grid.state().to_string().contains("horizontal"));assert!(arrange([800.,600.],&[]).is_none());}
    #[test]fn selected_sessions_keep_independent_audio_and_controls(){
        #[derive(Default)]struct Fake{calls:RefCell<Vec<String>>,volume:Cell<f32>,muted:Cell<bool>}
        impl crate::EditorHost for Fake{
            fn fork_session(&self,_:u64)->Result<Rc<dyn crate::EditorHost>,String>{Ok(Rc::new(Self::default()))}
            fn dispatch(&self,c:&str,_:&str)->Result<(),String>{self.calls.borrow_mut().push(c.into());Ok(())}
            fn poll(&self)->Vec<(String,String)>{vec![("event".into(),"alive".into())]}
            fn volume_output(&self,v:f32){self.volume.set(v);}
            fn mute_output(&self,v:bool){self.muted.set(v);}
            fn output_levels(&self)->Option<[f32;7]>{Some([1.,f32::from(self.muted.get()),-20.,-20.,-15.,-15.,self.volume.get()])}
        }
        use crate::EditorHost;
        let base=Rc::new(Fake::default());let hosts=Hosts::new(base.clone());let a=Host::new(hosts.clone(),0).unwrap();let b=Host::new(hosts.clone(),1).unwrap();
        hosts.select(&[0,1]);hosts.control(None,"start",1.).unwrap();assert_eq!(*hosts.play_requests.borrow(),[0,1]);hosts.play_requests.borrow_mut().clear();a.dispatch("start", "a").unwrap();b.dispatch("start","b").unwrap();let calls=base.calls.borrow().len();b.activate().unwrap();a.activate().unwrap();assert_eq!(base.calls.borrow().len(),calls);assert_eq!(a.poll().len(),1);assert_eq!(b.poll().len(),1);
        hosts.set_volume(0.8);hosts.control(Some(1),"volume",0.25).unwrap();assert!((b.output_levels().unwrap()[6]-0.2).abs()<0.001);assert_eq!(base.volume.get(),0.8);
        assert!(hosts.control_event("__GPUI_SESSION__:1:mute: 1"));assert_eq!(b.output_levels().unwrap()[1],1.);assert!(!base.muted.get());
        hosts.set_mute(true);assert!(base.muted.get());hosts.set_mute(false);assert!(!base.muted.get());assert_eq!(b.output_levels().unwrap()[1],1.);
        hosts.select(&[1]);assert_eq!(base.calls.borrow().last().unwrap(),"stop");hosts.select(&[0,1]);assert_eq!(base.calls.borrow().last().unwrap(),"resume");
    }
}
