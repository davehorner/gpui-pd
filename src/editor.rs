use crate::model::{Node, Patch, Wire};
use gpui_kit::component::{
    button::Button,
    dock::{BasePanel, Panel, PanelEvent},
    input::{Input, InputState},
    *,
};
use gpui_kit::{prelude::*, *};
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};
actions!(pd_editor, [ShowConsole,ShowJavaScript]);

#[derive(Clone)]
struct RuntimeFrame{owner:u32,name:String,patch:Patch,undo:Vec<History>,redo:Vec<History>}

enum Drag {
    Pad {id:u32,node:Node,x:f32,y:f32},
    Keyboard {id:u32,node:Node,note:f32},
    RuntimeArray{id:u32,frame:(f32,f32,f32,f32),range:[f32;2],last:(usize,f32)},
    Gop {id:u32,node:Node,start:Point<Pixels>,value:f32},
    Marquee {
        start: (f32, f32),
        current: (f32, f32),
        base: BTreeSet<usize>,
    },
    Object {
        positions: Vec<(usize, f32, f32)>,
        start: Point<Pixels>,
        moved: bool,
    },
    Control {
        index: usize,
        start: Point<Pixels>,
        value: f32,
    },
    Array {
        path: Vec<usize>,
        index: usize,
        frame: (f32, f32, f32, f32),
        last: (usize,f32),
    },
}
#[derive(Clone)]
struct History {
    patch: Patch,
    arrays: bool,
}
#[derive(Clone,Copy)]
struct CanvasViewState {
    zoom:f32,
    offset:Point<Pixels>,
    padding:(f32,f32),
    auto_home:bool,
}
struct DocumentTab {
    share_new:bool,
    context:Option<String>,
    id:u64,patch:Patch,name:String,description:Option<String>,sample_id:Option<String>,
    path:Vec<usize>,next_id:u32,undo:Vec<History>,redo:Vec<History>,dirty:bool,edit_mode:bool,
    view:CanvasViewState,frames:Vec<RuntimeFrame>,values:BTreeMap<String,f32>,
    conversation:crate::assistant_document::Document,conversation_scroll:ScrollHandle,
    conversation_input:Entity<gpui_kit::component::input::TextareaState>,
}
pub(crate) struct DocumentSnapshot{pub name:String,pub source:String,pub dirty:bool,pub context:Option<String>}
pub struct Editor {
    share_new:bool,
    session_tab:Option<(u64,u64)>,
    speech_identity:String,
    pub(crate) shared_toolbar:bool,pub(crate) workspace_overlay:bool,
    pub(crate) auto_start:bool,
    pub(crate) pane_active:bool,
    document_tabs:Vec<DocumentTab>,document_tab_id:u64,next_document_tab_id:u64,
    interaction_recorder:crate::interaction::Recorder,
    help_console:Option<crate::help_audition::Console>,
    help_interactions:crate::interaction::Recorder,
    pressed_buttons:BTreeSet<u32>,
    host_canvas_scope:Option<u32>,
    host_window_origin:(f32,f32),
    pictures:BTreeMap<String,Option<(std::sync::Arc<gpui_kit::Image>,f32,f32)>>,
    pub(crate) cancel_scripts:bool,
    pub(crate) console_generation:u64,
    console_clear_generation:u64,
    pub(crate) script_requested:Option<String>, pub(crate) onload_source:Option<String>, pub(crate) script_source_requested:Option<String>,
    pub(crate) host_bridge: Rc<dyn crate::EditorHost>,
    pub patch: Patch,
    pub document_name: String,
    pub sample_info: Option<String>,
    pub sample_id: Option<String>,
    path: Vec<usize>,
    focus: FocusHandle,
    selected: Option<usize>,
    selection: BTreeSet<usize>,
    clipboard: Option<String>,
    paste_serial: u32,
    zoom: f32,
    canvas_scroll: ScrollHandle,
    canvas_padding: (f32,f32),
    pub(crate) content_bounded:bool,
    canvas_home_pending: bool,
    canvas_auto_home: bool,
    fit_restore: Option<CanvasViewState>,
    overlay_view:Option<(CanvasViewState,Option<CanvasViewState>)>,
    mouse_pan: crate::canvas_pan::MousePan,
    canvas_press_value: Option<(u32,f32)>,
    find_input: Entity<InputState>,
    show_find: bool,
    last_find: Option<u32>,
    pointer: (f32, f32),
    agent_pointer:Option<(f32,f32,bool)>,
    agent_follow:crate::assistant_view::PointerFollow,
    tour_placement:Option<crate::tour_layout::Rect>,
    tour_band:bool,
    pub(crate) assistant_document:crate::assistant_document::Document,
    pub(crate) conversation_scroll:ScrollHandle,
    conversation_input:Entity<gpui_kit::component::input::TextareaState>,
    document_upload:Option<(serde_json::Value,String)>,
    pub(crate) multi_view_parent:bool,
    pub(crate) preferences:crate::settings::Preferences,
    source_layout:crate::tour_layout::SourceStrip,
    source_layout_key:String,
    agent_scene:crate::assistant_scene::Scene,
    narration_comments:BTreeSet<u32>,
    tour_comment:crate::narration_comment::Transient,
    agent_source_links:Rc<std::cell::RefCell<BTreeMap<usize,[f32;4]>>>,
    agent_wire:Option<Wire>,
    agent_reveal:Option<(f32,f32,web_time::Instant)>,
    selected_wire: Option<usize>,
    pending_wire: Option<(usize, usize)>,
    drag: Option<Drag>,
    edit_mode: bool,
    pub(crate) toolbar_visible: bool,
    pub(crate) dirty: bool,
    pending_structure: bool,
    next_id: u32,
    engine_started: bool,
    restore_arrays: bool,
    replace_document: bool,
    undo: Vec<History>,
    redo: Vec<History>,
    object_input: Entity<InputState>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    values: BTreeMap<String, f32>,
    bang_flashes:BTreeMap<String,web_time::Instant>,
    gops:BTreeMap<u32,crate::gop::View>,
    #[cfg(target_os="android")]last_tap:Option<(std::time::Instant,(f32,f32))>,
    runtime_frames:Vec<RuntimeFrame>,
    runtime_arrays:BTreeMap<u32,Vec<f32>>,
    runtime_nodes:BTreeMap<u32,crate::gop::Control>,
    pub logs: Vec<String>,
    pub(crate) script_logs:Vec<String>,
    pub(crate) console_revision:u64,
    error_overlay:crate::assistant_console::Overlay,
    console_recovery:crate::assistant_console::Recovery,
    pub(crate) script_overlay:crate::output_overlay::OutputOverlay,
    script_overlay_task:Option<Task<()>>,
    error_overlay_bounds:Rc<Cell<Option<[f32;4]>>>,
    error_close_bounds:Rc<Cell<Option<[f32;4]>>>,
    pub(crate) script_revision:u64,
    pub audio: String,
}
impl Editor {
    pub(crate) fn set_overlay_view(&mut self,enabled:bool){
        if enabled==self.overlay_view.is_some(){return;}
        if enabled{
            self.overlay_view=Some((CanvasViewState{zoom:self.zoom,offset:self.canvas_scroll.offset(),padding:self.canvas_padding,auto_home:self.canvas_auto_home},self.fit_restore.take()));
            self.zoom=1.;self.canvas_auto_home=false;
            let shift=self.canvas_shift();let target=self.current().nodes.iter().find(|n|n.widget().is_some()||n.kind=="floatatom");
            self.canvas_padding=target.map(|n|((n.x+shift[0]-8.).max(0.),(n.y+shift[1]-28.).max(0.))).unwrap_or((0.,0.));
            self.canvas_home_pending=true;self.source_layout=Default::default();self.source_layout_key.clear();
        }else if let Some((view,fit))=self.overlay_view.take(){
            self.zoom=view.zoom;self.canvas_padding=view.padding;self.canvas_auto_home=view.auto_home;self.canvas_scroll.set_offset(view.offset);self.canvas_home_pending=false;self.fit_restore=fit;self.source_layout_key.clear();
        }
    }
    pub(crate) fn overview_preview(&self,width:f32,height:f32)->AnyElement{
        let patch=self.patch.clone();let mut left=0_f32;let mut top=0_f32;let mut right=1_f32;let mut bottom=1_f32;
        for(i,n)in patch.nodes.iter().enumerate(){let(w,h)=patch.dimensions(i);left=left.min(n.x);top=top.min(n.y);right=right.max(n.x+w);bottom=bottom.max(n.y+h);}
        let zoom=((width-12.).max(1.)/(right-left+12.)).min((height-12.).max(1.)/(bottom-top+12.)).clamp(0.01,1.);
        let shift=[6.-left*zoom,6.-top*zoom];let values=self.values.clone();let labels=patch.nodes.iter().enumerate().filter(|(_,n)|n.widget().is_none()&&n.kind!="array").take(250).map(|(i,n)|{
            div().absolute().left(px(shift[0]+n.x*zoom)).top(px(shift[1]+n.y*zoom)).text_size(px(12.*zoom)).line_height(relative(1.)).text_color(rgb(0)).child(patch.comment_lines(i).join(" ")).into_any_element()
        }).collect::<Vec<_>>();
        div().relative().size_full().overflow_hidden().bg(rgb(0xffffff))
            .child(canvas(|_,_,_|{},move|b,_,window,_|{
                let origin=CanvasSpace{origin:b.origin+point(px(shift[0]),px(shift[1])),zoom};
                for wire in patch.wires.iter().filter(|w|w.from<patch.nodes.len()&&w.to<patch.nodes.len()){let(a,b)=wire_points(&patch,wire);line(window,origin,a,b,1.,0x555555);}
                for(i,node)in patch.nodes.iter().enumerate(){let(w,h)=patch.dimensions(i);
                    if let Some(widget)=node.widget(){let value=patch.ids.get(i).and_then(|id|values.get(&id.to_string())).copied().unwrap_or(widget.initial);paint_widget(window,origin,node,&widget,value,-100.,None,0);}
                    else if let Some(child)=patch.children.get(&i).filter(|p|p.graph_size().is_some()){paint_graph(window,origin,child,node.x,node.y,w,h,0,None);}
                    else if node.kind!="text"&&node.kind!="declare"{rect(window,origin,node.x,node.y,w,h,0xffffff,0);}
                }
            }).absolute().size_full()).children(labels).into_any_element()
    }
    pub(crate) fn document_id(&self)->u64{self.document_tab_id}
    pub(crate) fn document_items(&self)->Vec<(u64,String,bool)>{if self.document_tabs.is_empty(){return vec![(self.document_tab_id,self.document_name.clone(),self.dirty)];}self.document_tabs.iter().map(|t|if t.id==self.document_tab_id{(t.id,self.document_name.clone(),self.dirty)}else{(t.id,t.name.clone(),t.dirty)}).collect()}
    pub(crate) fn restore_arrangement_document(&mut self,document:&crate::arrangement::Document,context:Option<&str>,first:bool,cx:&mut Context<Self>)->Result<u64,String>{
        if first{if let Some(context)=context{self.host_bridge.restore_document_context(context)?;}self.command("load",&document.source,cx)?;self.document_name=document.name.clone();}
        else{self.open_document_source(&document.source,&document.name,context,cx)?;}
        self.dirty=document.dirty;self.remember_document();Ok(self.document_tab_id)
    }
    pub(crate) fn document_snapshot(&mut self,id:u64)->Result<DocumentSnapshot,String>{self.remember_document();let t=self.document_tabs.iter().find(|t|t.id==id).ok_or("Unknown document")?;Ok(DocumentSnapshot{name:t.name.clone(),source:t.patch.source(),dirty:t.dirty,context:t.context.clone()})}
    pub(crate) fn conversation_element(&mut self,rect:crate::tour_layout::Rect,window:&mut Window,cx:&mut Context<Self>)->AnyElement{
        let scroll=self.conversation_scroll.clone();let offset=scroll.offset();let (next,animate)=self.assistant_document.reader.step(f32::from(offset.y),f32::from(scroll.max_offset().y),web_time::Instant::now());
        if (next-f32::from(offset.y)).abs()>0.01{scroll.set_offset(point(offset.x,px(next)));}if animate{window.request_animation_frame();}
        let follow=self.assistant_document.reader.following;
        let conversation_placement=Some(rect);let source_layout:crate::tour_layout::SourceStrip=Default::default();
            use gpui_kit::component::{bubble::{Bubble,BubbleVariant},message::MessageAlignment,text::TextView,menu::PopupMenuItem};
            div().id("assistant-canvas-document").occlude().on_scroll(|_,_,cx|cx.stop_propagation()).v_flex().min_w_0().overflow_hidden().rounded_lg().border_1().border_color(rgba(0x7894b044)).bg(rgba(0xf0f4f838))
                .when_some(conversation_placement,|d,r|d.absolute().left(px(r[0])).top(px(r[1]+if !source_layout.overlay&&!source_layout.below{source_layout.height}else{0.})).w(px(r[2])).h(px(r[3])))
                .when(conversation_placement.is_none(),|d|d.flex_shrink_0().h(relative(0.3)).max_h(px(260.)).min_h_0())
                .child(div().h_flex().items_center().gap_1().px_1().py_1().text_size(px(11.))
                    .child(div().flex_1().min_w_0().whitespace_nowrap().text_ellipsis().child(if self.assistant_document.status.is_empty(){"Assistant conversation".to_owned()}else{format!("Assistant conversation - {}",self.assistant_document.status)}))
                    .child(Button::new("canvas-assistant-voice").label(if crate::speech::state()["enabled"]==true{"Voice: On"}else{"Voice: Off"}).small().on_click(cx.listener(|editor,_,window,cx|{
                        let enabled=crate::speech::state()["enabled"]!=true;
                        let result=editor.set_voice_preference(enabled,cx);
                        if let Err(error)=result{window.push_notification(error,cx);}cx.notify();
                    })))
                    .child(Button::new("canvas-assistant-stop").label("Stop").small().on_click(|_,_,cx|cx.defer(|cx|{let _=crate::control::execute("editor","assistant-stop","",cx);})))
                    .child(Button::new("canvas-assistant-hide").label("Hide").small().on_click(cx.listener(|editor,_,_,cx|{editor.assistant_document.visible=false;cx.notify();}))))
                .child(div().relative().flex_1().min_h_0()
                    .child(div().id("assistant-canvas-messages").on_mouse_down(MouseButton::Left,cx.listener(|editor,_,_,_|editor.assistant_document.reader.following=false)).track_scroll(&self.conversation_scroll).on_prepaint({let scroll=scroll.clone();move|_,window,_|{if follow&&f32::from(scroll.max_offset().y)+f32::from(scroll.offset().y)>0.5{window.request_animation_frame();}}})
                    .on_scroll(cx.listener(|editor,event:&ScrollEvent,window,cx|{let delta=event.delta.pixel_delta(window.line_height());editor.assistant_document.reader.manual_scroll(f32::from(editor.conversation_scroll.offset().y+delta.y),f32::from(editor.conversation_scroll.max_offset().y));if delta.y>px(0.){editor.assistant_document.reader.following=false;}cx.notify();})).size_full().overflow_y_scroll().v_flex().gap_2().p_2().pr(px(16.))
                    .children(self.assistant_document.rows.iter().enumerate().map(|(i,(role,text))|{
                        let user=role=="user";
                        Bubble::new().alignment(if user{MessageAlignment::End}else{MessageAlignment::Start}).with_variant(BubbleVariant::Ghost).rounded_lg().p_2().bg(rgba(if user{0xd6e8ff48}else{0xffffff40}))
                            .child(div().h_flex().items_center().justify_between().gap_2().text_size(px(10.)).text_color(rgb(0x47617b)).child(if user{"You"}else if role=="assistant"{"Assistant"}else{"Status"}).child(Button::new(("copy-conversation-message",i)).label("Copy").xsmall().on_click({let text=text.clone();move|_,_,cx|cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))})))
                            .child(TextView::markdown(("canvas-assistant-message",i),text.clone()).selectable(true))
                            .when(i+1==self.assistant_document.rows.len()&&self.assistant_document.pending_question().is_some(),|bubble|bubble.child(div().h_flex().items_center().gap_2().mt_2()
                                .child(Button::new("canvas-assistant-yes").label("Yes").small().on_click(cx.listener(|editor,_,window,cx|editor.send_conversation_prompt("Yes".into(),false,window,cx))))
                                .child(Button::new("canvas-assistant-no").label("No").small().on_click(cx.listener(|editor,_,window,cx|{if let Err(error)=editor.set_auto_yes(false,cx){editor.logs.push(error);}editor.send_conversation_prompt("No".into(),false,window,cx);})))
                                .child(gpui_kit::component::checkbox::Checkbox::new("canvas-assistant-auto-yes").label("Auto yes").checked(self.preferences.auto_yes).on_click(cx.listener(|editor,checked:&bool,window,cx|{if let Err(error)=editor.set_auto_yes(*checked,cx){window.push_notification(error,cx);}})))))
                    })))
                    .child(gpui_kit::base::Scrollbar::vertical(&self.conversation_scroll).mode(gpui_kit::base::ScrollbarMode::Always)))
                .child(div().v_flex().when(conversation_placement.is_none(),|d|d.flex_row().items_end()).gap_1().p_1().flex_shrink_0()
                    .child(div().w_full().when(conversation_placement.is_none(),|d|d.flex_1()).min_w_0().capture_action(cx.listener(|editor,event:&gpui_kit::component::input::Enter,window,cx|{
                        if editor.conversation_input.read(cx).is_composing(){cx.propagate();return;}
                        cx.stop_propagation();
                        if event.secondary{editor.conversation_input.update(cx,|input,cx|input.replace("\n",window,cx));}
                        else{editor.send_conversation(window,cx);}
                    })).child(gpui_kit::component::input::Textarea::new(&self.conversation_input).h(px(if conversation_placement.is_none(){32.}else{52.})).w_full()))
                    .child(div().h_flex().flex_wrap().flex_shrink_0().justify_end().gap_1().child(gpui_kit::component::button::DropdownButton::new("canvas-assistant-continue-menu").menu_accessibility_label("Choose assistant prompt")
                    .button(Button::new("canvas-assistant-continue").label(self.preferences.primary_prompt(self.assistant_document.quick_prompt_started).to_owned()).on_click(cx.listener(|editor,_,window,cx|{let prompt=editor.preferences.primary_prompt(editor.assistant_document.quick_prompt_started).to_owned();editor.send_conversation_prompt(prompt,false,window,cx);})))
                    .dropdown_menu({let editor=cx.entity().downgrade();let prompts=self.preferences.quick_prompts.clone();move|mut menu,_,_|{
                        for prompt in &prompts{let editor=editor.clone();let prompt=prompt.clone();menu=menu.item(PopupMenuItem::new(prompt.clone()).on_click(move|_,window,cx|{let _=editor.update(cx,|e,cx|e.send_conversation_prompt(prompt.clone(),false,window,cx));}));}
                        let editor=editor.clone();menu.item(PopupMenuItem::new("Settings...").on_click(move|_,window,cx|{if let Some(editor)=editor.upgrade(){crate::settings::show(editor,window,cx);}}))
                    }}))
                    .child(Button::new("canvas-assistant-send").label("Send").on_click(cx.listener(|editor,_,window,cx|editor.send_conversation(window,cx))))))
        .into_any_element()
    }
    pub(crate) fn document_toolbar(&mut self,window:&mut Window,cx:&mut Context<Self>)->AnyElement{let edit=self.edit_mode;let zoom=self.zoom;let _=window;div().v_flex().flex_shrink_0()
        .when(self.toolbar_visible,|view|view.child(div().id("canvas-toolbar").h_flex().overflow_x_scroll().flex_shrink_0().items_center().gap_2().p_2().border_b_1().border_color(cx.theme().border)
            .child(Button::new("parent").label("Parent").small().disabled(self.path.is_empty()&&self.runtime_frames.is_empty()&&!self.multi_view_parent).on_click(cx.listener(|e,_,_,cx|{e.parent_view(cx);cx.notify();})))
            .child(Button::new("edit-mode").label(if edit{"Edit mode"}else{"Run mode"}).small().on_click(cx.listener(|e,_,_,cx|{e.edit_mode=!e.edit_mode;e.pending_wire=None;e.drag=None;cx.notify();})))
            .child(div().on_key_down(cx.listener(|e,ev:&KeyDownEvent,w,cx|{if ev.keystroke.key=="enter"{e.commit_text(cx);e.focus.focus(w,cx);cx.stop_propagation();}else if ev.keystroke.key=="escape"{e.focus.focus(w,cx);cx.stop_propagation();}})).child(Input::new(&self.object_input).w(px(230.))))
            .child(Button::new("set-text").label(if edit{"Set text"}else{"Set value"}).small().disabled(self.selection.len()!=1).on_click(cx.listener(|e,_,_,cx|e.commit_text(cx))))
            .child(Button::new("properties").label("Properties").small().disabled(self.selection.len()!=1).on_click(cx.listener(|e,_,window,cx|e.properties(window,cx)))))
        .child(div().h_flex().items_center().gap_2().px_2().py_1().flex_shrink_0()
            .children([("copy","Copy"),("cut","Cut"),("paste","Paste"),("duplicate","Duplicate"),("select-all","Select all")].into_iter().map(|(id,label)|{
                Button::new(id).label(label).small().disabled(!edit||(!matches!(id,"paste"|"select-all")&&self.selection.is_empty())).on_click(cx.listener(move|e,_,window,cx|{
                    if id=="paste"{e.paste_clipboard(cx);}else if let Ok(source)=e.command(id,"",cx){if matches!(id,"copy"|"cut")&&!source.is_empty(){cx.write_to_clipboard(ClipboardItem::new_string(source));}}
                    e.focus.focus(window,cx);
                }))
            }))
            .child(div().text_xs().child(format!("{} selected | {:.0}%",self.selection.len(),zoom*100.)))))
        .into_any_element()}
    pub(crate) fn patch_extent(&self)->[f32;2]{let p=self.current();let left=p.nodes.iter().map(|n|n.x).fold(0.,f32::min);let top=p.nodes.iter().map(|n|n.y).fold(0.,f32::min);let right=p.nodes.iter().enumerate().map(|(i,n)|n.x+p.dimensions(i).0).fold(left+100.,f32::max);let bottom=p.nodes.iter().enumerate().map(|(i,n)|n.y+p.dimensions(i).1).fold(top+100.,f32::max);[right-left+24.,bottom-top+24.]}
    pub(crate) fn activate_runtime(&mut self,cx:&mut Context<Self>)->Result<(),String>{
        let document=crate::live::LiveDocument::new(&self.patch,true,true);self.host_bridge.dispatch("sync",&serde_json::to_string(&document).unwrap())?;
        let controls=self.gop_controls();
        for(key,value)in &self.values{if let Ok(id)=key.parse::<u32>(){
            let node=self.patch.find_id(id).map(|(path,index)|&self.patch.at(&path).nodes[index]).or_else(||controls.iter().find(|(key,_)|*key==id).map(|(_,node)|node));
            if node.is_some_and(crate::split_view::persistent_control){let _=self.host_bridge.dispatch("message",&serde_json::json!({"receiver":format!("__gpui_in_{id}"),"selector":"float","values":[value]}).to_string());}
        }}
        self.engine_started=true;self.pending_structure=false;self.replace_document=false;self.restore_arrays=false;cx.notify();Ok(())
    }
    fn open_document_source(&mut self,source:&str,name:&str,context:Option<&str>,cx:&mut Context<Self>)->Result<String,String>{
        Patch::parse(source)?;self.remember_document();
        let mut conversation=self.assistant_document.clone();
        if let Some(context)=context{self.host_bridge.restore_document_context(context)?;}
        self.command("load",source,cx)?;
        self.document_tab_id=self.next_document_tab_id;self.next_document_tab_id+=1;self.document_name=name.into();
        if conversation.visible{conversation.owner=self.document_name.clone();self.assistant_document=conversation;}
        self.undo.clear();self.redo.clear();self.remember_document();cx.notify();Ok(self.documents_state())
    }
    pub(crate) fn initialize_blank(&mut self,cx:&mut Context<Self>)->Result<(),String>{
        self.command("load","#N canvas 0 0 900 650 12;",cx)?;self.share_new=true;self.document_name="Untitled.pd".into();self.edit_mode=true;self.undo.clear();self.redo.clear();self.dirty=false;Ok(())
    }
    pub(crate) fn remove_document_tab(&mut self,id:u64,discard:bool,cx:&mut Context<Self>)->Result<bool,String>{
        self.remember_document();let index=self.document_tabs.iter().position(|t|t.id==id).ok_or("Unknown document tab")?;
        if self.document_tabs[index].dirty&&!discard{return Err("Document has unsaved changes".into());}
        if id==self.document_tab_id{
            self.host("stop",cx);
            if self.document_tabs.len()>1{let next=self.document_tabs[if index==0{1}else{index-1}].id;self.select_document(next,cx)?;}
        }
        crate::speech::forget_channel(&format!("{}/{}",self.speech_identity,id));self.document_tabs.retain(|t|t.id!=id);cx.notify();Ok(self.document_tabs.is_empty())
    }
    fn remember_document(&mut self){
        let tab=DocumentTab{share_new:self.share_new,context:self.host_bridge.document_context(),id:self.document_tab_id,patch:self.patch.clone(),name:self.document_name.clone(),description:self.sample_info.clone(),sample_id:self.sample_id.clone(),path:self.path.clone(),next_id:self.next_id,undo:self.undo.clone(),redo:self.redo.clone(),dirty:self.dirty,edit_mode:self.edit_mode,view:CanvasViewState{zoom:self.zoom,offset:self.canvas_scroll.offset(),padding:self.canvas_padding,auto_home:self.canvas_auto_home},frames:self.runtime_frames.clone(),values:self.values.clone(),conversation:self.assistant_document.clone(),conversation_scroll:self.conversation_scroll.clone(),conversation_input:self.conversation_input.clone()};
        if let Some(existing)=self.document_tabs.iter_mut().find(|t|t.id==tab.id){*existing=tab;}else{self.document_tabs.push(tab);}
    }
    fn documents_state(&self)->String{
        serde_json::json!({"active":self.document_tab_id,"tabs":self.document_tabs.iter().map(|t|{let active=t.id==self.document_tab_id;serde_json::json!({"id":t.id,"name":if active{&self.document_name}else{&t.name},"dirty":if active{self.dirty}else{t.dirty},"active":active})}).collect::<Vec<_>>()}).to_string()
    }
    fn select_document(&mut self,id:u64,cx:&mut Context<Self>)->Result<String,String>{
        if id==self.document_tab_id{return Ok(self.documents_state());}
        let index=self.document_tabs.iter().position(|t|t.id==id).ok_or("Unknown document tab")?;
        self.remember_document();
        // Take the target out while loading; no second editor or audio engine is created.
        let tab=self.document_tabs.remove(index);
        if let Some(context)=&tab.context{self.host_bridge.restore_document_context(context)?;}
        self.command("load",&tab.patch.source(),cx)?;
        self.patch=tab.patch.clone();self.document_name=tab.name.clone();self.sample_info=tab.description.clone();self.sample_id=tab.sample_id.clone();self.path=tab.path.clone();self.next_id=tab.next_id;
        self.undo=tab.undo.clone();self.redo=tab.redo.clone();self.dirty=tab.dirty;self.edit_mode=tab.edit_mode;self.runtime_frames=tab.frames.clone();self.values=tab.values.clone();
        self.zoom=tab.view.zoom;self.canvas_padding=tab.view.padding;self.canvas_auto_home=tab.view.auto_home;self.canvas_scroll.set_offset(tab.view.offset);
        self.assistant_document=tab.conversation.clone();self.conversation_scroll=tab.conversation_scroll.clone();self.conversation_input=tab.conversation_input.clone();
        self.document_tab_id=id;self.share_new=tab.share_new;self.document_tabs.insert(index,tab);self.pending_structure=true;self.replace_document=true;self.sync_live();cx.notify();Ok(self.documents_state())
    }
    pub(crate) fn begin_help_capture(&mut self){self.help_console=Some(Default::default());self.help_interactions.clear();self.help_interactions.active=true;}
    pub(crate) fn end_help_capture(&mut self)->serde_json::Value{self.help_interactions.active=false;let console=self.help_console.take().unwrap_or_default();let mut data=console.value();data["interactions"]=serde_json::json!(self.help_interactions.events);data["interaction_dropped"]=serde_json::json!(self.help_interactions.dropped);data}
    fn log_line(&mut self,text:String){if crate::assistant_console::is_error(&text){if let Some(previous)=self.logs.last().filter(|line|line.starts_with("verbose(")){self.error_overlay.push(&format!("{previous}\n{text}"));}else{self.error_overlay.push(&text);}}self.console_revision=self.console_revision.wrapping_add(1);if let Some(console)=self.help_console.as_mut(){console.push(&text);}self.logs.push(text);}
    pub(crate) fn show_script_output(&mut self, lines:&[String],cx:&mut Context<Self>){
        self.script_overlay.show(lines,web_time::Instant::now());
        self.script_overlay_task=None;
        if !self.script_overlay.lines.is_empty(){
            self.script_overlay_task=Some(cx.spawn(async move|editor,cx|{
                cx.background_executor().timer(std::time::Duration::from_secs(2)).await;
                let _=editor.update(cx,|_,cx|cx.notify());
            }));
        }
        cx.notify();
    }
    pub(crate) fn clear_console(&mut self){self.console_recovery.clear();self.logs.clear();self.console_clear_generation=self.console_clear_generation.wrapping_add(1);self.error_overlay.clear();self.error_overlay_bounds.set(None);self.error_close_bounds.set(None);}
    fn console_state(&self)->serde_json::Value {serde_json::json!({"generation":self.console_clear_generation,"revision":self.console_revision,"lines":self.logs,"overlay":{"visible":self.error_overlay.visible(),"messages":self.error_overlay.messages,"bounds":self.error_overlay_bounds.get(),"dismiss_bounds":self.error_close_bounds.get()}})}
    fn uncovered_canvas_height(&self)->f32 {let bounds=self.canvas_scroll.bounds();let height=f32::from(bounds.size.height);if self.error_overlay.visible(){if let Some(rect)=self.error_overlay_bounds.get(){return (rect[1]-f32::from(bounds.origin.y)-8.).clamp(0.,height)}}height}
    fn tour_viewport(&self)->[f32;4]{
        let size=self.canvas_scroll.bounds().size;
        let top=if self.source_layout.overlay&&!self.source_layout.below{self.source_layout.height+8.}else{0.};
        let bottom=if self.source_layout.overlay&&self.source_layout.below{self.source_layout.height+8.}else{0.};
        let script=if self.script_overlay.opacity(web_time::Instant::now())>0.{24.+self.script_overlay.lines.len().min(3) as f32*18.}else{0.};
        [0.,top,f32::from(size.width),(self.uncovered_canvas_height()-top-bottom-script).max(0.)]
    }
    pub(crate) fn help_ready(&self,id:&str,generation:u64)->bool{self.console_generation!=generation&&self.sample_id.as_deref()==Some(id)&&self.engine_started&&!self.replace_document}
    pub fn menu_state(&self) -> (bool, bool, bool, bool, bool) {
        (
            self.runtime_frames.last().map(|v|!v.undo.is_empty()).unwrap_or(!self.undo.is_empty()),
            self.runtime_frames.last().map(|v|!v.redo.is_empty()).unwrap_or(!self.redo.is_empty()),
            !self.selection.is_empty(),
            self.edit_mode,
            !self.path.is_empty()||!self.runtime_frames.is_empty(),
        )
    }
    fn conversation_state(&self)->serde_json::Value{let mut value=self.assistant_document.state();value["scroll_y"]=f32::from(self.conversation_scroll.offset().y).into();value["max_scroll_y"]=f32::from(self.conversation_scroll.max_offset().y).into();value["following_latest"]=self.conversation_follows_latest().into();value["scroll_mode"]="paced".into();value["scroll_pixels_per_second"]=24.into();value["confirmation_pending"]=self.assistant_document.pending_question().is_some().into();value["auto_yes"]=self.preferences.auto_yes.into();value["primary_prompt"]=self.preferences.primary_prompt(self.assistant_document.quick_prompt_started).into();value}
    pub(crate) fn set_voice_preference(&mut self,enabled:bool,cx:&mut Context<Self>)->Result<String,String>{
        let result=crate::speech::command(&serde_json::json!({"enabled":enabled}).to_string())?;
        let mut prefs=self.preferences.clone();prefs.voice_enabled=enabled;
        if let Err(error)=self.host_bridge.save_settings(&serde_json::to_string_pretty(&prefs).unwrap()){crate::speech::configure(self.preferences.voice_enabled);return Err(error);}
        self.preferences=prefs;cx.notify();Ok(result)
    }
    pub(crate) fn conversation_follows_latest(&self)->bool{self.assistant_document.reader.following}
    fn set_auto_yes(&mut self,enabled:bool,cx:&mut Context<Self>)->Result<(),String>{let mut prefs=self.preferences.clone();prefs.auto_yes=enabled;self.host_bridge.save_settings(&serde_json::to_string_pretty(&prefs).unwrap())?;self.preferences=prefs;cx.notify();Ok(())}
    fn send_conversation(&mut self,window:&mut Window,cx:&mut Context<Self>){
        let prompt=self.conversation_input.read(cx).value().to_string();self.send_conversation_prompt(prompt,true,window,cx);
    }
    fn send_conversation_prompt(&mut self,prompt:String,clear:bool,window:&mut Window,cx:&mut Context<Self>){
        if prompt.trim().is_empty(){return;}
        let argument=serde_json::json!({"action":"canvas-send","prompt":prompt}).to_string();
        let handle=window.window_handle();let editor=cx.entity().downgrade();
        cx.defer(move|cx|{
            let accepted=crate::control::execute("editor","assistant",&argument,cx).is_ok();
            if accepted{let _=handle.update(cx,|_,window,cx|editor.update(cx,|editor,cx|{
                if prompt==editor.preferences.primary_prompt(false){editor.assistant_document.quick_prompt_started=true;}
                editor.assistant_document.reader.resume();
                if clear&&editor.conversation_input.read(cx).value().as_ref()==prompt{editor.conversation_input.update(cx,|input,cx|input.set_value("",window,cx));}
                cx.notify();
            }));}
        });
    }
    pub(crate) fn speech_channel(&self)->String{format!("{}/{}",self.speech_identity,self.document_tab_id)}
    pub(crate) fn clear_assistant_step(&mut self,cx:&mut Context<Self>){
        if self.agent_pointer.is_some()||self.tour_comment.thinking||!self.tour_comment.progress.is_empty()||!self.tour_comment.narration.is_empty(){self.stop_agent_pointer();self.tour_comment=Default::default();self.tour_placement=None;self.tour_band=false;cx.notify();}
    }
    pub(crate) fn assistant_thinking(&self)->bool{self.tour_comment.thinking}
    pub(crate) fn tour_narration_finished(&self)->bool{self.tour_comment.finished()}
    fn canvas_shift(&self)->[f32;2]{
        crate::assistant_view::canvas_shift(self.current().nodes.iter().map(|n|[n.x,n.y]))
    }
    fn reset_canvas_view(&mut self){
        self.stop_agent_pointer();
        self.fit_restore=None;
        self.zoom=1.;
        self.canvas_padding=(0.,0.);
        self.canvas_home_pending=false;
        self.canvas_auto_home=false;
        self.canvas_scroll.set_offset(point(px(0.),px(0.)));
    }
    fn parent_view(&mut self,cx:&mut Context<Self>){if self.path.is_empty()&&self.runtime_frames.is_empty()&&self.multi_view_parent{self.multi_view_parent=false;cx.defer(|cx|{let _=crate::control::execute("editor","session",r#"{"action":"focus","overview":true}"#,cx);});return;}self.sync_live();if self.runtime_frames.pop().is_none(){self.path.pop();}if let Some(view)=self.runtime_frames.last(){let _=self.host_bridge.dispatch("view-refresh",&view.owner.to_string());}self.reset_selection();self.drag=None;self.reset_canvas_view();}
    pub fn menu_action(&mut self, command: &str, window: &mut Window, cx: &mut Context<Self>) {


        if let Some(key) = command.strip_prefix("put:") {
            self.edit_mode = true;
            if key == "symbol" {
                self.add("symbolatom", "10 0 0 0 - - - 0", window, cx);
            } else if let Some((kind, text)) =
                crate::shortcuts::put(key, key.len() == 1 && key.chars().all(char::is_alphabetic))
            {
                self.add(kind, text, window, cx);
            }
        } else {
            match command {

                "record-interactions" => {self.interaction_recorder.clear();self.interaction_recorder.active=true;}
                "stop-recording" => self.interaction_recorder.active=false,
                "copy-interactions" => {let data=self.command("interaction-log","",cx).unwrap_or_default();cx.write_to_clipboard(ClipboardItem::new_string(data));}
                "clear-interactions" => self.interaction_recorder.clear(),
                "settings"=>{let editor=cx.entity().clone();let handle=window.window_handle();cx.defer(move|cx|{let _=handle.update(cx,|_,window,cx|crate::settings::show(editor,window,cx));});}
                "new" => {
                    let _ = self.command("new", "", cx);
                }
                "open" | "save" | "save-patch-folder" | "start" | "stop" => self.host(command, cx),
                "edit-mode" => {
                    self.edit_mode = !self.edit_mode;
                    self.drag = None;
                    self.pending_wire = None;
                }
                "toggle-fit" => {let _=self.command("canvas-view","toggle-fit",cx);}
                "zoom-in" => {self.fit_restore=None;self.zoom = (self.zoom + 0.25).min(3.);}
                "zoom-out" => {self.fit_restore=None;self.zoom = (self.zoom - 0.25).max(0.5);}
                "zoom-reset" => {self.fit_restore=None;self.zoom = 1.;}
                "clear-console" => self.clear_console(),
                "find" => {
                    self.show_find = true;
                    self.find_input.read(cx).focus_handle(cx).focus(window, cx);
                }
                "find-next" => self.find_next(window, cx),
                "console" => window.dispatch_action(Box::new(ShowConsole), cx),
                "javascript" => window.dispatch_action(Box::new(ShowJavaScript),cx),
                "properties" => self.properties(window, cx),
                "root" => {
                    self.runtime_frames.clear();self.path.clear();
                    self.reset_selection();
                }
                "manual" => cx.open_url("https://msp.ucsd.edu/Pd_documentation/index.htm"),
                "objects" => cx.open_url("https://plugdata.org/reference.html"),
                "website" => cx.open_url("https://puredata.info/"),
                "paste" => self.paste_clipboard(cx),
                "copy" | "cut" => {
                    if let Ok(source) = self.command(command, "", cx) {
                        if !source.is_empty() {
                            cx.write_to_clipboard(ClipboardItem::new_string(source));
                        }
                    }
                }
                _ => {
                    if let Err(error) = self.command(command, "", cx) {
                        self.logs.push(error);
                    }
                }
            }
        }
        self.sync_live();
        cx.notify();
    }
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        #[cfg(all(feature="native-host",not(target_family="wasm")))]
        return Self::with_host(Rc::new(crate::native_host::NativeHost::new(std::env::temp_dir().join(format!("gpui-pd-editor-{}",std::process::id()))).expect("Native Pd editor storage")),window,cx);
        #[cfg(not(all(feature="native-host",not(target_family="wasm"))))]
        Self::with_host(Rc::new(crate::BrowserHost), window, cx)
    }
    pub fn with_host(host_bridge: Rc<dyn crate::EditorHost>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_activation(window,|_,_,cx|cx.notify()).detach();
        cx.spawn(async move |editor,cx|{
            if editor.update(cx, |editor,cx| if editor.auto_start{editor.host("start",cx)}).is_err(){return;}
            loop{
            cx.background_executor().timer(std::time::Duration::from_millis(33)).await;
            #[cfg(all(feature="mcp",not(target_family="wasm")))]
            let _=cx.update(|cx|crate::mcp::drain(|id,action,argument|crate::control::execute(id,action,argument,cx)));
            if editor.update(cx,|editor,cx|{
                let now=web_time::Instant::now();let expired=editor.bang_flashes.iter().filter(|(_,until)|now>=**until).map(|(id,_)|id.clone()).collect::<Vec<_>>();for id in expired{editor.bang_flashes.remove(&id);editor.values.insert(id,0.);cx.notify();}
                for (command,argument) in editor.host_bridge.poll(){if let Err(error)=editor.command(&command,&argument,cx){editor.logs.push(error);}}
            }).is_err(){break;}
            }
        }).detach();
        let preferences=host_bridge.load_settings().ok().flatten().and_then(|s|crate::settings::Preferences::parse(&s).ok()).unwrap_or_default();
        crate::speech::configure(preferences.voice_enabled);
        let mut patch = Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
        let mut next_id = 1;
        patch.ensure_ids(&mut next_id);
        Self {
            speech_identity:format!("document-{:?}",cx.entity_id()),host_canvas_scope:None,host_window_origin:(0.,0.),
            interaction_recorder:Default::default(),help_console:None,help_interactions:Default::default(),
            cancel_scripts:false,console_generation:0,console_clear_generation:0,script_requested:None,onload_source:None,script_source_requested:None,
            host_bridge,preferences,document_upload:None,multi_view_parent:false,shared_toolbar:false,workspace_overlay:false,auto_start:true,pane_active:true,
            share_new:false,session_tab:None,patch,document_tabs:vec![],document_tab_id:1,next_document_tab_id:2,
            document_name: "editor-demo.pd".into(),
            sample_info: None,
            sample_id: None,
            path: vec![],
            focus: cx.focus_handle(),
            selected: None,
            selection: BTreeSet::new(),
            clipboard: None,
            paste_serial: 0,
            zoom: 1.,
            canvas_scroll: ScrollHandle::new(),
            canvas_padding: (0.,0.),content_bounded:false,
            canvas_home_pending: false,
            canvas_auto_home: false,
            fit_restore: None,overlay_view:None,
            mouse_pan: Default::default(),
            canvas_press_value: None,
            find_input: cx.new(|cx| InputState::new(window, cx).placeholder("Find object text")),
            show_find: false,
            last_find: None,
            pointer: (300., 130.),agent_pointer:None,agent_follow:Default::default(),tour_placement:None,tour_band:false,assistant_document:Default::default(),conversation_scroll:ScrollHandle::new(),conversation_input:cx.new(|cx|gpui_kit::component::input::TextareaState::new(window,cx).rows(2)),source_layout:Default::default(),source_layout_key:String::new(),agent_reveal:None,agent_scene:Default::default(),narration_comments:Default::default(),tour_comment:Default::default(),agent_source_links:Default::default(),agent_wire:None,
            selected_wire: None,
            pending_wire: None,
            drag: None,
            edit_mode: false,
            toolbar_visible: true,
            dirty: false,
            pending_structure: false,
            next_id,
            engine_started: false,
            restore_arrays: false,
            replace_document: false,
            undo: vec![],
            redo: vec![],
            object_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("Object text / numeric value")),
            bounds: Rc::new(Cell::new(Bounds::default())),
            values: BTreeMap::new(),bang_flashes:BTreeMap::new(),
            #[cfg(target_os="android")]last_tap:None,
            pressed_buttons:BTreeSet::new(),gops:BTreeMap::new(),runtime_frames:vec![],runtime_arrays:BTreeMap::new(),runtime_nodes:BTreeMap::new(),pictures:BTreeMap::new(),
            logs: vec![],script_logs:vec![],error_overlay:Default::default(),console_recovery:Default::default(),script_overlay:Default::default(),script_overlay_task:None,error_overlay_bounds:Default::default(),error_close_bounds:Default::default(),console_revision:0,script_revision:0,
            audio: "DSP off".into(),
        }
    }
    fn edit_root(&self)->&Patch{self.runtime_frames.last().map(|v|&v.patch).unwrap_or(&self.patch)}
    fn edit_path(&self)->Vec<usize>{if self.has_runtime_view(){vec![]}else{self.path.clone()}}
    fn array_checkpoint(&mut self){if let Some(view)=self.runtime_frames.last_mut(){if let Some(entry)=view.undo.last_mut(){entry.arrays=true;}}else if let Some(entry)=self.undo.last_mut(){entry.arrays=true;}}
    pub(crate) fn has_runtime_view(&self)->bool{!self.runtime_frames.is_empty()}
    pub(crate) fn save_source(&self)->String{self.runtime_frames.last().map(|v|&v.patch).unwrap_or(&self.patch).source()}
    pub(crate) fn save_name(&self)->String{self.runtime_frames.last().map(|v|v.name.rsplit('/').next().unwrap_or("abstraction.pd").to_owned()).unwrap_or_else(||self.document_name.clone())}
    fn current(&self) -> &Patch {
        self.runtime_frames.last().map(|view|&view.patch).unwrap_or_else(||self.patch.at(&self.path))
    }
    fn current_mut(&mut self) -> &mut Patch {
        if let Some(view)=self.runtime_frames.last_mut(){&mut view.patch}else{self.patch.at_mut(&self.path)}
    }
    fn checkpoint(&mut self) {
        if self.session_tab.take().is_some(){
            let _=self.host_bridge.dispatch("session-local","");
        }
        if let Some(view)=self.runtime_frames.last_mut(){view.patch.ensure_ids(&mut self.next_id);view.undo.push(History{patch:view.patch.clone(),arrays:false});if view.undo.len()>100{view.undo.remove(0);}view.redo.clear();self.pending_structure=true;self.dirty=true;return;}
        self.patch.ensure_ids(&mut self.next_id);
        self.pending_structure = true;
        self.undo.push(History {
            patch: self.patch.clone(),
            arrays: false,
        });
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }
    fn reset_selection(&mut self) {
        self.agent_scene=Default::default();self.agent_wire=None;
        self.selected = None;
        self.selection.clear();
        self.selected_wire = None;
        self.pending_wire = None;
        self.drag = None;
    }
    #[cfg(target_family = "wasm")]
    pub fn canvas_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }
    fn delete_selected(&mut self) {
        if !self.selection.is_empty() {
            self.checkpoint();
            let selected = self.selection.clone();
            self.current_mut().delete_selection(&selected);
            self.reset_selection();
        } else if let Some(i) = self.selected_wire.take() {
            self.checkpoint();
            self.current_mut().wires.remove(i);
            self.pending_wire = None;
        }
    }
    fn nudge(&mut self, dx: f32, dy: f32) {
        if self.selection.is_empty() {
            return;
        }
        self.checkpoint();
        let selected = self.selection.clone();
        self.current_mut().move_selection(&selected, dx, dy);
    }
    fn commit_text(&mut self, cx: &mut Context<Self>) {
        if self.selection.len() != 1 {
            return;
        }
        if let Some(i) = self.selected {
            let text = self.object_input.read(cx).value().to_string();
            if self.edit_mode {
                if !text.contains([';', '\n', '\r']) {
                    self.checkpoint();
                    if let Err(error) = self.current_mut().set_object_text(i, &text) {
                        self.logs.push(error);
                    }
                }
            } else if self.current().nodes[i].kind == "symbolatom" {
                self.send(i, "symbol", serde_json::json!([text]));
            } else if let Ok(value) = text.parse::<f32>() {
                if value.is_finite() {
                    self.set_control(i, value);
                }
            }
        }
        self.sync_live();
        cx.notify();
    }
    fn paste_clipboard(&mut self, cx: &mut Context<Self>) {
        let task = cx.read_from_clipboard_async();
        cx.spawn(async move |editor, cx| match task.await {
            Ok(Some(item)) => {
                if let Some(text) = item.text() {
                    let _ = editor.update(cx, |e, cx| {
                        if let Err(error) = e.command("paste", &text, cx) {
                            e.logs.push(error);
                            cx.notify();
                        }
                    });
                }
            }
            Ok(None) => {}
            Err(error) => {
                let _ = editor.update(cx, |e, cx| {
                    e.logs
                        .push(format!("Clipboard: {error:?}. Use Ctrl+V to paste."));
                    cx.notify();
                });
            }
        })
        .detach();
    }
    fn find_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        fn visit(p: &Patch, query: &str, found: &mut Vec<u32>) {
            for (i, n) in p.nodes.iter().enumerate() {
                if n.text.to_lowercase().contains(query) {
                    found.push(p.ids[i]);
                }
                if let Some(child) = p.children.get(&i) {
                    visit(child, query, found);
                }
            }
        }
        let query = self.find_input.read(cx).value().to_lowercase();
        if query.is_empty() {
            return;
        }
        let mut found = vec![];
        visit(&self.patch, &query, &mut found);
        let next = self
            .last_find
            .and_then(|id| found.iter().position(|&n| n == id))
            .map(|i| (i + 1) % found.len().max(1))
            .unwrap_or(0);
        if let Some(&id) = found.get(next) {
            if let Some((path, index)) = self.patch.find_id(id) {
                self.path = path;
                self.reset_canvas_view();
                self.reset_selection();
                self.selection.insert(index);
                self.selected = Some(index);
                self.last_find = Some(id);
                self.focus.focus(window, cx);
            }
        } else {
            self.logs.push(format!("No object contains {query:?}"));
        }
        cx.notify();
    }
    fn key_down(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {

        let k = &ev.keystroke;
        let key = k.key.to_lowercase();
        let modifier = k.modifiers.control || k.modifiers.platform;
        let mut handled = true;
        if modifier {
            let put = crate::shortcuts::put(&key, k.modifiers.shift);
            if let Some((kind, text)) = put {
                self.edit_mode = true;
                self.add(kind, text, window, cx);
                if matches!(key.as_str(), "1" | "2" | "5") {
                    self.object_input
                        .read(cx)
                        .focus_handle(cx)
                        .focus(window, cx);
                }
            } else {
                match (key.as_str(), k.modifiers.shift) {
                    ("e", _) => {
                        self.edit_mode = !self.edit_mode;
                        self.drag = None;
                        self.pending_wire = None;
                    }
                    ("z", shift) => {
                        let _ = self.command(if shift { "redo" } else { "undo" }, "", cx);
                    }
                    ("a", false) if self.edit_mode => {
                        let _ = self.command("select-all", "", cx);
                    }
                    ("d", false) if self.edit_mode => {
                        let _ = self.command("duplicate", "", cx);
                    }
                    ("k", false) if self.edit_mode => {
                        let _ = self.command("connect-selection", "", cx);
                    }
                    ("t", false) if self.edit_mode => {
                        let _ = self.command("triggerize", "", cx);
                    }
                    ("r", true) if self.edit_mode => {
                        let _ = self.command("tidy", "", cx);
                    }
                    ("c" | "x" | "v", false) if self.edit_mode => {
                        #[cfg(not(target_family = "wasm"))]
                        {
                            if key == "v" {
                                self.paste_clipboard(cx);
                            } else if let Ok(source) =
                                self.command(if key == "x" { "cut" } else { "copy" }, "", cx)
                            {
                                if !source.is_empty() {
                                    cx.write_to_clipboard(ClipboardItem::new_string(source));
                                }
                            }
                        }
                        // Browser clipboard events provide synchronous clipboardData.
                        #[cfg(target_family = "wasm")]
                        {
                            handled = false;
                        }
                    }
                    ("+" | "=" | "plus" | "equal" | "add", _) => {
                        self.fit_restore=None;
                        self.zoom = (self.zoom + 0.25).min(3.)
                    }
                    ("-" | "minus" | "subtract", _) => {self.fit_restore=None;self.zoom = (self.zoom - 0.25).max(0.5);}
                    ("0", _) => {self.fit_restore=None;self.zoom = 1.;}
                    ("n", false) => {
                        let _ = self.command("new", "", cx);
                    }
                    ("s", _) => self.host("save", cx),
                    ("o", _) => self.host("open", cx),
                    ("/" | "slash", _) => self.host("start", cx),
                    ("." | "period", _) => self.host("stop", cx),
                    ("l", true) => self.clear_console(),
                    ("r", false) => window.dispatch_action(Box::new(ShowConsole), cx),
                    ("f", false) => {
                        self.show_find = true;
                        self.find_input.read(cx).focus_handle(cx).focus(window, cx);
                    }
                    ("g", false) => self.find_next(window, cx),
                    _ => handled = false,
                }
            }
        } else if self.edit_mode && matches!(key.as_str(), "backspace" | "delete") {
            self.delete_selected();
        } else if key == "escape" {
            self.reset_selection();
        } else if self.edit_mode && matches!(key.as_str(), "up" | "down" | "left" | "right") {
            let amount = if k.modifiers.shift { 10. } else { 1. };
            let (dx, dy) = match key.as_str() {
                "up" => (0., -amount),
                "down" => (0., amount),
                "left" => (-amount, 0.),
                _ => (amount, 0.),
            };
            self.nudge(dx, dy);
        } else {
            handled = false;
        }
        if handled {
            self.sync_live();
            if self.edit_mode && self.focus.is_focused(window) && self.selection.len() == 1 {
                if let Some(i) = self.selected {
                    let text = self.current().nodes[i].text.clone();
                    self.object_input
                        .update(cx, |input, cx| input.set_value(text, window, cx));
                }
            }
            cx.stop_propagation();
            cx.notify();
        }
    }
    pub fn add(&mut self, kind: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {

        self.checkpoint();
        let (put_x, put_y) = self.pointer;
        let index = self.current().nodes.len();
        if kind == "subpatch" {
            self.current_mut()
                .children
                .insert(index, Patch::empty(text));
            self.current_mut().nodes.push(Node {
                kind: "restore".into(),
                x: put_x,
                y: put_y,
                text: format!("pd {text}"),
            });
        } else if kind == "graph" {
            let mut graph = Patch::empty("waveform");
            graph.nodes.push(Node {
                kind: "array".into(),
                x: 25.,
                y: 35.,
                text: format!("{text} 128 float 3"),
            });
            graph.data.insert(0, vec![0.; 128]);
            graph
                .extra
                .push("#X coords 0 1 127 -1 260 140 1 0 0".into());
            self.current_mut().children.insert(index, graph);
            self.current_mut().nodes.push(Node {
                kind: "restore".into(),
                x: put_x,
                y: put_y,
                text: "graph".into(),
            });
        } else {
            self.current_mut().nodes.push(Node {
                kind: kind.into(),
                text: text.into(),
                x: put_x,
                y: put_y,
            });
        }
        self.selected = Some(index);
        self.selection = BTreeSet::from([index]);
        self.object_input.update(cx, |i, cx| {
            i.set_value(self.current().nodes[index].text.clone(), window, cx)
        });
        cx.notify();
    }
    fn reference(&mut self,argument:&str)->Result<String,String>{
        if argument.is_empty(){let mut value=serde_json::to_value(&self.agent_scene).map_err(|e|e.to_string())?;value["source_links"]=serde_json::json!(*self.agent_source_links.borrow());return Ok(value.to_string());}
        if argument=="clear"{self.agent_scene=Default::default();return self.reference("");}
        #[derive(Default,serde::Deserialize)]#[serde(default,deny_unknown_fields)]
        struct Options{objects:Vec<usize>,ids:Vec<u32>,wires:Vec<usize>,x:Option<f32>,y:Option<f32>}
        let options:Options=serde_json::from_str(argument).map_err(|e|e.to_string())?;
        let p=self.current();
        if options.objects.iter().any(|i|*i>=p.nodes.len())||options.wires.iter().any(|i|*i>=p.wires.len()){return Err("Missing reference object or wire".into());}
        let mut candidates=p.nodes.iter().enumerate().map(|(i,_)|{let mut object=crate::assistant_scene::object(p,i);if let Some(view)=self.gops.get(&object.id).filter(|v|v.graph){object.bounds[2]=view.width;object.bounds[3]=view.height;}(object,None::<String>)}).collect::<Vec<_>>();
        for (i,id) in p.ids.iter().enumerate(){if let Some(view)=self.gops.get(id).filter(|v|v.graph){for c in &view.controls{if let Some(n)=&c.node{candidates.push((crate::assistant_scene::Object{id:c.id,index:i,bounds:[p.nodes[i].x+c.x,p.nodes[i].y+c.y,if c.width>0.{c.width}else{n.width()},if c.height>0.{c.height}else{n.height()}],text:n.text.clone()},Some(c.source.clone())));}}}}
        if options.ids.iter().any(|id|!candidates.iter().any(|(c,_)|c.id==*id)){return Err("Missing reference ID".into());}
        let mut selected=candidates.iter().filter(|(c,r)|options.ids.contains(&c.id)||(r.is_none()&&options.objects.contains(&c.index))).cloned().collect::<Vec<_>>();
        if selected.is_empty(){if let Some((x,y))=options.x.zip(options.y){if !x.is_finite()||!y.is_finite(){return Err("Invalid reference point".into());}if let Some(i)=crate::assistant_scene::hit(&candidates.iter().map(|v|v.0.clone()).collect::<Vec<_>>(),[x,y],12./self.zoom){selected.push(candidates[i].clone());}}}
        let indices=selected.iter().map(|v|v.0.index).collect::<Vec<_>>();
        let mut wires=options.wires;
        for(i,w)in p.wires.iter().enumerate(){if indices.contains(&w.from)&&indices.contains(&w.to)&&!wires.contains(&i){wires.push(i);}}
        let path=if self.runtime_frames.is_empty(){self.path.as_slice()}else{&[]};
        let mut lines=crate::assistant_scene::source_lines(self.edit_root(),path,&indices,&wires);
        for (_,source) in &selected{if let Some(source)=source{lines.push(crate::assistant_scene::SourceLine{line:None,text:format!("GOP control: {}",source.trim())});}}
        self.agent_scene=crate::assistant_scene::Scene{objects:selected.into_iter().map(|v|v.0).collect(),lines,file:self.save_name()};
        self.reference("")
    }
    fn wire_geometry(&self,argument:&str)->Result<serde_json::Value,String>{
        let wire:Wire=serde_json::from_str(argument).map_err(|e|e.to_string())?;let p=self.current();
        if wire.from>=p.nodes.len()||wire.to>=p.nodes.len()||wire.outlet>=p.ports(wire.from).1||wire.inlet>=p.ports(wire.to).0{return Err("Invalid object or port".into());}
        let (from,to)=wire_points(p,&wire);Ok(serde_json::json!({"from":[from.0,from.1],"to":[to.0,to.1],"wire":wire}))
    }
    pub(crate) fn overlay_occupancy(&self)->(Vec<crate::tour_layout::Rect>,Vec<crate::tour_layout::Segment>){
        let b=self.canvas_scroll.bounds();let offset=self.canvas_scroll.offset();let shift=self.canvas_shift();let p=self.current();let z=self.zoom;
        let point=|x:f32,y:f32|[f32::from(b.origin.x)+(x+shift[0])*z+f32::from(offset.x),f32::from(b.origin.y)+(y+shift[1])*z+f32::from(offset.y)];
        let viewport=[f32::from(b.origin.x),f32::from(b.origin.y),f32::from(b.size.width),f32::from(b.size.height)];
        let mut objects=p.nodes.iter().enumerate().filter_map(|(i,n)|{let at=point(n.x,n.y);let(w,h)=p.dimensions(i);crate::tour_layout::intersection(viewport,[at[0],at[1],w*z,h*z])}).collect::<Vec<_>>();
        if let Some((x,y,_))=self.agent_pointer{let at=point(x,y);objects.push([at[0]-8.,at[1]-8.,40.,40.]);}
        if let Some(r)=self.error_overlay_bounds.get(){objects.push(r);}
        if let Some(r)=self.tour_placement{objects.push([r[0]+viewport[0],r[1]+viewport[1],r[2],r[3]]);}
        let wires=p.wires.iter().filter(|w|w.from<p.nodes.len()&&w.to<p.nodes.len()).filter_map(|w|{let(a,b)=wire_points(p,w);crate::tour_layout::clip_segment(viewport,[point(a.0,a.1),point(b.0,b.1)])}).collect();
        (objects,wires)
    }
    pub(crate) fn agent_canvas_height(&self)->Option<f32>{self.agent_pointer.map(|_|self.uncovered_canvas_height())}
    pub(crate) fn agent_pointer_state(&self)->serde_json::Value{let bounds=self.canvas_scroll.bounds();let offset=self.canvas_scroll.offset();let viewport=[f32::from(bounds.size.width),f32::from(bounds.size.height)];let shift=self.canvas_shift();let scroll=[f32::from(offset.x)+shift[0]*self.zoom,f32::from(offset.y)+shift[1]*self.zoom];serde_json::json!({"pointer":self.agent_pointer.map(|(x,y,pressed)|serde_json::json!({"x":x,"y":y,"pressed":pressed,"screen":[f32::from(bounds.origin.x)+x*self.zoom+scroll[0],f32::from(bounds.origin.y)+y*self.zoom+scroll[1]]})),"active":self.agent_pointer.is_some(),"following":self.agent_follow.enabled,"occlusions":self.error_overlay_bounds.get(),"visible":self.agent_pointer.map(|(x,y,_)|crate::assistant_view::visible_in([x,y],self.zoom,self.tour_viewport(),scroll)),"viewport":{"origin":[f32::from(bounds.origin.x),f32::from(bounds.origin.y)],"size":viewport},"offset":scroll,"zoom":self.zoom})}
    pub fn command(
        &mut self,
        command: &str,
        argument: &str,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        if self.console_recovery.resolved(web_time::Instant::now(),self.console_revision){self.clear_console();cx.notify();}
        match command {
            "save-patch-folder"=>{let mut request:serde_json::Value=if argument.is_empty(){serde_json::json!({})}else{serde_json::from_str(argument).map_err(|e|e.to_string())?};if !request.is_object(){return Err("Save Patch Folder expects an options object".into());}if request.get("destination").is_none(){self.host("save-patch-folder",cx);}else{request["name"]=self.save_name().into();request["source"]=self.save_source().into();self.host_bridge.dispatch("save-patch-folder",&request.to_string())?;}return Ok("accepted".into());}
            "redraw"=>{cx.notify();return Ok(String::new());},
            "new"=>{
                self.host_bridge.prepare_playback("patch.pd",None);
                let state=self.command("document-open","#N canvas 0 0 900 650 12;",cx)?;
                self.share_new=true;
                return Ok(state);
            }
            "document-open"=>{
                return self.open_document_source(argument,"patch.pd",None,cx);
            }
            "documents"=>{
                if argument.is_empty(){self.remember_document();return Ok(self.documents_state());}
                let request:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;
                return match request["action"].as_str().unwrap_or("list"){
                    "list"=>{self.remember_document();Ok(self.documents_state())},
                    "open-begin"=>{self.document_upload=Some((request,String::new()));Ok("{\"upload\":\"ready\"}".into())},
                    "open-append"=>{let text=request["text"].as_str().ok_or("Source chunk required")?;let(_,source)=self.document_upload.as_mut().ok_or("Begin a document upload first")?;if source.len()+text.len()>32*1024*1024{return Err("Document exceeds 32 MiB".into());}source.push_str(text);Ok(serde_json::json!({"bytes":source.len()}).to_string())},
                    "open-finish"=>{let(options,source)=self.document_upload.take().ok_or("No pending document upload")?;self.open_document_source(&source,options["name"].as_str().unwrap_or("patch.pd"),options["context"].as_str(),cx)?;if let Some(dirty)=options["dirty"].as_bool(){self.dirty=dirty;}self.remember_document();Ok(self.documents_state())},
                    "open-cancel"=>{self.document_upload=None;Ok(self.documents_state())},
                    "select"=>self.select_document(request["id"].as_u64().ok_or("Document id required")?,cx),
                    "open"=>{self.open_document_source(request["source"].as_str().ok_or("Pd source required")?,request["name"].as_str().unwrap_or("patch.pd"),request["context"].as_str(),cx)?;if let Some(dirty)=request["dirty"].as_bool(){self.dirty=dirty;}self.remember_document();Ok(self.documents_state())},
                    "rename"=>{self.document_name=request["name"].as_str().ok_or("Document name required")?.into();cx.notify();Ok(self.documents_state())},
                    "close"=>{
                        let id=request["id"].as_u64().ok_or("Document id required")?;
                        self.remember_document();let index=self.document_tabs.iter().position(|t|t.id==id).ok_or("Unknown document tab")?;
                        if self.document_tabs.len()==1{return Err("Cannot close the last document".into());}
                        if self.document_tabs[index].dirty&&request["discard_changes"]!=true{return Err("Document has unsaved changes; save it before closing or explicitly set discard_changes".into());}
                        if id==self.document_tab_id{let next=self.document_tabs[if index==0{1}else{index-1}].id;self.select_document(next,cx)?;}
                        crate::speech::forget_channel(&format!("{}/{}",self.speech_identity,id));self.document_tabs.retain(|t|t.id!=id);cx.notify();Ok(self.documents_state())
                    },
                    _=>Err("Expected documents action list, open, select or close".into())
                };
            }
            "assist-target"=>{
                let event:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;
                let action=event["action"].as_str().unwrap_or("");let argument=event["argument"].as_str().unwrap_or("");
                let value:serde_json::Value=serde_json::from_str(argument).unwrap_or_default();
                if matches!(action,"connect"|"disconnect"){
                    let wire=if action=="disconnect"{let i:usize=argument.parse().map_err(|_|"Invalid wire index")?;serde_json::to_value(self.current().wires.get(i).ok_or("Missing wire")?).unwrap()}else{value};
                    return Ok(self.wire_geometry(&wire.to_string())?.to_string());
                }
                if action=="add"{return Ok(serde_json::json!({"point":[value["x"].as_f64().ok_or("Missing x")?+4.,value["y"].as_f64().ok_or("Missing y")?+4.]}).to_string());}
                let index=if action=="edit-object"{value["index"].as_u64().map(|i|i as usize)}else if action=="enter"{argument.parse().ok()}else if action=="delete"{self.selection.iter().next().copied().or(self.selected)}else{None};
                if action=="interact"{
                    let id=value["id"].as_u64().ok_or("Missing control ID")? as u32;
                    let node=self.current().ids.iter().position(|v|*v==id).map(|i|self.current().nodes[i].clone()).or_else(||self.gop_controls().into_iter().find(|(key,_)|*key==id).map(|(_,n)|n)).ok_or("Control is not in current canvas")?;
                    let (width,height)=(node.width(),node.height());return Ok(serde_json::json!({"point":[node.x+width/2.,node.y+height/2.],"ids":[id]}).to_string());
                }
                if let Some(index)=index{let node=self.current().nodes.get(index).ok_or("Missing object")?;let(width,height)=self.current().dimensions(index);return Ok(serde_json::json!({"point":[node.x+width/2.,node.y+height/2.],"objects":[index]}).to_string());}
                return Ok("null".into());
            },
            "thinking-comment"=>{self.tour_comment.thinking=argument.parse().map_err(|_|"Expected thinking boolean")?;self.tour_band=false;cx.notify();}
            "settings"=>{
                if !argument.is_empty(){let prefs=crate::settings::Preferences::parse(argument)?;self.host_bridge.save_settings(&serde_json::to_string_pretty(&prefs).unwrap())?;crate::speech::configure(prefs.voice_enabled);self.preferences=prefs;cx.notify();}
                return serde_json::to_string(&self.preferences).map_err(|e|e.to_string());
            }
            "progress-comment"=>{self.tour_comment.progress=argument.chars().take(240).collect();cx.notify();}
            "tour-comment"=>return Ok(serde_json::json!({"thinking":self.tour_comment.thinking,"progress":self.tour_comment.progress,"narration":self.tour_comment.narration,"visible":if self.overlay_view.is_some(){None}else{self.tour_comment.text(crate::speech::speaking(&self.speech_channel()))},"placement":self.tour_placement,"separate_row":self.tour_band,"conversation":self.conversation_state()}).to_string()),
            "narration-comment"=>{self.tour_comment.set_narration(argument,crate::speech::state()["enabled"]==true);self.tour_band=false;self.tour_placement=None;cx.notify();return Ok("transient".into());}
            "agent-reference"=>{let result=self.reference(argument);cx.notify();return result;},
            "wire-geometry"=>return self.wire_geometry(argument).map(|v|v.to_string()),
            "agent-wire"=>{
                if argument=="clear"{self.agent_wire=None;cx.notify();return Ok("cleared".into());}
                let geometry=self.wire_geometry(argument)?;let wire:Wire=serde_json::from_str(argument).map_err(|e|e.to_string())?;
                self.reference(&serde_json::json!({"objects":[wire.from,wire.to]}).to_string())?;
                if !self.current().wires.contains(&wire){self.agent_scene.lines.push(crate::assistant_scene::SourceLine{line:None,text:format!("Pending: #X connect {} {} {} {};",wire.from,wire.outlet,wire.to,wire.inlet)});}
                self.agent_wire=Some(wire);cx.notify();return Ok(geometry.to_string());
            },
            "edit-object"=>{
                #[derive(serde::Deserialize)]#[serde(deny_unknown_fields)]struct Edit{index:usize,text:String}
                let edit:Edit=serde_json::from_str(argument).map_err(|e|e.to_string())?;
                if edit.index>=self.current().nodes.len()||edit.text.contains([';','\n','\r']){return Err("Invalid object edit".into());}
                self.checkpoint();self.current_mut().set_object_text(edit.index,&edit.text)?;self.sync_live();
                // Ordinary scripts may edit objects without starting an assistant reference.
                // Refresh an existing explicit reference without highlighting the edited object.
                let ids=self.agent_scene.objects.iter().map(|o|o.id).collect::<Vec<_>>();
                if !ids.is_empty(){self.reference(&serde_json::json!({"ids":ids}).to_string())?;}
                let result=self.reference("");cx.notify();return result;
            },
            "agent-pointer"=>{if argument=="state"{return Ok(self.agent_pointer_state().to_string());}if argument.is_empty(){if self.agent_follow.enabled{if let Some((x,y,_))=self.agent_pointer{self.agent_reveal=Some((x,y,web_time::Instant::now()+std::time::Duration::from_millis(750)));}}self.agent_pointer=None;self.agent_scene=Default::default();self.agent_wire=None;}else{#[derive(serde::Deserialize)]#[serde(deny_unknown_fields)]struct Pointer{x:f32,y:f32,#[serde(default)]pressed:bool}let p:Pointer=serde_json::from_str(argument).map_err(|e|e.to_string())?;if !p.x.is_finite()||!p.y.is_finite(){return Err("Pointer coordinates must be finite".into());}if self.agent_pointer.map(|p|[p.0,p.1])!=Some([p.x,p.y]){let desired=self.preferences.assistant_follow_zoom_percent as f32/100.;self.zoom+=(desired-self.zoom)*0.25;if (desired-self.zoom).abs()<0.01{self.zoom=desired;}self.fit_restore=None;}
                self.agent_follow.movement(self.agent_pointer.map(|p|[p.0,p.1]),[p.x,p.y]);self.agent_pointer=Some((p.x,p.y,p.pressed));}cx.notify();return Ok(self.agent_pointer_state().to_string());},
            "canvas-gesture"=>{
                #[derive(serde::Deserialize)]
                struct Gesture{delta:[f32;2],scale:f32,anchor:[f32;2],basis:Option<Basis>}
                #[derive(serde::Deserialize)]
                struct Basis{zoom:f32,offset:[f32;2]}
                let g:Gesture=serde_json::from_str(argument).map_err(|_|"Expected {delta:[dx,dy],scale,anchor:[x,y]}")?;
                if g.scale<=0.||!g.scale.is_finite()||!g.delta.iter().chain(g.anchor.iter()).all(|v|v.is_finite()){return Err("Expected finite gesture values and positive scale".into());}
                let current=self.canvas_scroll.offset();
                let (previous,offset)=g.basis.map(|b|(b.zoom,b.offset)).unwrap_or((self.zoom,[f32::from(current.x),f32::from(current.y)]));
                if previous<=0.||!previous.is_finite()||!offset.iter().all(|v|v.is_finite()){return Err("Invalid gesture basis".into());}
                self.agent_follow.suspend();self.agent_reveal=None;self.source_layout_key.clear();
                self.zoom=(previous*g.scale).clamp(0.1,4.);
                let scale=self.zoom/previous;
                self.fit_restore=None;self.canvas_home_pending=false;
                self.canvas_scroll.set_offset(point(px((g.anchor[0]-(g.anchor[0]-offset[0])*scale+g.delta[0]).min(0.)),px((g.anchor[1]-(g.anchor[1]-offset[1])*scale+g.delta[1]).min(0.))));
                cx.notify();return self.command("canvas-view","",cx);
            }
            "canvas-pan"=>{
                let delta:[f32;2]=serde_json::from_str(argument).map_err(|_|"Expected [dx,dy]")?;
                if !delta.iter().all(|v|v.is_finite()){return Err("Expected finite pan delta".into());}
                self.pan_canvas(delta);cx.notify();return self.command("canvas-view","",cx);
            }
            "canvas-view" => {
                if !argument.is_empty() {
                    if argument=="best-fit"{return self.command("canvas-view","fit",cx);}
                    if argument=="toggle-fit"{return self.command("canvas-view",if self.fit_restore.is_some(){"unfit"}else{"fit"},cx);}
                    if argument=="unfit"{
                        if let Some(view)=self.fit_restore.take(){self.zoom=view.zoom;self.canvas_padding=view.padding;self.canvas_auto_home=view.auto_home;self.canvas_home_pending=false;self.canvas_scroll.set_offset(view.offset);cx.notify();}
                        return self.command("canvas-view","",cx);
                    }
                    if !matches!(argument,"home"|"fit"|"reset"){return Err("Expected home, fit, unfit, toggle-fit or reset".into());}
                    if argument=="fit"&&self.fit_restore.is_none(){self.fit_restore=Some(CanvasViewState{zoom:self.zoom,offset:self.canvas_scroll.offset(),padding:self.canvas_padding,auto_home:self.canvas_auto_home});}
                    let patch=self.current();
                    let left=patch.nodes.iter().map(|n|n.x).fold(f32::INFINITY,f32::min);
                    let top=patch.nodes.iter().map(|n|n.y).fold(f32::INFINITY,f32::min);
                    let left=if left.is_finite(){left}else{0.};let top=if top.is_finite(){top}else{0.};
                    let right=patch.nodes.iter().enumerate().map(|(i,n)|n.x+patch.dimensions(i).0).fold(left+1.,f32::max);
                    let bottom=patch.nodes.iter().enumerate().map(|(i,n)|n.y+patch.dimensions(i).1).fold(top+1.,f32::max);
                    if argument=="fit"{let bounds=self.canvas_scroll.bounds();self.zoom=crate::assistant_view::best_fit([f32::from(bounds.size.width),f32::from(bounds.size.height)],[right-left,bottom-top]).ok_or("Canvas is not visible; reveal it before fitting")?;}
                    if argument=="reset"{self.reset_canvas_view();}
                    else{self.canvas_auto_home=true;let shift=self.canvas_shift();self.canvas_padding=((left+shift[0]-12./self.zoom).max(0.),(top+shift[1]-12./self.zoom).max(0.));self.canvas_home_pending=true;self.canvas_scroll.set_offset(point(px(-self.canvas_padding.0*self.zoom),px(-self.canvas_padding.1*self.zoom)));}
                    cx.notify();
                }
                let offset=self.canvas_scroll.offset();let bounds=self.canvas_scroll.bounds();
                return Ok(serde_json::json!({"zoom":self.zoom,"fitted":self.fit_restore.is_some(),"offset":[f32::from(offset.x),f32::from(offset.y)],"origin":[f32::from(bounds.origin.x),f32::from(bounds.origin.y)],"document_origin":[f32::from(self.bounds.get().origin.x),f32::from(self.bounds.get().origin.y)],"document_min":self.canvas_shift().map(|v|-v),"viewport":[f32::from(bounds.size.width),f32::from(bounds.size.height)],"scroll_limit":[f32::from(self.canvas_scroll.max_offset().x),f32::from(self.canvas_scroll.max_offset().y)],"content_bounded":self.content_bounded,"overlay":self.overlay_view.is_some()}).to_string());
            }
            "controls" => {
                let mut result=crate::interaction::inventory(self.edit_root());
                if let Some(rows)=result.as_array_mut(){for (id,node) in self.gop_controls(){if node.actionable()&&!rows.iter().any(|r|r["id"].as_u64()==Some(id as u64)){rows.push(crate::interaction::control(&node,id,&self.path,None,self.values.get(&id.to_string()).copied().unwrap_or(0.)));}}}
                if let Some(rows)=result.as_array_mut(){for row in rows{if let Some(value)=row["id"].as_u64().and_then(|id|self.values.get(&id.to_string())){row["value"]=serde_json::json!(value);}}}
                if let Some(rows)=result.as_array_mut(){for row in rows{if row["text"].as_str().is_some_and(|text|matches!(text.split_whitespace().next(),Some("keyboard"|"else/keyboard"))){let notes=row["id"].as_u64().and_then(|id|self.runtime_arrays.get(&(id as u32)));row["active_notes"]=serde_json::json!(notes.map(|values|values.iter().enumerate().filter(|(_,v)|**v!=0.).map(|(note,_)|note).collect::<Vec<_>>()).unwrap_or_default());}}}
                return Ok(result.to_string());
            }
            "record-interactions" => {self.interaction_recorder.active=argument.parse().map_err(|_|"Expected true or false")?;}
            "clear-interactions" => self.interaction_recorder.clear(),
            "interaction-log" => return Ok(serde_json::json!({"format_version":1,"editor_version":env!("CARGO_PKG_VERSION"),"sample_id":self.sample_id,"document_name":self.document_name,"recording":self.interaction_recorder.active,"events":self.interaction_recorder.events,"dropped":self.interaction_recorder.dropped}).to_string()),
            "interact" => {
                let request:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;
                let id=request["id"].as_u64().and_then(|v|u32::try_from(v).ok()).ok_or("Expected control id")?;
                let index=self.current().ids.iter().position(|v|*v==id);
                let node=index.map(|i|self.current().nodes[i].clone()).or_else(||self.gop_controls().into_iter().find(|(key,_)|*key==id).map(|(_,n)|n)).ok_or("Control is not in the current canvas; enter its subpatch first")?;
                let action=request["action"].as_str().ok_or("Expected action")?;
                if !crate::interaction::actions(&node).contains(&action){return Err("Unsupported control action".into());}
                let current=self.values.get(&id.to_string()).copied().unwrap_or_else(||node.widget().map(|w|w.initial).unwrap_or(0.));
                match action {
                    "pointer"=>{let phase=request["phase"].as_u64().filter(|v|*v<=2).ok_or("Expected pointer phase 0, 1 or 2")?;let x=request["x"].as_f64().filter(|v|v.is_finite()).ok_or("Expected finite x")?;let y=request["y"].as_f64().filter(|v|v.is_finite()).ok_or("Expected finite y")?;self.send_gop(id,"_gpui_pointer",serde_json::json!([phase,x,y]));}
                    "bang"=>{self.values.insert(id.to_string(),1.);self.bang_flashes.insert(id.to_string(),web_time::Instant::now()+std::time::Duration::from_millis(120));if let Some(i)=index{self.send(i,"bang",serde_json::json!([]));}else{self.send_gop(id,"bang",serde_json::json!([]));}}
                    "toggle"|"value"=>{
                        let value=if action=="toggle"{if current==0.{node.widget().map(|w|w.high).filter(|v|*v!=0.).unwrap_or(1.)}else{0.}}else{request["value"].as_f64().map(|v|v as f32).filter(|v|v.is_finite()).ok_or("Expected finite value")?};
                        if let Some(w)=node.widget(){if value<w.low.min(w.high)||value>w.low.max(w.high){return Err("Value outside control range".into());}}
                        if let Some(i)=index{self.set_control(i,value);}else{self.values.insert(id.to_string(),value);self.send_gop(id,"float",serde_json::json!([value]));}
                    }
                    "note"=>{let note=request["note"].as_u64().filter(|v|*v<=127).ok_or("Expected MIDI note 0..127")?;let velocity=request["velocity"].as_u64().filter(|v|*v<=127).ok_or("Expected velocity 0..127")?;if let Some(i)=index{self.send(i,"list",serde_json::json!([note,velocity]));}else{self.send_gop(id,"list",serde_json::json!([note,velocity]));}}
                    _=>unreachable!(),
                }
            }
            "title" => return Ok(self.save_name()),
            "console" => {
                if argument=="dismiss"{self.error_overlay.clear();self.error_overlay_bounds.set(None);self.error_close_bounds.set(None);cx.notify();return Ok(self.console_state().to_string());}
                if argument=="state"{return Ok(self.console_state().to_string());}
                return serde_json::to_string(&self.logs).map_err(|e|e.to_string());
            },
            "clear-console" => self.clear_console(),
            "levels" => return serde_json::to_string(&self.host_bridge.output_levels()).map_err(|e|e.to_string()),
            "volume" => {let volume:f32=argument.parse().map_err(|_|"Volume must be 0..1")?;if !volume.is_finite() || !(0.0..=1.0).contains(&volume){return Err("Volume must be 0..1".into());}self.host_bridge.volume_output(volume);},
            "mute" => self.host_bridge.mute_output(argument.parse().map_err(|_|"Mute must be true or false")?),
            "start"|"stop" => self.host(command,cx),
            "document-name" => self.document_name = argument.into(),
            "sample-info" => {
                let info: serde_json::Value =
                    serde_json::from_str(argument).map_err(|e| e.to_string())?;
                self.sample_id = info["id"].as_str().map(str::to_owned);
                self.sample_info = info["description"].as_str().map(str::to_owned);
                self.script_source_requested=self.onload_source.take();
                self.document_name = info["name"].as_str().unwrap_or("example.pd").into();
                if self.canvas_auto_home{self.command("canvas-view","home",cx)?;}
                self.edit_mode = false;
                self.reset_selection();
                self.drag = None;
            }
            "live-document" => {
                if let Some(view)=self.runtime_frames.last_mut(){view.patch.ensure_ids(&mut self.next_id);return serde_json::to_string(&crate::live::LiveDocument::scoped(&view.patch,view.owner,false)).map_err(|e|e.to_string());}
                self.patch.ensure_ids(&mut self.next_id);
                return serde_json::to_string(&crate::live::LiveDocument::new(
                    &self.patch,
                    false,
                    false,
                ))
                .map_err(|e| e.to_string());
            }
            "engine-loaded" => {
                self.engine_started = true;
                self.pending_structure = false;
                self.replace_document = false;
                self.restore_arrays = false;
            }
            "connect-selection" | "triggerize" | "tidy" => {
                let mut next = self.current().clone();
                match command {
                    "connect-selection" => {
                        next.connect_selection(&self.selection, self.selected_wire)
                    }
                    "triggerize" => next.trigger_selection(&self.selection, self.selected_wire),
                    _ => next.tidy_selection(&self.selection),
                }
                if &next != self.current() {
                    self.checkpoint();
                    *self.current_mut() = next;
                    self.selected_wire = None;
                }
            }
            "editing" => return Ok(self.edit_mode.to_string()),
            "selection" => {
                return serde_json::to_string(&self.selection).map_err(|e| e.to_string());
            }
            "select" => {
                let selected: BTreeSet<usize> =
                    serde_json::from_str(argument).map_err(|e| e.to_string())?;
                if selected.iter().any(|&i| i >= self.current().nodes.len()) {
                    return Err("Missing object".into());
                }
                self.selection = selected;
                self.selected = self.selection.last().copied();
                self.selected_wire = None;
            }
            "select-all" => {
                self.selection = (0..self.current().nodes.len()).collect();
                self.selected = self.selection.last().copied();
                self.selected_wire = None;
            }
            "copy" | "cut" => {
                if self.selection.is_empty() {
                    return Ok(String::new());
                }
                let source = self.current().selection(&self.selection).source();
                self.clipboard = Some(source.clone());
                self.paste_serial = 0;
                if command == "cut" {
                    self.delete_selected();
                    self.sync_live();
                    cx.notify();
                }
                return Ok(source);
            }
            "paste" => {
                let source = if argument.is_empty() {
                    self.clipboard.clone().ok_or("Clipboard is empty")?
                } else {
                    argument.into()
                };
                let source = if source.trim_start().starts_with("#N canvas ") {
                    source
                } else {
                    format!("#N canvas 0 0 900 650 12;\n{source}")
                };
                let fragment = Patch::parse(&source)?;
                if fragment.nodes.is_empty() {
                    return Ok(String::new());
                }
                self.checkpoint();
                self.paste_serial = if self.clipboard.as_deref() == Some(source.as_str()) {
                    self.paste_serial + 1
                } else {
                    1
                };
                self.clipboard = Some(source);
                let offset = self.paste_serial as f32 * 10.;
                self.selection = self.current_mut().paste_selection(fragment, offset, offset);
                self.selected = self.selection.last().copied();
                self.selected_wire = None;
            }
            "duplicate" => {
                if !self.selection.is_empty() {
                    let fragment = self.current().selection(&self.selection);
                    self.checkpoint();
                    self.selection = self.current_mut().paste_selection(fragment, 10., 10.);
                    self.selected = self.selection.last().copied();
                    self.selected_wire = None;
                }
            }
            "delete" => self.delete_selected(),
            "nudge" => {
                let (dx, dy): (f32, f32) =
                    serde_json::from_str(argument).map_err(|e| e.to_string())?;
                if !dx.is_finite() || !dy.is_finite() {
                    return Err("Invalid movement".into());
                }
                self.nudge(dx, dy);
            }
            "run-patch-script" => {self.script_requested=Some(argument.into());},
            "patch-script" => return crate::patch_script::read(&self.patch,&crate::patch_script::script_name(&self.patch).unwrap_or_default()).ok_or("This patch has no embedded script".into()),
            "save-patch-script" => {self.checkpoint();{let name=crate::patch_script::script_name(&self.patch).unwrap_or_default();let value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;let name=value["name"].as_str().unwrap_or(&name);let source=value["source"].as_str().ok_or("Missing script source")?;crate::patch_script::write(&mut self.patch,name,source)}?;self.patch.ensure_ids(&mut self.next_id);self.sync_live();},
            "source-update"=>{let baseline=self.save_source();self.apply_source_text(argument,&baseline)?;self.agent_scene=Default::default();self.agent_wire=None;}
            "source" => return Ok(self.runtime_frames.last().map(|v|&v.patch).unwrap_or(&self.patch).source()),
            "runtime-source" => return Ok(self.patch.runtime_source()),
            "assist-state"=>return Ok(serde_json::json!({"patch":self.edit_root(),"next_id":self.next_id,"path":self.path}).to_string()),
            "snapshot" => return serde_json::to_string(self.edit_root()).map_err(|e| e.to_string()),
            "current" => return serde_json::to_string(self.current()).map_err(|e| e.to_string()),
            "load" | "assist-restore" => {
                let restore:Option<serde_json::Value>=if command=="assist-restore"{Some(serde_json::from_str(argument).map_err(|e|e.to_string())?)}else{None};
                let p = if let Some(state)=&restore {serde_json::from_value(state["patch"].clone()).map_err(|e|e.to_string())?} else {Patch::parse(argument)?};
                self.assistant_document=Default::default();
                self.agent_pointer=None;self.agent_reveal=None;self.agent_scene=Default::default();self.narration_comments.clear();self.tour_comment=Default::default();self.agent_wire=None;self.agent_source_links.borrow_mut().clear();
                self.fit_restore=None;
                // Each newly opened document starts at its own top-left, rather
                // than inheriting the previous patch's scroll and origin.
                self.canvas_padding=(0.,0.);
                self.canvas_home_pending=false;
                self.canvas_auto_home=false;
                self.canvas_scroll=ScrollHandle::new();
                self.drag=None;
                self.mouse_pan=Default::default();
                self.interaction_recorder.active=false;self.interaction_recorder.clear();
                self.runtime_frames.clear();self.runtime_arrays.clear();self.runtime_nodes.clear();self.gops.clear();
                self.clear_console();self.script_logs.clear();
                self.script_overlay.new_document();self.script_overlay_task=None;
                self.console_generation=self.console_generation.wrapping_add(1);
                self.cancel_scripts=true;
                self.script_requested=None;
                self.checkpoint();
                if command=="load"{self.share_new=false;self.session_tab=None;}
                self.patch = p;
                if let Some(state)=&restore{self.next_id=state["next_id"].as_u64().unwrap_or(1) as u32;}
                self.document_name = "patch.pd".into();
                self.sample_info = None;
                self.sample_id = None;
                self.patch.ensure_ids(&mut self.next_id);
                self.replace_document = true;
                self.path.clear();
                if let Some(state)=&restore {self.path=serde_json::from_value(state["path"].clone()).map_err(|e|e.to_string())?;}
                self.reset_selection();
                self.values.clear();
                self.dirty = false;
            }
            "native-play-example" => {
                self.patch.ensure_ids(&mut self.next_id);
                self.host_bridge.dispatch("example-document",&serde_json::to_string(&crate::live::LiveDocument::new(&self.patch,false,true)).unwrap())?;
                // Native loading is synchronous. Acknowledge it before the next
                // workspace sync, rather than waiting for the queued host event.
                self.engine_started=true;
                self.pending_structure=false;
                self.replace_document=false;
                self.restore_arrays=false;
            }
            "native-saved" => {self.document_name=argument.into();self.dirty=false;self.logs.push(format!("Saved {argument}"));}
            "enter" => {
                let index: usize = argument.parse().map_err(|_| "Expected subpatch index")?;
                if !self.current().children.contains_key(&index) {
                    return Err("Object is not a subpatch".into());
                }
                self.path.push(index);
                self.reset_canvas_view();
                self.reset_selection();
            }
            "navigate" => {
                let id: u32 = argument.parse().map_err(|_| "Expected canvas ID")?;
                let path = if id == 0 {
                    vec![]
                } else {
                    let (mut path, index) =
                        self.patch.find_id(id).ok_or("Canvas no longer exists")?;
                    if !self.patch.at(&path).children.contains_key(&index) {
                        return Err("Object is not a subpatch".into());
                    }
                    path.push(index);
                    path
                };
                self.path = path;
                self.reset_selection();
            }
            "parent" => {
                self.parent_view(cx);
                self.reset_selection();
            }
            "script-event"=>{self.script_revision=self.script_revision.wrapping_add(1);self.script_logs.push(argument.into());if self.script_logs.len()>200{self.script_logs.remove(0);}}
            "event" => {
                // Commands and polling can report the same DSP transition.
                // Routine state belongs in the status display, not the console.
                if matches!(argument, "DSP on" | "DSP off") {
                    self.audio = argument.into();
                } else {
                    self.log_line(argument.into());
                }
                if argument == "DSP on" {
                    self.engine_started = true;
                }
                if self.logs.len() > 200 {
                    self.logs.remove(0);
                }
            }
            "meter-feedback" => {
                let values: Vec<(String, f32)> =
                    serde_json::from_str(argument).map_err(|e| e.to_string())?;
                for (key, value) in values {
                    if value.is_finite() {
                        self.feedback_value(key,value);
                    }
                }
            }
            "meters-reset" => {
                let doc = crate::live::LiveDocument::new(&self.patch, false, false);
                for node in doc.nodes.iter().filter(|node| node.flags & 4 != 0) {
                    self.values.insert(node.id.to_string(), -101.);
                    self.values.insert(format!("{}_peak", node.id), -101.);
                }
            }
            "meters" => {
                let doc = crate::live::LiveDocument::new(&self.patch, false, false);
                let meters = doc.nodes.iter().filter(|node| node.flags & 4 != 0).map(|node| serde_json::json!({
                    "id": node.id, "rms": self.values.get(&node.id.to_string()).copied().unwrap_or(-101.),
                    "peak": self.values.get(&format!("{}_peak", node.id)).copied().unwrap_or(-101.)
                })).collect::<Vec<_>>();
                return serde_json::to_string(&meters).map_err(|e| e.to_string());
            }
            "feedback" => {
                let (key, value): (String, f32) =
                    serde_json::from_str(argument).map_err(|e| e.to_string())?;
                if value.is_finite() {
                    self.feedback_value(key,value);
                }
            }
            "view-feedback" | "view-update" => {
                let view=crate::gop::RuntimeView::parse(argument)?;
                for control in &view.nodes{if control.flags&2!=0{let parsed=Patch::parse(&format!("#N canvas 0 0 100 100 12;{}",control.source))?;if let Some(data)=parsed.data.values().next(){self.runtime_arrays.insert(control.id,data.clone());}}}
                self.runtime_nodes.extend(view.nodes.iter().cloned().map(|n|(n.id,n)));
                let patch=view.patch();self.gops.extend(view.gops.iter().cloned().map(|v|(v.owner,v)));
                let document=crate::live::LiveDocument::scoped(&patch,view.owner,false);self.host_bridge.dispatch("view-adopt",&serde_json::to_string(&document).unwrap())?;
                if command=="view-update"{if let Some(frame)=self.runtime_frames.last_mut().filter(|f|f.owner==view.owner){frame.patch=patch;}self.gops.extend(view.gops.into_iter().map(|v|(v.owner,v)));cx.notify();return Ok(String::new());}
                self.runtime_frames.push(RuntimeFrame{owner:view.owner,name:format!("{}/{}",view.directory,view.name),patch,undo:vec![],redo:vec![]});self.edit_mode=false;self.drag=None;self.reset_selection();self.reset_canvas_view();
            }
            "gop-feedback" => {
                self.gops=crate::gop::View::parse(argument)?.into_iter().map(|v|(v.owner,v)).collect();
            }
            "array-feedback" => {
                let (key, data): (String, Vec<f32>) =
                    serde_json::from_str(argument).map_err(|e| e.to_string())?;
                let id = key.parse::<u32>().map_err(|_| "Invalid array ID")?;
                if data.len()<=1_000_000&&data.iter().all(|v|v.is_finite())&&!matches!(self.drag,Some(Drag::RuntimeArray{..})){self.runtime_arrays.insert(id,data.clone());}
                if !self.pending_structure&&!matches!(self.drag,Some(Drag::RuntimeArray{..})){for view in &mut self.runtime_frames{if let Some((path,index))=view.patch.find_id(id){view.patch.at_mut(&path).data.insert(index,data.clone());}}}
                let Some((path, index)) = self.patch.find_id(id) else {
                    return Ok(String::new());
                };
                if self.patch.valid_path(&path)
                    && data.len() <= 1_000_000
                    && data.iter().all(|v| v.is_finite())
                    && !matches!(self.drag, Some(Drag::Array { .. }))
                    && !self.pending_structure
                {
                    let p = self.patch.at_mut(&path);
                    if p.nodes.get(index).is_some_and(|n| n.kind == "array") {
                        p.data.insert(index, data);
                    }
                }
            }
            "undo" | "redo" => {
                if let Some(view)=self.runtime_frames.last_mut(){let entry=if command=="undo"{view.undo.pop()}else{view.redo.pop()};if let Some(entry)=entry{let previous=History{patch:std::mem::replace(&mut view.patch,entry.patch),arrays:entry.arrays};if command=="undo"{view.redo.push(previous);}else{view.undo.push(previous);}self.pending_structure=true;self.restore_arrays=entry.arrays;self.dirty=true;self.reset_selection();}self.sync_live();cx.notify();return Ok(String::new());}
                let next = if command == "undo" {
                    self.undo.pop()
                } else {
                    self.redo.pop()
                };
                if let Some(entry) = next {
                    let previous = History {
                        patch: self.patch.clone(),
                        arrays: entry.arrays,
                    };
                    if command == "undo" {
                        self.redo.push(previous)
                    } else {
                        self.undo.push(previous)
                    }
                    self.patch = entry.patch;
                    if !self.patch.valid_path(&self.path) {
                        self.path.clear();
                    }
                    self.reset_selection();
                    self.dirty = true;
                    self.pending_structure = true;
                    self.restore_arrays = entry.arrays;
                }
            }
            "add" => {
                let n: Node = serde_json::from_str(argument).map_err(|e| e.to_string())?;
                if !["obj", "msg", "text", "floatatom", "symbolatom"].contains(&n.kind.as_str())
                    || !n.x.is_finite()
                    || !n.y.is_finite()
                    || n.text.contains([';', '\n', '\r'])
                {
                    return Err("Invalid object".into());
                }
                self.checkpoint();
                self.current_mut().nodes.push(n);
                let index = self.current().nodes.len() - 1;
                let text = self.current().nodes[index].text.clone();
                self.current_mut().set_object_text(index, &text)?;
                self.sync_live();
                cx.notify();
                return Ok((self.current().nodes.len() - 1).to_string());
            }
            "connect" => {
                let w: Wire = serde_json::from_str(argument).map_err(|e| e.to_string())?;
                let p = self.current();
                if w.from >= p.nodes.len()
                    || w.to >= p.nodes.len()
                    || w.outlet >= p.ports(w.from).1
                    || w.inlet >= p.ports(w.to).0
                {
                    return Err("Invalid object or port".into());
                }
                if !p.wires.contains(&w) {
                    self.checkpoint();
                    self.current_mut().wires.push(w);
                }
            }
            "disconnect" => {
                let index: usize = argument.parse().map_err(|_| "Expected connection index")?;
                if index >= self.current().wires.len() {
                    return Err("Missing connection".into());
                }
                self.checkpoint();
                self.current_mut().wires.remove(index);
            }
            _ => return Err(format!("Unknown editor command: {command}")),
        }
        self.sync_live();
        cx.notify();
        Ok(String::new())
    }
    pub fn host(&mut self, command: &str, cx: &mut Context<Self>) {
        if command=="save-patch-folder"{
            #[cfg(all(feature="native-host",not(any(target_family="wasm",target_os="android"))))]
            if self.host_bridge.native_files(){self.native_patch_folder(cx);return;}
            let request=serde_json::json!({"name":self.save_name(),"source":self.save_source()});
            if let Err(error)=self.host_bridge.dispatch(command,&request.to_string()){self.log_line(format!("error: Save Patch Folder: {error}"));}cx.notify();return;
        }
        if command=="start"{self.host_bridge.prepare_playback(&self.document_name,self.sample_id.as_deref());}
        if command=="stop"{self.cancel_scripts=true;cx.notify();}
        self.sync_live();
        if command=="start"&&!self.runtime_frames.is_empty(){if let Err(error)=self.host_bridge.dispatch("resume",""){self.logs.push(error);}cx.notify();return;}
        #[cfg(all(feature="native-host",not(any(target_family="wasm",target_os="android"))))]
        if self.host_bridge.native_files()&&matches!(command,"open"|"save"){
            self.native_file(command,cx);return;
        }
        self.patch.ensure_ids(&mut self.next_id);
        let source = if command == "start" {
            serde_json::to_string(&crate::live::LiveDocument::new(&self.patch, false, false))
                .unwrap()
        } else {
            self.runtime_frames.last().map(|v|&v.patch).unwrap_or(&self.patch).source()
        };
        if let Err(e) = self.host_bridge.dispatch(command, &source) {
            self.logs.push(e);
        } else if command == "start" {
            self.engine_started=true;
            self.pending_structure = false;
            self.replace_document = false;
            self.restore_arrays = false;
        }
        cx.notify();
    }
    pub(crate) fn source_scope(&self)->u32{self.runtime_frames.last().map(|f|f.owner).unwrap_or(0)}
    pub(crate) fn apply_source_text(&mut self,source:&str,baseline:&str)->Result<(),String>{
        let old=self.edit_root();let mut next=self.next_id;
        let(patch,arrays)=crate::source_edit::prepare(source,baseline,old,&mut next)?;
        if patch==*old{return Ok(());}
        let templates=patch.preamble!=old.preamble;
        self.checkpoint();if arrays{self.array_checkpoint();}self.next_id=next;
        if let Some(view)=self.runtime_frames.last_mut(){view.patch=patch;}else{self.patch=patch;if !self.patch.valid_path(&self.path){self.path.clear();}self.replace_document|=templates;}
        self.restore_arrays=arrays;self.reset_selection();self.sync_live();Ok(())
    }
    fn correction_applied(&mut self){if self.error_overlay.visible(){self.console_recovery.begin(web_time::Instant::now(),self.console_revision);}}
    pub fn sync_live(&mut self) {
        if let Some(view)=self.runtime_frames.last_mut(){view.patch.ensure_ids(&mut self.next_id);if self.engine_started&&self.pending_structure{let doc=crate::live::LiveDocument::scoped(&view.patch,view.owner,self.restore_arrays);match self.host_bridge.dispatch("sync",&serde_json::to_string(&doc).unwrap()){Ok(())=>{self.pending_structure=false;self.restore_arrays=false;self.correction_applied();},Err(error)=>self.logs.push(error)}}return;}
        self.patch.ensure_ids(&mut self.next_id);
        if !self.engine_started || !self.pending_structure {
            return;
        }
        let document =
            crate::live::LiveDocument::new(&self.patch, self.restore_arrays, self.replace_document);
        match self.host_bridge.dispatch("sync", &serde_json::to_string(&document).unwrap()) {
            Ok(()) => {
                self.pending_structure = false;
                self.restore_arrays = false;
                self.replace_document = false;
                self.correction_applied();
            }
            Err(error) => self.logs.push(error),
        }
    }
    fn prepare_control_runtime(&mut self)->Result<(),String>{
        if !self.engine_started{
            self.patch.ensure_ids(&mut self.next_id);
            self.host_bridge.prepare_playback(&self.document_name,self.sample_id.as_deref());
            let document=crate::live::LiveDocument::new(&self.patch,true,self.replace_document);
            self.host_bridge.dispatch("start",&serde_json::to_string(&document).unwrap())?;
            self.engine_started=true;self.pending_structure=false;self.restore_arrays=false;self.replace_document=false;
        }else{self.sync_live();}
        Ok(())
    }
    fn send(&mut self, index: usize, selector: &str, values: serde_json::Value) {
        if crate::audience::capture(&self.patch,self.current().ids[index],selector,&values){return;}
        if let Err(error)=self.prepare_control_runtime(){self.logs.push(format!("Cannot prepare Pd controls: {error}"));return;}
        self.record_control(self.current().ids[index],selector,&values);
        let data = serde_json::json!({"receiver":format!("__gpui_in_{}",self.current().ids[index]),"selector":selector,"values":values});
        if let Err(e) = self.host_bridge.dispatch("message", &data.to_string()) {
            self.logs.push(e);
        }
    }
    fn feedback_value(&mut self,key:String,value:f32){
        let bang=self.current().ids.iter().position(|id|id.to_string()==key).and_then(|i|self.current().nodes[i].widget()).is_some_and(|w|w.name=="bng")||self.gop_controls().iter().any(|(id,n)|id.to_string()==key&&n.widget().is_some_and(|w|w.name=="bng"));
        if bang&&value!=0.{self.bang_flashes.insert(key.clone(),web_time::Instant::now()+std::time::Duration::from_millis(120));}
        self.values.insert(key,value);
    }
    fn value(&self, index: usize) -> f32 {
        self.values
            .get(&self.current().ids[index].to_string())
            .copied()
            .unwrap_or_else(|| {
                self.current().nodes[index]
                    .widget()
                    .map(|w| w.initial)
                    .unwrap_or(0.)
            })
    }
    fn set_control(&mut self, index: usize, value: f32) {
        self.values
            .insert(self.current().ids[index].to_string(), value);
        // Pd saves the last GUI value in the object's creation arguments.
        let node = &mut self.current_mut().nodes[index];
        if let Some(widget) = node.widget() {
            let slot = match widget.name.as_str() {
                "tgl" => Some(13),
                "hsl" | "vsl" | "nbx" => Some(17),
                "hradio" | "vradio" => Some(15),
                _ => None,
            };
            if let Some(slot) = slot {
                let mut atoms = crate::model::atoms(&node.text);
                if atoms.len() > slot {
                    let stored = if widget.name == "hsl" || widget.name == "vsl" {
                        widget.fraction(value).clamp(0., 1.)
                            * 100.
                            * (if widget.name == "hsl" {
                                widget.width
                            } else {
                                widget.height
                            } - 1.)
                    } else {
                        value
                    };
                    atoms[slot] = stored.to_string();
                    node.text = atoms.join(" ");
                }
            }
        }
        self.send(index, "float", serde_json::json!([value]));
    }
    fn properties(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected else { return };
        let (path, index) = self.graph(index).unwrap_or((self.edit_path(), index));
        let node = self.edit_root().at(&path).nodes[index].clone();
        let atoms = crate::model::atoms(&node.text);
        let name = atoms.first().map(String::as_str).unwrap_or("");
        let specs: Vec<(&str, usize, bool)> = if node.kind == "array" {
            vec![("Name", 0, false), ("Size", 1, true)]
        } else {
            match name {
                "hsl" | "vsl" | "nbx" => vec![
                    (if name == "nbx" { "Digits" } else { "Width" }, 1, true),
                    ("Height", 2, true),
                    ("Minimum", 3, true),
                    ("Maximum", 4, true),
                    ("Logarithmic (0/1)", 5, true),
                    ("Send symbol", 7, false),
                    ("Receive symbol", 8, false),
                    ("Label", 9, false),
                    ("Background", 14, false),
                    ("Foreground", 15, false),
                ],
                "tgl" => vec![
                    ("Size", 1, true),
                    ("Send symbol", 3, false),
                    ("Receive symbol", 4, false),
                    ("Label", 5, false),
                    ("Nonzero value", 14, true),
                    ("Background", 10, false),
                    ("Foreground", 11, false),
                ],
                "bng" => vec![
                    ("Size", 1, true),
                    ("Hold time (ms)", 2, true),
                    ("Send symbol", 5, false),
                    ("Receive symbol", 6, false),
                    ("Label", 7, false),
                    ("Background", 12, false),
                    ("Foreground", 13, false),
                ],
                "hradio" | "vradio" => vec![
                    ("Cell size", 1, true),
                    ("Cells", 4, true),
                    ("Send symbol", 5, false),
                    ("Receive symbol", 6, false),
                    ("Label", 7, false),
                    ("Background", 12, false),
                    ("Foreground", 13, false),
                ],
                "cnv" => vec![
                    ("Width", 2, true),
                    ("Height", 3, true),
                    ("Send symbol", 4, false),
                    ("Receive symbol", 5, false),
                    ("Label", 6, false),
                    ("Background", 11, false),
                ],
                "vu" => vec![
                    ("Width", 1, true),
                    ("Height", 2, true),
                    ("Receive symbol", 3, false),
                    ("Label", 4, false),
                    ("Background", 9, false),
                ],
                _ => {
                    self.logs
                        .push("Select a GUI widget or array to edit its properties.".into());
                    cx.notify();
                    return;
                }
            }
        };
        let fields = specs
            .into_iter()
            .filter(|(_, slot, _)| *slot < atoms.len())
            .map(|(label, slot, numeric)| {
                let input =
                    cx.new(|cx| InputState::new(window, cx).default_value(atoms[slot].clone()));
                (label.to_owned(), slot, numeric, input)
            })
            .collect::<Vec<_>>();
        let editor = cx.entity();
        let title = if node.kind == "array" {
            "Array properties"
        } else {
            "GUI properties"
        };
        let is_array = node.kind == "array";
        window.open_dialog(cx, move |dialog, _, _| {
            let fields = fields.clone();
            let path = path.clone();
            let editor = editor.clone();
            let atoms = atoms.clone();
            dialog
                .title(title)
                .w(px(430.))
                .child(
                    div()
                        .id("property-fields")
                        .v_flex()
                        .gap_2()
                        .max_h(px(390.))
                        .overflow_y_scroll()
                        .children(fields.iter().map(|(label, _, _, input)| {
                            div()
                                .h_flex()
                                .gap_2()
                                .items_center()
                                .child(div().w(px(150.)).child(label.clone()))
                                .child(Input::new(input).flex_1())
                        })),
                )
                .footer(
                    div()
                        .h_flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("cancel-properties")
                                .label("Cancel")
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(Button::new("apply-properties").label("Apply").on_click(
                            move |_, window, cx| {
                                let mut updated = atoms.clone();
                                for (label, slot, numeric, input) in &fields {
                                    let value = input.read(cx).value().to_string();
                                    if value.chars().any(|c| c.is_whitespace() || c == ';')
                                        || (*numeric
                                            && value
                                                .parse::<f32>()
                                                .ok()
                                                .is_none_or(|v| !v.is_finite()))
                                    {
                                        window.push_notification(format!("Invalid {label}"), cx);
                                        return;
                                    }
                                    updated[*slot] = if value.is_empty() {
                                        "empty".into()
                                    } else {
                                        value
                                    };
                                }
                                if is_array
                                    && updated[1]
                                        .parse::<usize>()
                                        .ok()
                                        .is_none_or(|n| n == 0 || n > 1_000_000)
                                {
                                    window.push_notification(
                                        "Array size must be between 1 and 1,000,000",
                                        cx,
                                    );
                                    return;
                                }
                                editor.update(cx, |e, cx| {
                                    if e.edit_root().valid_path(&path) {
                                        e.checkpoint();
                                        if is_array {
                                            e.array_checkpoint();
                                        }
                                        let p = if let Some(view)=e.runtime_frames.last_mut(){view.patch.at_mut(&path)}else{e.patch.at_mut(&path)};
                                        if index < p.nodes.len() {
                                            p.nodes[index].text = updated.join(" ");
                                            if is_array {
                                                p.data
                                                    .entry(index)
                                                    .or_default()
                                                    .resize(updated[1].parse().unwrap(), 0.);
                                            }
                                        }
                                        if e.path == path && e.selected == Some(index) {
                                            e.object_input.update(cx, |input, cx| {
                                                input.set_value(updated.join(" "), window, cx)
                                            });
                                        }
                                        e.values.clear();
                                        e.sync_live();cx.notify();
                                    }
                                });
                                window.close_dialog(cx);
                            },
                        )),
                )
        });
    }
    fn canvas_scope(&self)->u32{let mut scope=0;let mut patch=&self.patch;for index in &self.path{scope=patch.ids.get(*index).copied().unwrap_or(0);if let Some(child)=patch.children.get(index){patch=child;}else{break;}}self.runtime_frames.last().map(|frame|frame.owner).unwrap_or(scope)}
    fn canvas_pointer(&self,phase:i32,position:Point<Pixels>,delta:(f32,f32)){
        #[cfg(not(target_family="wasm"))]
        {let local=self.local(position);let _=self.host_bridge.dispatch("canvas-mouse",&serde_json::json!({"id":self.canvas_scope(),"phase":phase,"position":[local.0,local.1],"screen":[f32::from(position.x)+self.host_window_origin.0,f32::from(position.y)+self.host_window_origin.1],"delta":[delta.0,delta.1]}).to_string());}
        #[cfg(target_family="wasm")]
        let _=(phase,position,delta);
    }
    fn local(&self, p: Point<Pixels>) -> (f32, f32) {
        let d = p - self.bounds.get().origin;
        (f32::from(d.x) / self.zoom, f32::from(d.y) / self.zoom)
    }
    fn graph(&self, index: usize) -> Option<(Vec<usize>, usize)> {
        if self.current().nodes[index].kind == "array" {
            return Some((self.edit_path(), index));
        }
        let child = self.current().children.get(&index)?;
        child.graph_size()?;
        let array = child.nodes.iter().position(|n| n.kind == "array")?;
        let mut path = self.edit_path();
        path.push(index);
        Some((path, array))
    }
    pub(crate) fn apply_stroke(&mut self,stroke:&crate::audience::Stroke,cx:&mut Context<Self>)->Option<crate::audience::Stroke>{
        // Checkpoints repeat. Do not overwrite an in-progress stroke with its own echo.
        if matches!(self.drag,Some(Drag::Array{..}|Drag::RuntimeArray{..})) && crate::audience::following() {
            return None;
        }
        let (id,path,index)=stroke.resolve(&self.patch)?;
        let start=stroke.start as usize;
        let mut values=vec![serde_json::json!(start)];
        values.extend(stroke.samples.iter().map(|v|serde_json::json!(v)));
        let message=serde_json::json!({"receiver":format!("__gpui_array_{id}"),"selector":"list","values":values});
        self.host_bridge.dispatch("message",&message.to_string()).ok()?;
        let data=self.patch.at_mut(&path).data.get_mut(&index)?;
        let span=start..start+stroke.samples.len();
        data[span.clone()].copy_from_slice(&stroke.samples);
        if let Some(dst)=self.runtime_arrays.get_mut(&id).and_then(|v|v.get_mut(span)){
            dst.copy_from_slice(&stroke.samples);
        }
        let base=start/crate::audience::PAGE*crate::audience::PAGE;
        cx.notify();
        Some(crate::audience::Stroke{start:base as u32,samples:data[base..data.len().min(base+crate::audience::PAGE)].to_vec(),..stroke.clone()})
    }
    fn draw_sample(
        &mut self,
        path: &[usize],
        index: usize,
        frame: (f32, f32, f32, f32),
        x: f32,
        y: f32,
        last: Option<(usize,f32)>,
    ) -> (usize,f32) {
        if crate::audience::watch_only(){return last.unwrap_or_default();}
        let p = if let Some(view)=self.runtime_frames.last_mut(){view.patch.at_mut(path)}else{self.patch.at_mut(path)};
        let data = p.data.get_mut(&index).expect("Array has data");
        if data.is_empty() {
            return (0,0.);
        }
        let at =
            (((x - frame.0) / frame.2).clamp(0., 1.) * (data.len() - 1) as f32).round() as usize;
        let (high, low) = array_range(p.extra.as_slice());
        let value = high + (low - high) * ((y - frame.1) / frame.3).clamp(0., 1.);
        let (from,old) = last.unwrap_or((at,value));
        let from=from.min(data.len()-1);
        let distance = at.abs_diff(from);
        for step in 0..=distance {
            let i = if at >= from { from + step } else { from - step };
            let v = if distance == 0 {
                value
            } else {
                old + (value - old) * step as f32 / distance as f32
            };
            data[i] = v;
            let message = serde_json::json!({"receiver":format!("__gpui_array_{}",p.ids[index]),"selector":"list","values":[i,v]});
            let _ = self.host_bridge.dispatch("message", &message.to_string());
        }
        let id=p.ids[index];
        let samples=data[from.min(at)..=from.max(at)].to_vec();
        crate::audience::draw(&self.patch,id,from.min(at),&samples);
        self.dirty = true;
        (at,value)
    }
    fn gop_controls(&self)->Vec<(u32,Node)> {
        let p=self.current();let mut result=Vec::new();
        for (i,id) in p.ids.iter().enumerate(){if let Some(view)=self.gops.get(id).filter(|view|view.graph){
            for control in &view.controls {if let Some(mut node)=control.node.clone(){node.x+=p.nodes[i].x;node.y+=p.nodes[i].y;result.push((control.id,node));}}
        }}result
    }
    fn record_control(&mut self,id:u32,selector:&str,values:&serde_json::Value){
        if !self.interaction_recorder.active&&!self.help_interactions.active{return;}
        let index=self.current().ids.iter().position(|key|*key==id);
        let node=index.map(|i|self.current().nodes[i].clone()).or_else(||self.gop_controls().into_iter().find(|(key,_)|*key==id).map(|(_,n)|n));
        let event=serde_json::json!({"at_unix_ms":crate::help_audition::now_ms(),"id":id,"index":index,"path":self.path,"runtime_owner":self.runtime_frames.last().map(|v|v.owner),"actions":node.as_ref().map(crate::interaction::actions),"text":node.map(|n|n.text),"selector":selector,"values":values});
        self.interaction_recorder.push(event.clone());self.help_interactions.push(event);
    }
    fn send_gop(&mut self,id:u32,selector:&str,values:serde_json::Value){
        if crate::audience::capture(&self.patch,id,selector,&values){return;}
        if let Err(error)=self.prepare_control_runtime(){self.logs.push(format!("Cannot prepare Pd controls: {error}"));return;}
        self.record_control(id,selector,&values);
        let argument=serde_json::json!({"receiver":format!("__gpui_in_{id}"),"selector":selector,"values":values});
        if let Err(error)=self.host_bridge.dispatch("message",&argument.to_string()){self.logs.push(error);}
    }
    fn runtime_array_frames(&self)->Vec<(u32,(f32,f32,f32,f32),[f32;2])>{
        let mut result=vec![];let patch=self.current();
        for(i,id)in patch.ids.iter().enumerate(){if let Some(view)=self.gops.get(id).filter(|v|v.graph){for control in &view.controls{if control.flags&2!=0{result.push((control.id,(patch.nodes[i].x+control.x,patch.nodes[i].y+control.y,control.width.max(1.),control.height.max(1.)),control.range));}}}}
        if !self.runtime_frames.is_empty(){for(i,node)in patch.nodes.iter().enumerate().filter(|(_,n)|n.kind=="array"){let control=self.runtime_nodes.get(&patch.ids[i]);result.push((patch.ids[i],(node.x,node.y,control.map(|c|c.width).filter(|v|*v>0.).unwrap_or(260.),control.map(|c|c.height).filter(|v|*v>0.).unwrap_or(140.)),control.map(|c|c.range).unwrap_or([1.,-1.])));}}
        result
    }
    fn draw_runtime_array(&mut self,id:u32,frame:(f32,f32,f32,f32),range:[f32;2],x:f32,y:f32,last:Option<(usize,f32)>)->(usize,f32){
        if crate::audience::watch_only(){return last.unwrap_or_default();}
        if self.edit_root().find_id(id).is_some(){self.dirty=true;}
        let Some(data)=self.runtime_arrays.get_mut(&id).filter(|d|!d.is_empty())else{return (0,0.);};
        let at=(((x-frame.0)/frame.2).clamp(0.,1.)*(data.len()-1)as f32).round()as usize;
        let value=range[0]+(range[1]-range[0])*((y-frame.1)/frame.3).clamp(0.,1.);let (from,old)=last.unwrap_or((at,value));let from=from.min(data.len()-1);let distance=at.abs_diff(from);
        for step in 0..=distance{let index=if at>=from{from+step}else{from-step};let value=if distance==0{value}else{old+(value-old)*step as f32/distance as f32};data[index]=value;let message=serde_json::json!({"receiver":format!("__gpui_array_{id}"),"selector":"list","values":[index,value]});let _=self.host_bridge.dispatch("message",&message.to_string());}
        crate::audience::draw(&self.patch,id,from.min(at),&data[from.min(at)..=from.max(at)]);
        (at,value)
    }
    fn press_button(&mut self,id:u32,widget:&crate::model::Widget,value:f32){
        if widget.count==2{self.send_gop(id,"bang",serde_json::json!([]));self.values.insert(id.to_string(),1.);self.bang_flashes.insert(id.to_string(),web_time::Instant::now()+std::time::Duration::from_millis(120));}
        else{let value=if widget.count==0||value==0.{1.}else{0.};self.values.insert(id.to_string(),value);self.send_gop(id,"float",serde_json::json!([value]));if widget.count==0{self.pressed_buttons.insert(id);}}
    }
    fn open_choices(&mut self,id:u32,window:&mut Window,cx:&mut Context<Self>){
        let choices=self.gops.values().flat_map(|v|v.controls.iter()).chain(self.runtime_nodes.values()).find(|c|c.id==id).map(|c|c.choices.clone()).unwrap_or_default();
        let editor=cx.entity();window.open_dialog(cx,move|dialog,_,_|dialog.title("Select preset").w(px(260.)).child(div().v_flex().children(choices.iter().enumerate().map(|(index,label)|{let editor=editor.clone();Button::new(SharedString::from(format!("pd-choice-{index}"))).label(label.clone()).on_click(move|_,window,cx|{editor.update(cx,|editor,cx|{editor.send_gop(id,"float",serde_json::json!([index]));cx.notify();});window.close_dialog(cx);})}))).footer(Button::new("close-choices").label("Close").on_click(|_,window,cx|window.close_dialog(cx))));
    }
    fn pad_press(&mut self,id:u32,node:Node,x:f32,y:f32){
        let w=node.widget().unwrap();let px=x-node.x;let py=w.height-(y-node.y);
        self.send_gop(id,"_gpui_pointer",serde_json::json!([0,px,py]));
        self.drag=Some(Drag::Pad{id,node,x:px,y:py});
    }
    fn keyboard_press(&mut self,id:u32,node:Node,x:f32,y:f32){
        let Some(widget)=node.widget()else{return;};let note=keyboard_note(&widget,x-node.x,y-node.y);
        let velocity=keyboard_velocity(&widget,note,y-node.y);
        self.send_gop(id,"list",serde_json::json!([note,velocity]));self.values.insert(id.to_string(),note);
        self.drag=Some(Drag::Keyboard{id,node,note});
    }
    fn release_pointer(&mut self){
        for id in std::mem::take(&mut self.pressed_buttons){self.send_gop(id,"float",serde_json::json!([0]));self.values.insert(id.to_string(),0.);}
        match self.drag.take(){
            Some(Drag::Keyboard{id,note,..})=>{self.send_gop(id,"off",serde_json::json!([note]));self.values.insert(id.to_string(),-1.);}
            Some(Drag::Pad{id,x,y,..})=>self.send_gop(id,"_gpui_pointer",serde_json::json!([2,x,y])),
            _=>{}
        }
        for(id,node)in self.gop_controls().into_iter().chain(self.current().ids.iter().copied().zip(self.current().nodes.iter().cloned())).collect::<Vec<_>>(){if node.widget().is_some_and(|w|w.name=="bng"){self.values.insert(id.to_string(),0.);}}
    }
    fn restore_canvas_press(&mut self){
        if let Some((id,value))=self.canvas_press_value.take(){
            if let Some(index)=self.current().ids.iter().position(|n|*n==id){self.set_control(index,value);}
            else{self.values.insert(id.to_string(),value);self.send_gop(id,"float",serde_json::json!([value]));}
        }
    }
    pub(crate) fn pause_agent_pointer(&mut self){if let Some(pointer)=&mut self.agent_pointer{pointer.2=false;}self.agent_reveal=None;}
    pub(crate) fn stop_agent_pointer(&mut self){self.agent_pointer=None;self.agent_reveal=None;self.agent_scene=Default::default();self.agent_wire=None;}
    pub(crate) fn cancel_canvas_pointer(&mut self){self.restore_canvas_press();self.release_pointer();self.drag=None;self.pending_wire=None;self.mouse_pan=Default::default();}
    fn pan_canvas(&mut self,delta:[f32;2]){
        self.agent_follow.suspend();self.agent_reveal=None;self.source_layout_key.clear();
        self.fit_restore=None;self.canvas_home_pending=false;
        let offset=self.canvas_scroll.offset();let max=self.canvas_scroll.max_offset();
        self.canvas_scroll.set_offset(point(px((f32::from(offset.x)+delta[0]).clamp(-f32::from(max.x).max(0.),0.)),px((f32::from(offset.y)+delta[1]).clamp(-f32::from(max.y).max(0.),0.))));
    }
    fn canvas_mouse_down(&mut self,event:&MouseDownEvent,window:&mut Window,cx:&mut Context<Self>){
        let button=match event.button{MouseButton::Left=>1,MouseButton::Right=>2,_=>return};
        if self.mouse_pan.press(button,[f32::from(event.position.x),f32::from(event.position.y)]){
            self.restore_canvas_press();self.release_pointer();self.drag=None;self.pending_wire=None;
            window.prevent_default();cx.stop_propagation();cx.notify();return;
        }
        if self.mouse_pan.consuming()||button!=1{return;}
        let (x,y)=self.local(event.position);
        self.canvas_press_value=self.gop_controls().into_iter().chain(self.current().ids.iter().copied().zip(self.current().nodes.iter().cloned())).find_map(|(id,node)|{
            let numeric=node.kind=="floatatom"||node.widget().is_some_and(|w|matches!(w.name.as_str(),"tgl"|"hsl"|"vsl"|"nbx"|"knob"|"hradio"|"vradio"));
            (numeric&&x>=node.x&&y>=node.y&&x<=node.x+node.width()&&y<=node.y+node.height()).then(||(id,self.values.get(&id.to_string()).copied().unwrap_or_else(||node.widget().map(|w|w.initial).unwrap_or(0.))))
        });
        self.mouse_down(event,window,cx);
        let blank=self.current().hit_test(x,y,!self.edit_mode).is_none()&&!self.gop_controls().iter().any(|(_,n)|x>=n.x&&x<=n.x+n.width()&&y>=n.y&&y<=n.y+n.height());
        if blank&&!event.modifiers.shift&&self.selected_wire.is_none()&&self.pending_wire.is_none()&&(self.drag.is_none()||matches!(self.drag,Some(Drag::Marquee{..}))){
            self.drag=None;self.mouse_pan.start_left([f32::from(event.position.x),f32::from(event.position.y)]);window.prevent_default();cx.stop_propagation();
        }
    }
    fn canvas_mouse_move(&mut self,event:&MouseMoveEvent,cx:&mut Context<Self>){
        if self.mouse_pan.consuming(){if let Some(delta)=self.mouse_pan.movement([f32::from(event.position.x),f32::from(event.position.y)]){self.pan_canvas(delta);cx.notify();}cx.stop_propagation();return;}
        self.mouse_move(event,cx);
    }
    fn canvas_mouse_up(&mut self,event:&MouseUpEvent,cx:&mut Context<Self>){
        let button=match event.button{MouseButton::Left=>1,MouseButton::Right=>2,_=>return};
        if button==1 && self.mouse_pan.consuming() {
            if let Some(delta)=self.mouse_pan.movement([f32::from(event.position.x),f32::from(event.position.y)]){self.pan_canvas(delta);}
        }
        if self.mouse_pan.release(button){cx.stop_propagation();cx.notify();return;}
        if button==1{self.canvas_press_value=None;self.canvas_pointer(2,event.position,(0.,0.));self.release_pointer();cx.notify();}
    }
    fn gop_press(&mut self,x:f32,y:f32,position:Point<Pixels>,window:&mut Window,cx:&mut Context<Self>)->bool {
        for(id,frame,range)in self.runtime_array_frames().into_iter().rev(){if x>=frame.0&&y>=frame.1&&x<=frame.0+frame.2&&y<=frame.1+frame.3&&self.runtime_arrays.get(&id).is_some_and(|d|!d.is_empty()){
            if self.edit_root().find_id(id).is_some(){let pending=self.pending_structure;self.checkpoint();self.array_checkpoint();self.pending_structure=pending;}
            let last=self.draw_runtime_array(id,frame,range,x,y,None);self.drag=Some(Drag::RuntimeArray{id,frame,range,last});return true;
        }}
        for (id,node) in self.gop_controls().into_iter().rev(){
            if id==0||x<node.x||y<node.y||x>node.x+node.width()||y>node.y+node.height(){continue;}
            if node.kind=="msg" {self.send_gop(id,"bang",serde_json::json!([]));return true;}
            let widget=node.widget();let value=self.values.get(&id.to_string()).copied().unwrap_or_else(||widget.as_ref().map(|w|w.initial).unwrap_or(0.));
            let next=if let Some(w)=&widget {match w.name.as_str(){
                "pad"|"slider2d"|"circle"=>{self.pad_press(id,node.clone(),x,y);return true;},
                "keyboard"=>{self.keyboard_press(id,node.clone(),x,y);return true;},
                "button"=>{self.press_button(id,w,value);return true;},
                "popmenu"=>{self.open_choices(id,window,cx);return true;},
                "knob"=>{self.drag=Some(Drag::Gop{id,node:node.clone(),start:position,value});return true;},
                "bng"=>{let r=w.width/2.;if ((x-node.x-r).powi(2)+(y-node.y-r).powi(2))>r*r{continue;}self.values.insert(id.to_string(),1.);self.send_gop(id,"bang",serde_json::json!([]));return true;},
                "tgl"=>if value==0.{if w.high==0.{1.}else{w.high}}else{0.},
                "hsl"|"vsl"=>{self.drag=Some(Drag::Gop{id,node:node.clone(),start:position,value});w.slider_value(if w.name=="hsl"{(x-node.x)/w.width}else{1.-(y-node.y)/w.height})},
                "hradio"|"vradio"=>{let t=if w.name=="hradio"{(x-node.x)/w.width}else{(y-node.y)/w.height};(t*w.count as f32).floor().clamp(0.,w.high)},
                "nbx"|"numbox~"=>{self.drag=Some(Drag::Gop{id,node:node.clone(),start:position,value});return true;},
                _=>continue,
            }}else if node.kind=="floatatom" {self.drag=Some(Drag::Gop{id,node:node.clone(),start:position,value});return true;}else{continue;};
            self.values.insert(id.to_string(),next);self.send_gop(id,"float",serde_json::json!([next]));return true;
        }false
    }
    fn open_text_buffer(&mut self,name:&str,window:&mut Window,cx:&mut Context<Self>){
        let Some(source)=crate::patch_script::read(&self.patch,name) else {self.logs.push(format!("No embedded text buffer {name}"));cx.notify();return;};
        let name=name.to_string();let owner=cx.entity();
        let input=cx.new(|cx|gpui_kit::component::input::TextareaState::new(window,cx).rows(16).default_value(source));
        let width=(f32::from(window.viewport_size().width)-32.).clamp(200.,900.);
        let height=(f32::from(window.viewport_size().height)-210.).clamp(100.,500.);
        window.open_dialog(cx,move|dialog,_,_|{
            let editor=owner.clone();let field=input.clone();let buffer=name.clone();
            let key_editor=owner.clone();let key_field=input.clone();let key_buffer=name.clone();
            dialog.title(format!("text: {name}")).w(px(width))
                .child(div().v_flex().gap_2().on_key_down(move|event:&KeyDownEvent,_,cx|{
                    if event.keystroke.key=="s"&&(event.keystroke.modifiers.control||event.keystroke.modifiers.platform){
                        let source=key_field.read(cx).value().to_string();let _=key_editor.update(cx,|editor,cx|editor.command("save-patch-script",&serde_json::json!({"name":key_buffer,"source":source}).to_string(),cx));cx.stop_propagation();
                    }
                }).child("Save text / Ctrl+S updates this buffer. Save .pd keeps it in the document.")
                .child(gpui_kit::component::input::Textarea::new(&input).w_full().h(px(height))))
                .footer(div().h_flex().gap_2()
                    .child(Button::new("save-text-buffer").label("Save text").on_click(move|_,_,cx|{let source=field.read(cx).value().to_string();let _=editor.update(cx,|editor,cx|editor.command("save-patch-script",&serde_json::json!({"name":buffer,"source":source}).to_string(),cx));}))
                    .child(Button::new("close-text-buffer").label("Close").on_click(|_,window,cx|window.close_dialog(cx))))
        });
    }
    fn mouse_down(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        self.canvas_pointer(0,ev.position,(0.,0.));
        let (x, y) = self.local(ev.position);
        let click_count=ev.click_count;
        #[cfg(target_os="android")]
        let click_count={let now=std::time::Instant::now();let double=self.last_tap.is_some_and(|(time,p)|now.duration_since(time).as_millis()<400&&(x-p.0).hypot(y-p.1)<12./self.zoom);self.last_tap=if double{None}else{Some((now,(x,y)))};if double{2}else{click_count}};
        self.pointer = (x, y);
        self.selected_wire = None;
        let running = !self.edit_mode || ev.modifiers.control || ev.modifiers.platform;
        if click_count==2{
            if let Some(i)=self.current().nodes.iter().enumerate().rev().find_map(|(i,node)|{
                let id=self.current().ids[i];let view=self.gops.get(&id);
                let (w,h)=view.filter(|v|v.graph).map(|v|(v.width,v.height)).unwrap_or((node.width(),node.height()));
                (x>=node.x&&y>=node.y&&x<=node.x+w&&y<=node.y+h&&(view.is_some_and(|v|v.abstraction)||!self.runtime_frames.is_empty()&&node.kind=="restore")).then_some(i)
            }){let id=self.current().ids[i];if let Err(error)=self.host_bridge.dispatch("view",&id.to_string()){self.logs.push(error);}cx.notify();return;}
        }
        if running&&self.gop_press(x,y,ev.position,window,cx){cx.stop_propagation();cx.notify();return;}
        let graph_hit=self.current().ids.iter().enumerate().rev().find_map(|(i,id)|{
            let view=self.gops.get(id).filter(|view|view.graph)?;let n=&self.current().nodes[i];
            (x>=n.x&&x<=n.x+view.width&&y>=n.y&&y<=n.y+view.height).then_some(i)
        });
        let hit = self.current().hit_test(x, y, running).into_iter().chain(graph_hit).max();
        if let Some(i) = hit {
            let n = self.current().nodes[i].clone();
            if running||click_count==2 {
                let args=crate::model::atoms(&n.text);
                if args.len()==4&&args[0]=="text"&&args[1]=="define"&&args[2]=="-k" {
                    self.open_text_buffer(&args[3],window,cx);return;
                }
                if args.first().is_some_and(|name|name=="js") {if let Some(name)=args.get(1){self.open_text_buffer(name,window,cx);}return;}
                if n.text=="loadbang" {self.send(i,"loadbang",serde_json::json!([0]));cx.notify();return;}
            }
            let (w, h) = self.current().dimensions(i);
            let (ins, outs) = self.current().ports(i);
            if click_count == 2 && self.current().children.contains_key(&i) {
                self.path.push(i);
                self.reset_canvas_view();
                self.reset_selection();
                cx.notify();
                return;
            }
            if !running && ev.modifiers.shift {
                if !self.selection.insert(i) {
                    self.selection.remove(&i);
                }
                self.selected = self.selection.last().copied();
                cx.notify();
                return;
            }
            if !self.selection.contains(&i) {
                self.selection = BTreeSet::from([i]);
            }
            self.selected = Some(i);
            let value = if running && n.actionable() {
                self.value(i).to_string()
            } else {
                n.text.clone()
            };
            self.object_input
                .update(cx, |v, cx| v.set_value(value, window, cx));
            if !running {
                if (y - n.y).abs() < 6. && ins > 0 {
                    if let Some((from, outlet)) = self.pending_wire.take() {
                        let inlet = nearest_port(x - n.x, w, ins);
                        let wire = Wire {
                            from,
                            outlet,
                            to: i,
                            inlet,
                        };
                        if !self.current().wires.contains(&wire) {
                            self.checkpoint();
                            self.current_mut().wires.push(wire);
                        }
                        cx.notify();
                        return;
                    }
                }
                if (y - n.y - h).abs() < 6. && outs > 0 {
                    self.pending_wire = Some((i, nearest_port(x - n.x, w, outs)));
                    cx.notify();
                    return;
                }
                self.drag = Some(Drag::Object {
                    positions: self
                        .selection
                        .iter()
                        .map(|&i| {
                            let n = &self.current().nodes[i];
                            (i, n.x, n.y)
                        })
                        .collect(),
                    start: ev.position,
                    moved: false,
                });
                if click_count == 2 {
                    self.object_input
                        .read(cx)
                        .focus_handle(cx)
                        .focus(window, cx);
                }
            } else if let Some((path, array)) = self.graph(i) {
                let pending = self.pending_structure;
                self.checkpoint();
                self.array_checkpoint();
                self.pending_structure = pending;
                let frame = (n.x, n.y, w, h);
                let last = self.draw_sample(&path, array, frame, x, y, None);
                self.drag = Some(Drag::Array {
                    path,
                    index: array,
                    frame,
                    last,
                });
            } else if let Some(widget) = n.widget() {
                match widget.name.as_str() {
                    "pad"|"slider2d"|"circle"=>{let id=self.current().ids[i];self.pad_press(id,n.clone(),x,y);}
                    "keyboard"=>{let id=self.current().ids[i];self.keyboard_press(id,n.clone(),x,y);}
                    "button"=>{self.press_button(self.current().ids[i],&widget,self.value(i));}
                    "popmenu"=>{self.open_choices(self.current().ids[i],window,cx);}
                    "knob"=>{self.drag=Some(Drag::Control{index:i,start:ev.position,value:self.value(i)}); }
                    "bng" => {
                        self.values.insert(self.current().ids[i].to_string(), 1.);
                        self.send(i, "bang", serde_json::json!([]));
                    }
                    "tgl" => self.set_control(
                        i,
                        if self.value(i) == 0. {
                            if widget.high == 0. { 1. } else { widget.high }
                        } else {
                            0.
                        },
                    ),
                    "hsl" | "vsl" => {
                        let t = if widget.name == "hsl" {
                            (x - n.x) / w
                        } else {
                            1. - (y - n.y) / h
                        };
                        self.set_control(i, widget.slider_value(t));
                        self.drag = Some(Drag::Control {
                            index: i,
                            start: ev.position,
                            value: self.value(i),
                        });
                    }
                    "hradio" | "vradio" => {
                        let t = if widget.name == "hradio" {
                            (x - n.x) / w
                        } else {
                            (y - n.y) / h
                        };
                        self.set_control(
                            i,
                            (t * widget.count as f32).floor().clamp(0., widget.high),
                        );
                    }
                    "nbx" | "numbox~" => {
                        self.drag = Some(Drag::Control {
                            index: i,
                            start: ev.position,
                            value: self.value(i),
                        })
                    }
                    _ => {}
                }
            } else if n.kind == "msg" {
                self.send(i, "bang", serde_json::json!([]));
            } else if n.kind == "floatatom" {
                self.drag = Some(Drag::Control {
                    index: i,
                    start: ev.position,
                    value: self.value(i),
                });
            }
        } else {
            self.selected = None;
            if !ev.modifiers.shift {
                self.selection.clear();
            }
            if !running {
                for (i, w) in self.current().wires.iter().enumerate() {
                    let (a, b) = wire_points(self.current(), w);
                    if line_distance((x, y), a, b) < 5. {
                        self.selected_wire = Some(i);
                        break;
                    }
                }
                if self.selected_wire.is_none() {
                    self.drag = Some(Drag::Marquee {
                        start: (x, y),
                        current: (x, y),
                        base: self.selection.clone(),
                    });
                }
            }
        }
        cx.notify();
    }
    fn mouse_move(&mut self, ev: &MouseMoveEvent, cx: &mut Context<Self>) {
        self.canvas_pointer(1,ev.position,(0.,0.));
        self.pointer = self.local(ev.position);
        let Some(drag) = self.drag.take() else { return };
        let (x, y) = self.local(ev.position);
        self.drag = match drag {
            Drag::Marquee { start, base, .. } => {
                self.selection = base
                    .union(&self.current().in_rectangle(start, (x, y)))
                    .copied()
                    .collect();
                self.selected = self.selection.last().copied();
                Some(Drag::Marquee {
                    start,
                    current: (x, y),
                    base,
                })
            }
            Drag::Object {
                positions,
                start,
                mut moved,
            } => {
                let delta = ev.position - start;
                if delta.x.abs() + delta.y.abs() > px(2.) {
                    if !moved {
                        self.checkpoint();
                        moved = true;
                    }
                    let min_x = positions
                        .iter()
                        .map(|(_, x, _)| *x)
                        .fold(f32::INFINITY, f32::min);
                    let min_y = positions
                        .iter()
                        .map(|(_, _, y)| *y)
                        .fold(f32::INFINITY, f32::min);
                    let dx = (f32::from(delta.x) / self.zoom).max(-min_x);
                    let dy = (f32::from(delta.y) / self.zoom).max(-min_y);
                    for &(i, x, y) in &positions {
                        let n = &mut self.current_mut().nodes[i];
                        n.x = x + dx;
                        n.y = y + dy;
                    }
                    self.pending_structure = true;
                }
                Some(Drag::Object {
                    positions,
                    start,
                    moved,
                })
            }
            Drag::Pad{id,node,..}=>{let w=node.widget().unwrap();let px=x-node.x;let py=w.height-(y-node.y);self.send_gop(id,"_gpui_pointer",serde_json::json!([1,px,py]));Some(Drag::Pad{id,node,x:px,y:py})}
            Drag::Keyboard{id,node,note}=>{
                let widget=node.widget().unwrap();let next=keyboard_note(&widget,x-node.x,y-node.y);
                if next!=note&&x>=node.x&&x<node.x+widget.width&&y>=node.y&&y<node.y+widget.height{
                    self.send_gop(id,"off",serde_json::json!([note]));
                    self.send_gop(id,"list",serde_json::json!([next,keyboard_velocity(&widget,next,y-node.y)]));self.values.insert(id.to_string(),next);
                    Some(Drag::Keyboard{id,node,note:next})
                }else{Some(Drag::Keyboard{id,node,note})}
            }
            Drag::RuntimeArray{id,frame,range,last}=>{let last=self.draw_runtime_array(id,frame,range,x,y,Some(last));Some(Drag::RuntimeArray{id,frame,range,last})}
            Drag::Gop{id,node,start,value}=>{
                let next=if let Some(w)=node.widget(){if w.name=="knob"{w.slider_value(w.fraction(value)-f32::from((ev.position-start).y)/100.)}else if w.name=="hsl"||w.name=="vsl"{w.slider_value(if w.name=="hsl"{(x-node.x)/w.width}else{1.-(y-node.y)/w.height})}else{(value-f32::from((ev.position-start).y)).clamp(w.low.min(w.high),w.low.max(w.high))}}else{value-f32::from((ev.position-start).y)};
                self.values.insert(id.to_string(),next);self.send_gop(id,"float",serde_json::json!([next]));Some(Drag::Gop{id,node,start,value})
            }
            Drag::Control {
                index,
                start,
                value,
            } => {
                let n = self.current().nodes[index].clone();
                let v = if let Some(w) = n.widget() {
                    if w.name=="knob"{w.slider_value(w.fraction(value)-f32::from((ev.position-start).y)/100.)}else if w.name == "hsl" || w.name == "vsl" {
                        w.slider_value(if w.name == "hsl" {
                            (x - n.x) / w.width
                        } else {
                            1. - (y - n.y) / w.height
                        })
                    } else {
                        (value - f32::from((ev.position - start).y))
                            .clamp(w.low.min(w.high), w.low.max(w.high))
                    }
                } else {
                    value - f32::from((ev.position - start).y)
                };
                self.set_control(index, v);
                Some(Drag::Control {
                    index,
                    start,
                    value,
                })
            }
            Drag::Array {
                path,
                index,
                frame,
                last,
            } => {
                let last = self.draw_sample(&path, index, frame, x, y, Some(last));
                Some(Drag::Array {
                    path,
                    index,
                    frame,
                    last,
                })
            }
        };
        cx.notify();
    }
}
impl EventEmitter<PanelEvent> for Editor {}
impl Focusable for Editor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl BasePanel for Editor {
    fn panel_name(&self) -> &'static str {
        "PdCanvas"
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
}
impl Panel for Editor {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let description=self.sample_info.as_deref().unwrap_or("").trim();
        format!("{}{}{}",self.document_name,
            if description.is_empty(){String::new()}else{format!(" - {description}")},
            if self.dirty{" *"}else{""})
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.console_recovery.resolved(web_time::Instant::now(),self.console_revision){self.clear_console();}
        if self.console_recovery.pending(){window.request_animation_frame();}
        #[cfg(not(target_family="wasm"))]
        {
            let scope=self.canvas_scope();let wb=window.window_bounds().get_bounds();self.host_window_origin=(f32::from(wb.origin.x),f32::from(wb.origin.y));
            if let Some(previous)=self.host_canvas_scope.filter(|previous|*previous!=scope){let _=self.host_bridge.dispatch("canvas-state",&serde_json::json!({"id":previous,"active":false,"visible":false,"editing":self.edit_mode,"bounds":[0,0,0,0]}).to_string());}
            self.host_canvas_scope=Some(scope);
        }
        let state_scope=self.canvas_scope();let state_editing=self.edit_mode;let state_host=self.host_bridge.clone();let capture_active=self.pane_active;
        #[cfg(target_os="android")]
        let touch_scroll=self.canvas_scroll.clone();
        let p = self.current().clone();
        let mut pictures=Vec::new();let host=self.host_bridge.clone();
        for(i,node)in p.nodes.iter().enumerate(){
            let atoms=crate::model::atoms(&node.text);
            if node.kind=="obj"&&atoms.first().is_some_and(|s|matches!(s.as_str(),"pic"|"else/pic")){
                if let Some(filename)=atoms.get(2){
                    let key=format!("{}:{filename}",self.sample_id.as_deref().unwrap_or(&self.document_name));
                    let image=self.pictures.entry(key).or_insert_with(||{
                        let bytes=host.asset_bytes(&filename.replace("\\ "," "))?;
                        if bytes.len()<10||!bytes.starts_with(b"GIF8"){return None;}
                        let width=u16::from_le_bytes([bytes[6],bytes[7]])as f32;let height=u16::from_le_bytes([bytes[8],bytes[9]])as f32;
                        Some((std::sync::Arc::new(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Gif,bytes)),width,height))
                    });
                    if let Some((image,w,h))=image{pictures.push((i,node.x,node.y,*w,*h,image.clone()));}
                }
            }
        }
        let picture_indices=pictures.iter().map(|v|v.0).collect::<BTreeSet<_>>();let paint_picture_indices=picture_indices.clone();
        let highlights = crate::audience::highlights(&self.patch);
        let paint_patch = p.clone();
        let paint_values = self.values.clone();
        let mut capture_rects:Vec<(f32,f32,f32,f32)>=self.runtime_array_frames().into_iter().map(|(_,frame,_)|frame).collect();

        if self.edit_mode{for(i,node)in self.current().nodes.iter().enumerate(){let(w,h)=self.current().dimensions(i);capture_rects.push((node.x-6.,node.y-6.,w+12.,h+12.));}}
        for (_,node)in self.gop_controls().into_iter().chain(self.current().nodes.iter().cloned().map(|n|(0,n))){if node.actionable(){capture_rects.push((node.x,node.y,node.width(),node.height()));}}
        let paint_runtime_nodes=self.runtime_nodes.clone();
        let paint_arrays=self.runtime_arrays.clone();
        let paint_gops=self.gops.clone();
        let label_gops=self.gops.clone();
        let gop_controls=self.gop_controls();
        let bounds = self.bounds.clone();
        let selected = self.selection.clone();
        let narration_comments=self.narration_comments.clone();
        let paint_selected = selected.clone();
        let marquee = match &self.drag {
            Some(Drag::Marquee { start, current, .. }) => Some((*start, *current)),
            _ => None,
        };
        let selected_wire = self.selected_wire;
        let edit = self.edit_mode;
        if self.fit_restore.is_some() {
            let left=p.nodes.iter().map(|n|n.x).fold(f32::INFINITY,f32::min);
            let top=p.nodes.iter().map(|n|n.y).fold(f32::INFINITY,f32::min);
            let right=p.nodes.iter().enumerate().map(|(i,n)|n.x+p.dimensions(i).0).fold(left+1.,f32::max);
            let bottom=p.nodes.iter().enumerate().map(|(i,n)|n.y+p.dimensions(i).1).fold(top+1.,f32::max);
            let viewport=self.canvas_scroll.bounds().size;
            if let Some(z)=crate::assistant_view::best_fit([f32::from(viewport.width),f32::from(viewport.height)],[right-left,bottom-top]) {
                if (z-self.zoom).abs()>0.0001 {
                    self.zoom=z;let shift=self.canvas_shift();self.canvas_padding=((left+shift[0]-12./z).max(0.),(top+shift[1]-12./z).max(0.));self.canvas_home_pending=true;
                    window.request_animation_frame();
                }
            }
        }
        let canvas_shift=self.canvas_shift();
        let zoom = self.zoom;
        let agent_pointer=self.agent_pointer;
        let agent_scene=self.agent_scene.clone();let source_lines=if self.overlay_view.is_some(){vec![]}else{agent_scene.display_lines()};let source_links=self.agent_source_links.clone();source_links.borrow_mut().clear();
        let highlight_objects=agent_scene.objects.clone();
        let preview=self.agent_wire.as_ref().filter(|wire|wire.from<p.nodes.len()&&wire.to<p.nodes.len()).map(|wire|wire_points(&p,wire).0);
        // Keep editing room in Edit mode. In Run mode the right edge
        // follows the patch, including labels outside their widget boxes.
        let [content_width,content_height]=crate::canvas_pan::extent(&p,self.content_bounded,self.edit_mode);
        let content_width=content_width.max(pictures.iter().map(|v|v.1+v.3+20.).fold(0.,f32::max));
        let content_height=content_height.max(pictures.iter().map(|v|v.2+v.4+20.).fold(0.,f32::max));
        // Keep home positioning usable even when the desktop viewport is wider
        // than the patch; otherwise layout clamps the requested pan back to 0.
        let viewport=self.canvas_scroll.bounds().size;
        if self.canvas_home_pending&&f32::from(viewport.width)>0.{self.canvas_scroll.set_offset(point(px(-self.canvas_padding.0*zoom),px(-self.canvas_padding.1*zoom)));self.canvas_home_pending=false;}
        let script_reserved=if self.script_overlay.opacity(web_time::Instant::now())>0.{24.+self.script_overlay.lines.len().min(3) as f32*18.}else{0.};
        let source_area_height=(self.uncovered_canvas_height()-script_reserved).max(0.);
        let source_key=format!("{}:{:?}:{}:{}:{}",agent_scene.file,agent_scene.objects.iter().map(|o|o.id).collect::<Vec<_>>(),source_lines.len(),f32::from(viewport.width),zoom);
        if source_lines.is_empty(){self.source_layout=Default::default();self.source_layout_key.clear();}
        else if self.source_layout_key!=source_key || self.source_layout.overlay {
            let off=self.canvas_scroll.offset();
            let rect=|x:f32,y:f32,w:f32,h:f32|[(x+canvas_shift[0])*zoom+f32::from(off.x),(y+canvas_shift[1])*zoom+f32::from(off.y),w*zoom,h*zoom];
            let mut objects:Vec<_>=p.nodes.iter().enumerate().map(|(i,n)|{let(w,h)=p.dimensions(i);rect(n.x,n.y,w,h)}).collect();
            for (_,n) in &gop_controls{objects.push(rect(n.x,n.y,n.width(),n.height()));}
            for n in p.nodes.iter().chain(gop_controls.iter().map(|(_,n)|n)){if let Some(w)=n.widget(){if !w.label.is_empty(){objects.push(rect(n.x+w.label_x,n.y+w.label_y-w.font_size/2.,w.label.chars().count() as f32*w.font_size*0.65,w.font_size*1.3));}}}
            let wires:Vec<_>=p.wires.iter().filter(|w|w.from<p.nodes.len()&&w.to<p.nodes.len()).map(|w|{let(a,b)=wire_points(&p,w);let a=rect(a.0,a.1,0.,0.);let b=rect(b.0,b.1,0.,0.);[[a[0],a[1]],[b[0],b[1]]]}).collect();
            let focus=self.agent_pointer.map(|(x,y,_)|rect(x,y,20.,20.)).or_else(||agent_scene.objects.first().map(|o|{let[x,y,w,h]=o.bounds;rect(x,y,w,h)})).unwrap_or([0.;4]);
            if let Some((x,y,_))=self.agent_pointer{objects.push(rect(x-5.,y-5.,26.,26.));}
            for (_,x,y,w,h,_) in &pictures{objects.push(rect(*x,*y,*w,*h));}
            let layout=crate::tour_layout::source_strip([0.,0.,f32::from(viewport.width),source_area_height],(24.+source_lines.len() as f32*16.).min(144.),focus,&objects,&wires);
            let changed=layout!=self.source_layout||self.source_layout_key!=source_key;
            self.source_layout=layout;self.source_layout_key=source_key;
            if changed{window.request_animation_frame();}
        }
        let source_layout=self.source_layout;
        let source_y=if source_layout.below{(source_area_height-source_layout.height).max(0.)}else{0.};
        let follow=self.agent_pointer.filter(|_|self.agent_follow.enabled).map(|p|(p.0,p.1)).or_else(||self.agent_reveal.filter(|p|p.2>web_time::Instant::now()).map(|p|(p.0,p.1)));
        if self.agent_pointer.is_none()&&follow.is_some(){window.request_animation_frame();}
        let content_width=content_width.max(follow.map(|p|p.0+20.+32./zoom).unwrap_or(0.));
        let content_height=content_height.max(follow.map(|p|p.1+20.+(32.+(f32::from(viewport.height)-self.uncovered_canvas_height()))/zoom).unwrap_or(0.));
        if let Some((x,y))=follow{let old=self.canvas_scroll.offset();let offset=crate::assistant_view::reveal_in([x+canvas_shift[0],y+canvas_shift[1]],zoom,self.tour_viewport(),[f32::from(old.x),f32::from(old.y)]);if offset!=[f32::from(old.x),f32::from(old.y)]{let smooth=std::array::from_fn::<_,2,_>(|i|if (offset[i]-[f32::from(old.x),f32::from(old.y)][i]).abs()<0.5{offset[i]}else{[f32::from(old.x),f32::from(old.y)][i]+(offset[i]-[f32::from(old.x),f32::from(old.y)][i])*0.25});self.canvas_scroll.set_offset(point(px(smooth[0]),px(smooth[1])));window.request_animation_frame();}}
        let tour_text=if self.overlay_view.is_some(){None}else{self.tour_comment.text(crate::speech::speaking(&self.speech_channel())).map(str::to_owned)};
        let comment_font=(12.*zoom).clamp(10.,20.);
        let conversation_visible=self.assistant_document.visible&&!self.workspace_overlay;
        let mut conversation_placement=None;
        let placement=if tour_text.is_some()||conversation_visible{
        let offset=self.canvas_scroll.offset();
        let screen=|x:f32,y:f32|[(x+canvas_shift[0])*zoom+f32::from(offset.x),(y+canvas_shift[1])*zoom+f32::from(offset.y)];
        let screen_rect=|x:f32,y:f32,w:f32,h:f32|{let q=screen(x,y);[q[0],q[1],w*zoom,h*zoom]};
        let mut obstacles:Vec<_>=p.nodes.iter().enumerate().map(|(i,n)|{let(w,h)=p.dimensions(i);screen_rect(n.x,n.y,w,h)}).collect();
        // Embedded GOP controls, labels, images and array frames also occupy space.
        for (_,n) in &gop_controls {obstacles.push(screen_rect(n.x,n.y,n.width(),n.height()));}
        for n in p.nodes.iter().chain(gop_controls.iter().map(|(_,n)|n)) {if let Some(w)=n.widget(){if !w.label.is_empty(){obstacles.push(screen_rect(n.x+w.label_x,n.y+w.label_y-w.font_size/2.,w.label.chars().count() as f32*w.font_size*0.65,w.font_size*1.3));}}}
        for (_,x,y,w,h,_) in &pictures {obstacles.push(screen_rect(*x,*y,*w,*h));}
        for (_,frame,_) in self.runtime_array_frames(){obstacles.push(screen_rect(frame.0,frame.1,frame.2,frame.3));}
        let mut wires:Vec<_>=p.wires.iter().filter(|w|w.from<p.nodes.len()&&w.to<p.nodes.len()).map(|w|{let(a,b)=wire_points(&p,w);[screen(a.0,a.1),screen(b.0,b.1)]}).collect();
        let pointer=self.agent_pointer.map(|(x,y,_)|screen_rect(x-5.,y-5.,26.,26.));
        if let Some(r)=pointer{obstacles.push(r);if let Some(from)=preview{if let Some((x,y,_))=self.agent_pointer{wires.push([screen(from.0,from.1),screen(x,y)]);}}}
        let reference=agent_scene.objects.iter().map(|o|{let[x,y,w,h]=o.bounds;screen_rect(x,y,w,h)}).reduce(|a,b|{let x=a[0].min(b[0]);let y=a[1].min(b[1]);[x,y,(a[0]+a[2]).max(b[0]+b[2])-x,(a[1]+a[3]).max(b[1]+b[3])-y]});
        let target=reference.or(pointer).unwrap_or([12.,12.,20.,20.]);
        let view=self.tour_viewport();
        let available=[8.,view[1]+8.,(view[2]-16.).max(0.),(view[3]-16.).max(0.)];
        let placement=tour_text.as_ref().filter(|_|!self.tour_band).and_then(|text|crate::tour_layout::place(text,comment_font,available,target,&obstacles,&wires,self.tour_placement));
        if let Some(p)=&placement{obstacles.push(p.rect);}
        if conversation_visible{
            conversation_placement=crate::tour_layout::largest_box(available,target,&obstacles,&wires,self.assistant_document.placement).and_then(|r|crate::assistant_document::bounded_placement(r,available,&self.assistant_document.rows,&self.assistant_document.status));
        }
        placement
        }else{None};
        if conversation_visible{
            self.assistant_document.placement=conversation_placement;
            self.assistant_document.separate_row=conversation_placement.is_none();
        }
        if tour_text.is_none(){self.tour_band=false;self.tour_placement=None;}
        else if let Some(p)=&placement{self.tour_placement=Some(p.rect);}
        else{self.tour_band=true;self.tour_placement=None;}
        let band_lines=tour_text.as_ref().filter(|_|self.tour_band).map(|text|crate::tour_layout::wrap(text,f32::from(viewport.width)-16.,comment_font));
        let content_width=content_width.max(f32::from(viewport.width)/zoom+self.canvas_padding.0);
        let content_height=content_height.max(f32::from(viewport.height)/zoom+self.canvas_padding.1);
        let script_opacity=self.script_overlay.opacity(web_time::Instant::now());
        let script_lines=self.script_overlay.lines.clone();
        if self.script_overlay.fading(web_time::Instant::now()){window.request_animation_frame();}
        let script_bottom=self.error_overlay_bounds.get().map(|r|r[3]+16.).unwrap_or(8.);
        let error_messages=self.error_overlay.messages.clone();
        let error_bounds=self.error_overlay_bounds.clone();let error_close=self.error_close_bounds.clone();
        if error_messages.is_empty(){error_bounds.set(None);error_close.set(None);}
        let conversation_view=if conversation_visible{Some(self.conversation_element(conversation_placement.unwrap_or([8.,8.,350.,260.]),window,cx))}else{None};
        let source_widget=if source_lines.is_empty(){None}else{Some(div().id("agent-source-lines").when(source_layout.overlay,|d|d.absolute().top(px(source_y)).left_0().right_0()).flex_shrink_0().min_w_0().h(px((24.+source_lines.len() as f32*16.).min(144.))).overflow_scroll().px_2().py_1().bg(rgba(0xfff8cc80)).font_family("JetBrains Mono").text_size(px(11.)).line_height(relative(1.4)).text_color(rgb(0x463c00))
            .child(format!("Pd source - {}",agent_scene.file))
            .children(source_lines.iter().enumerate().map(|(index,line)|{
                let number=line.line;let links=source_links.clone();
                div().id(("agent-source-row",index)).h_flex().gap_2().h(px(16.)).whitespace_nowrap()
                    .child(div().when(number.is_some(),|d|d.cursor_pointer().underline().text_color(rgb(0x2255bb)))
                        .on_prepaint(move|bounds,_,_|{if let Some(number)=number{links.borrow_mut().insert(number,[f32::from(bounds.origin.x),f32::from(bounds.origin.y),f32::from(bounds.size.width),f32::from(bounds.size.height)]);}})
                        .on_mouse_down(MouseButton::Left,move|_,_,cx|{if let Some(number)=number{cx.stop_propagation();cx.defer(move|cx|{let _=crate::control::execute("editor","source-line",&number.to_string(),cx);});}})
                        .child(number.map(|n|format!("L{n}")).unwrap_or_else(||if line.text.starts_with("Pending:"){ "Pending".into()}else{"GOP".into()})))
                    .child(line.text.clone())
            })))};
        let (source_above,source_below,source_overlay)=if source_layout.overlay{(None,None,source_widget)}else if source_layout.below{(None,source_widget,None)}else{(source_widget,None,None)};
        div().relative().v_flex().size_full().min_w_0().min_h_0().overflow_hidden()
        .when(self.document_tabs.len()>1&&!self.shared_toolbar,|d|d.child(div().id("pd-document-tabs").h_flex().flex_shrink_0().overflow_x_scroll().gap_1().border_b_1().border_color(cx.theme().border)
            .children(self.document_tabs.iter().map(|tab|{
                let id=tab.id;let active=id==self.document_tab_id;let name=if active{&self.document_name}else{&tab.name};let dirty=if active{self.dirty}else{tab.dirty};
                Button::new(("pd-document-tab",id)).small().label(format!("{name}{}",if dirty{" *"}else{""})).when(active,|b|b.font_bold()).on_click(cx.listener(move|editor,_,_,cx|{if let Err(error)=editor.select_document(id,cx){editor.logs.push(error);}cx.notify();}))
            })) ))
        .when(self.toolbar_visible&&!self.shared_toolbar,|view|view.child(self.document_toolbar(window,cx)))
        .when(self.show_find,|d|d.child(div().h_flex().gap_2().px_2().py_1()
            .on_key_down(cx.listener(|e,ev:&KeyDownEvent,w,cx|{if ev.keystroke.key=="enter"{e.find_next(w,cx);cx.stop_propagation();}else if ev.keystroke.key=="escape"{e.show_find=false;e.focus.focus(w,cx);cx.stop_propagation();cx.notify();}}))
            .child(Input::new(&self.find_input).w(px(230.)))
            .child(Button::new("find-next").label("Find next | Ctrl+G").small().on_click(cx.listener(|e,_,w,cx|e.find_next(w,cx))))))
        .child(div().relative().v_flex().flex_1().min_h_0().min_w_0()
        .when_some(source_above,|d,source|d.child(source))
        .child(div().id(SharedString::from(format!("pd-scroll-{}-{:?}",self.patch.ids.first().copied().unwrap_or(0),self.path))).on_prepaint(move|bounds,window,_|{
            #[cfg(not(target_family="wasm"))]
            {let origin=window.window_bounds().get_bounds().origin;let _=state_host.dispatch("canvas-state",&serde_json::json!({"id":state_scope,"active":window.is_window_active(),"visible":true,"editing":state_editing,"bounds":[f32::from(bounds.origin.x+origin.x),f32::from(bounds.origin.y+origin.y),f32::from(bounds.size.width),f32::from(bounds.size.height)]}).to_string());}
            #[cfg(target_family="wasm")]
            let _=(bounds,window,state_scope,state_editing,&state_host);
        }).track_scroll(&self.canvas_scroll).flex_1().min_h_0().min_w_0().bg(rgb(0xffffff))
        // Android moves the tracked offset directly. Never register a second
        // scroll handler that can continue moving the patch after release.
        .when(cfg!(target_os="android"),|d|d.overflow_hidden())
        .when(!cfg!(target_os="android"),|d|d.overflow_scroll()).child(div().id("pd-canvas").relative().w(px((content_width+canvas_shift[0])*zoom)).h(px((content_height+canvas_shift[1])*zoom)).min_w_full().min_h_full().flex_shrink_0().overflow_hidden().bg(rgb(0xffffff)).text_color(rgb(0x000000))
            .track_focus(&self.focus).key_context("PdCanvas")
            .on_mouse_down(MouseButton::Left,cx.listener(Self::canvas_mouse_down))
            .on_mouse_down(MouseButton::Right,cx.listener(Self::canvas_mouse_down))
            .on_mouse_move(cx.listener(|e,ev:&MouseMoveEvent,_,cx|e.canvas_mouse_move(ev,cx)))
            .on_mouse_up(MouseButton::Left,cx.listener(|e,ev:&MouseUpEvent,_,cx|e.canvas_mouse_up(ev,cx)))
            .on_mouse_up(MouseButton::Right,cx.listener(|e,ev:&MouseUpEvent,_,cx|e.canvas_mouse_up(ev,cx)))
            .on_mouse_up_out(MouseButton::Left,cx.listener(|e,ev:&MouseUpEvent,_,cx|e.canvas_mouse_up(ev,cx)))
            .on_mouse_up_out(MouseButton::Right,cx.listener(|e,ev:&MouseUpEvent,_,cx|e.canvas_mouse_up(ev,cx)))
            .on_scroll(cx.listener(|e,ev:&ScrollEvent,window,_|{e.agent_follow.suspend();e.agent_reveal=None;e.source_layout_key.clear();let delta=ev.delta.pixel_delta(window.line_height());e.canvas_pointer(3,ev.position,(f32::from(delta.x),f32::from(delta.y)));}))
            .on_key_down(cx.listener(Self::key_down))
            .child(div().absolute().left(px(canvas_shift[0]*zoom)).top(px(canvas_shift[1]*zoom)).w(px(content_width*zoom)).h(px(content_height*zoom))
            .child(canvas(move |b,_,_|{bounds.set(b);
                // The content moves during a drag. Use the scroll handle's
                // stationary viewport for hit testing every new contact.
                #[cfg(target_os="android")]
                if capture_active {
                    let v=touch_scroll.bounds();
                    *crate::CONTROL_REGIONS.lock().unwrap()=vec![[v.origin.x.into(),v.origin.y.into(),v.size.width.into(),v.size.height.into()]];
                }
                if capture_active && !cfg!(target_os="android"){*crate::CONTROL_REGIONS.lock().unwrap()=capture_rects.iter().map(|r|[f32::from(b.origin.x)+r.0*zoom,f32::from(b.origin.y)+r.1*zoom,r.2*zoom,r.3*zoom]).collect();}},move|b,_,window,_|{let origin=CanvasSpace{origin:b.origin,zoom};
                if let Some((a,c))=marquee {let(x,y)=(a.0.min(c.0),a.1.min(c.1));let(w,h)=((a.0-c.0).abs(),(a.1-c.1).abs());for(p,q)in [((x,y),(x+w,y)),((x+w,y),(x+w,y+h)),((x+w,y+h),(x,y+h)),((x,y+h),(x,y))]{line(window,origin,p,q,1.,0x0000ff);}}
                for(i,w)in paint_patch.wires.iter().enumerate(){let(a,c)=wire_points(&paint_patch,w);let signal=paint_patch.signal_outlet(w.from,w.outlet);line(window,origin,a,c,if signal{2.}else{1.},if selected_wire==Some(i){0x0000ff}else{0});}
                for(i,n)in paint_patch.nodes.iter().enumerate(){let(w,h)=paint_patch.dimensions(i);let value=paint_values.get(&paint_patch.ids[i].to_string()).copied().unwrap_or_else(||n.widget().map(|w|w.initial).unwrap_or(0.));
                    if paint_picture_indices.contains(&i){continue;}
                    if n.kind=="scalar"{paint_scalar(window,origin,&paint_patch,n);continue;}
                    let color=if paint_selected.contains(&i){0x0000ff}else{0};
                    if let Some(view)=paint_gops.get(&paint_patch.ids[i]).filter(|view|view.graph){
                        graph_border(window,origin,n.x,n.y,view.width,view.height,color);
                        for control in &view.controls {if let Some(mut child)=control.node.clone(){
                            child.x+=n.x;child.y+=n.y;
                            let value=paint_values.get(&control.id.to_string()).copied().unwrap_or_else(||child.widget().map(|w|w.initial).unwrap_or(0.));
                            if control.flags&2!=0{paint_array(window,origin,paint_arrays.get(&control.id).map(Vec::as_slice).unwrap_or(&[]),(control.range[0],control.range[1]),child.x,child.y,control.width,control.height,color,highlights.get(&control.id));}
                            else if let Some(widget)=child.widget(){if widget.name=="scope~"{paint_scope(window,origin,&child,&widget,paint_arrays.get(&control.id).map(Vec::as_slice).unwrap_or(&[]));continue;}let mut widget=widget;
                    let (color,value)=if let Some(mark)=highlights.get(&control.id){
                        widget.foreground=mark.color;
                        widget.background=mark.fill();
                        (mark.color,if widget.name=="bng"{1.}else{value})
                    }else{(color,value)};
                    paint_widget(window,origin,&child,&widget,value,paint_values.get(&format!("{}_peak",control.id)).copied().unwrap_or(-100.),paint_arrays.get(&control.id).map(Vec::as_slice),color);}
                            else if child.kind=="floatatom"||child.kind=="symbolatom"||child.kind=="msg"{
                                let (fill,border)=highlights.get(&control.id).map_or((0xffffff,color),|m|(m.fill(),m.color));
                                rect(window,origin,child.x,child.y,child.width(),child.height(),fill,border);
                            }
                        }}continue;
                    }

                    if let Some(child)=paint_patch.children.get(&i).filter(|p|p.graph_size().is_some()){paint_graph(window,origin,child,n.x,n.y,w,h,color,child.ids.iter().find_map(|id|highlights.get(id)));}
                    else if n.kind=="array" {let control=paint_runtime_nodes.get(&paint_patch.ids[i]);paint_array(window,origin,paint_arrays.get(&paint_patch.ids[i]).or_else(||paint_patch.data.get(&i)).map(Vec::as_slice).unwrap_or(&[]),control.map(|c|(c.range[0],c.range[1])).unwrap_or_else(||array_range(&paint_patch.extra)),n.x,n.y,control.map(|c|c.width).filter(|v|*v>0.).unwrap_or(w),control.map(|c|c.height).filter(|v|*v>0.).unwrap_or(h),color,highlights.get(&paint_patch.ids[i]));}
                    else if let Some(widget)=n.widget(){if widget.name=="scope~"{paint_scope(window,origin,n,&widget,paint_arrays.get(&paint_patch.ids[i]).map(Vec::as_slice).unwrap_or(&[]));continue;}let mut widget=widget;
                    let (color,value)=if let Some(mark)=highlights.get(&paint_patch.ids[i]){
                        widget.foreground=mark.color;
                        widget.background=mark.fill();
                        (mark.color,if widget.name=="bng"{1.}else{value})
                    }else{(color,value)};
                    paint_widget(window,origin,n,&widget,value,paint_values.get(&format!("{}_peak",paint_patch.ids[i])).copied().unwrap_or(-101.),paint_arrays.get(&paint_patch.ids[i]).map(Vec::as_slice),color);}
                    else if n.kind!="text" {
                        let color=if let Some(mark)=highlights.get(&paint_patch.ids[i]){
                            rect(window,origin,n.x,n.y,w,h,mark.fill(),mark.color);
                            mark.color
                        }else{color};
                        let points=if n.kind=="msg"{vec![(0.,0.),(w,0.),(w-5.,h/2.),(w,h),(0.,h),(0.,0.)]}else if n.kind=="floatatom"||n.kind=="symbolatom"{vec![(0.,0.),(w-5.,0.),(w,5.),(w,h),(0.,h),(0.,0.)]}else{vec![(0.,0.),(w,0.),(w,h),(0.,h),(0.,0.)]};for pair in points.windows(2){line(window,origin,(n.x+pair[0].0,n.y+pair[0].1),(n.x+pair[1].0,n.y+pair[1].1),1.,color);}}
                    let(ins,outs)=paint_patch.ports(i);if n.kind!="text"{for j in 0..ins{rect(window,origin,n.x+port_x(w,j,ins)-3.,n.y-1.,7.,3.,0xffffff,color);}for j in 0..outs{rect(window,origin,n.x+port_x(w,j,outs)-3.,n.y+h-2.,7.,3.,if paint_patch.signal_outlet(i,j){0}else{0xffffff},color);}}
                }
            }).absolute().size_full())
            .children(pictures.into_iter().map(|(_,x,y,w,h,image)|gpui_kit::img(image).absolute().left(px(x*zoom)).top(px(y*zoom)).w(px(w*zoom)).h(px(h*zoom))))
            .child(canvas(|_,_,_|{},move|bounds,_,window,_|{
                let origin=CanvasSpace{origin:bounds.origin,zoom};
                for object in &highlight_objects{let[x,y,w,h]=object.bounds;window.paint_quad(fill(Bounds::new(origin+point(px(x-3.),px(y-3.)),size(px((w+6.)*zoom),px((h+6.)*zoom))),rgba(0xffdf0048)));}
                if let Some(from)=preview{if let Some((x,y,_))=agent_pointer{line(window,origin,from,(x,y),2.,0xe5a000);}}
            }).absolute().size_full())
            .child(canvas(|_,_,_|{},move|bounds,_,window,_|{if let Some((x,y,pressed))=agent_pointer{crate::virtual_pointer::paint(window,f32::from(bounds.origin.x)+x*zoom,f32::from(bounds.origin.y)+y*zoom,pressed);}}).absolute().size_full())
            .children(p.nodes.iter().enumerate().filter(|(_,n)|n.kind!="declare").flat_map(|(i,n)|{
                if picture_indices.contains(&i)||n.kind=="scalar"{return Vec::<AnyElement>::new();}
                let mut labels:Vec<AnyElement>=vec![];if let Some(view)=label_gops.get(&p.ids[i]).filter(|view|view.graph){if !view.hide_text&&n.text.split_whitespace().next()!=Some("graph"){labels.push(div().absolute().whitespace_nowrap().left(px(n.x*zoom)).top(px((n.y-16.)*zoom)).font_family("JetBrains Mono").text_size(px(12.*zoom)).text_color(rgb(0)).child(n.text.clone()).into_any_element());}return labels;}let value=self.value(i);let widget=n.widget();
                if n.kind=="text"||matches!(n.kind.as_str(),"obj"|"msg")&&widget.is_none(){for (line,text) in p.comment_lines(i).into_iter().enumerate(){labels.push(div().absolute().whitespace_nowrap().left(px((n.x+if n.kind=="text"{2.}else{4.})*zoom)).top(px((n.y+if n.kind=="text"{0.}else{2.}+line as f32*15.)*zoom)).line_height(relative(1.)).font_family("JetBrains Mono").text_size(px(12.*zoom)).text_color(rgb(if narration_comments.contains(&p.ids[i]){crate::virtual_pointer::BLUE}else if selected.contains(&i){0x0000ff}else{0})).child(text).into_any_element());}return labels;}
                let content=if let Some(w)=&widget{if matches!(w.name.as_str(),"nbx"|"numbox~"){format!("{value}")}else{String::new()}}else if p.children.get(&i).and_then(Patch::graph_size).is_some(){p.children[&i].nodes.iter().find(|n|n.kind=="array").map(|n|n.text.split_whitespace().next().unwrap_or("").to_owned()).unwrap_or_default()}else if n.kind=="array"{n.text.split_whitespace().next().unwrap_or("").into()}else if n.kind=="floatatom"{format!("{value}")}else if n.kind=="symbolatom"{"symbol".into()}else{n.text.clone()};
                if !content.is_empty(){let graph=n.kind=="array"||p.children.get(&i).and_then(Patch::graph_size).is_some();labels.push(div().absolute().whitespace_nowrap().left(px((n.x+4.)*zoom)).top(px((n.y+if graph{-20.}else{2.})*zoom)).font_family("JetBrains Mono").text_size(px(widget.as_ref().map(|w|w.font_size).unwrap_or(12.)*zoom)).w(px((n.width()-4.).max(1.)*zoom)).overflow_hidden().text_color(rgb(if selected.contains(&i){0x0000ff}else{0})).child(content).into_any_element());}
                if let Some(w)=&widget{if w.name=="vu" && w.draw_scale {
                    for &(step,text) in crate::vu::SCALE {
                        labels.push(div().absolute().whitespace_nowrap().left(px((n.x+w.width+5.)*zoom)).top(px((n.y+w.height-step as f32*w.height/40.-5.)*zoom)).font_family("JetBrains Mono").text_size(px(9.*zoom)).text_color(rgb(w.label_color)).child(text).into_any_element());
                    }
                }}
                if let Some(w)=widget{if !w.label.is_empty(){labels.push(div().absolute().whitespace_nowrap().left(px((n.x+w.label_x)*zoom)).top(px((n.y+w.label_y-w.font_size/2.)*zoom)).line_height(relative(1.)).font_family(widget_font(w.font_style)).text_size(px(w.font_size*zoom)).text_color(rgb(w.label_color)).child(w.label).into_any_element());}}labels
            }))
            .children(gop_controls.into_iter().flat_map(|(id,node)|{
                let mut labels:Vec<AnyElement>=vec![];let widget=node.widget();
                let value=self.values.get(&id.to_string()).copied().unwrap_or_else(||widget.as_ref().map(|w|w.initial).unwrap_or(0.));
                if node.kind=="text"{let control=self.gops.values().flat_map(|v|v.controls.iter()).find(|c|c.id==id).or_else(||self.runtime_nodes.get(&id));let text=control.and_then(|c|Patch::parse(&format!("#N canvas 0 0 100 100 12;{}",c.source)).ok()).map(|p|p.comment_lines(0)).unwrap_or_else(||vec![node.text.clone()]);for(line,text)in text.into_iter().enumerate(){labels.push(div().absolute().whitespace_nowrap().left(px((node.x+2.)*zoom)).top(px((node.y+line as f32*15.)*zoom)).line_height(relative(1.)).font_family("JetBrains Mono").text_size(px(12.*zoom)).text_color(rgb(0)).child(text).into_any_element());}return labels;}
                let content=if widget.as_ref().is_some_and(|w|w.name=="popmenu"){self.gops.values().flat_map(|v|v.controls.iter()).chain(self.runtime_nodes.values()).find(|c|c.id==id).and_then(|c|c.choices.get(value.max(0.)as usize)).cloned().unwrap_or_default()}else if node.kind=="floatatom"||widget.as_ref().is_some_and(|w|matches!(w.name.as_str(),"nbx"|"numbox~")){format!("{value}")}else if node.kind=="text"{node.text.clone()}else{String::new()};
                if !content.is_empty(){labels.push(div().absolute().whitespace_nowrap().left(px((node.x+3.)*zoom)).top(px((node.y+1.)*zoom)).line_height(relative(1.)).font_family("JetBrains Mono").text_size(px(widget.as_ref().map(|w|w.font_size).unwrap_or(12.)*zoom)).w(px((node.width()-3.).max(1.)*zoom)).overflow_hidden().text_color(rgb(0)).child(content).into_any_element());}
                if let Some(w)=&widget{if w.name=="vu"&&w.draw_scale{for &(step,text)in crate::vu::SCALE{labels.push(div().absolute().whitespace_nowrap().left(px((node.x+w.width+5.)*zoom)).top(px((node.y+w.height-step as f32*w.height/40.-5.)*zoom)).font_family("JetBrains Mono").text_size(px(9.*zoom)).text_color(rgb(w.label_color)).child(text).into_any_element());}}}
                if let Some(w)=widget{if !w.label.is_empty(){labels.push(div().absolute().whitespace_nowrap().left(px((node.x+w.label_x)*zoom)).top(px((node.y+w.label_y-w.font_size/2.-1.)*zoom)).line_height(relative(1.)).font_family(widget_font(w.font_style)).text_size(px(w.font_size*zoom)).text_color(rgb(w.label_color)).child(w.label).into_any_element());}}labels
            })))))
        .when_some(placement,|d,p|d.child(div().id("tour-transient-comment").absolute().left(px(p.rect[0])).top(px(p.rect[1]+if !source_layout.overlay&&!source_layout.below{source_layout.height}else{0.})).w(px(p.rect[2])).h(px(p.rect[3])).p(px(6.)).overflow_hidden().bg(rgba(0xffffffb8)).font_family("JetBrains Mono").text_size(px(comment_font)).line_height(px(comment_font*1.3)).text_color(rgb(crate::virtual_pointer::BLUE)).children(p.lines.into_iter().map(|line|div().whitespace_nowrap().child(line)))))
        .when_some(band_lines,|d,lines|d.child(div().id("tour-comment-row").flex_shrink_0().h(px((lines.len() as f32*comment_font*1.3+12.).min(100.))).overflow_y_scroll().p(px(6.)).bg(rgb(0xffffff)).font_family("JetBrains Mono").text_size(px(comment_font)).line_height(px(comment_font*1.3)).text_color(rgb(crate::virtual_pointer::BLUE)).children(lines.into_iter().map(|line|div().whitespace_nowrap().child(line)))))
        .when_some(conversation_view,|d,conversation|d.child(conversation))
        .when_some(source_below,|d,source|d.child(source))
        .when_some(source_overlay,|d,source|d.child(source))
        )
        .when(script_opacity>0.,|d|d.child(div().id("javascript-output-overlay").absolute().left_2().right_2().bottom(px(script_bottom)).p_2().rounded_md().border_1().border_color(rgba(0x88888888)).bg(rgba(0x555555b8)).text_color(rgb(0xffffff)).opacity(script_opacity).shadow_md().overflow_hidden()
            .on_mouse_down(MouseButton::Left,|_,_,cx|cx.stop_propagation())
            .child(div().h_flex().items_start().gap_2()
                .child(div().v_flex().flex_1().min_w_0().children(script_lines.into_iter().map(|line|div().min_w_0().h(px(18.)).font_family("JetBrains Mono").text_size(px(12.)).line_height(px(18.)).whitespace_nowrap().text_ellipsis().child(line))))
                .child(Button::new("dismiss-javascript-output").label("Dismiss").small().on_click(cx.listener(|editor,_,_,cx|{editor.script_overlay.dismiss();editor.script_overlay_task=None;cx.notify();}))))))
        .when(!error_messages.is_empty(),|d|d.child(div().id("pd-error-overlay").absolute().left_2().right_2().bottom_2().p_2().rounded_md().border_1().border_color(rgb(0xe8a5a5)).bg(rgba(0xfff0f099)).text_color(rgb(0x8b1515)).text_size(px(12.)).shadow_md()
            .on_prepaint(move|bounds,window,_|{let rect=Some([f32::from(bounds.origin.x),f32::from(bounds.origin.y),f32::from(bounds.size.width),f32::from(bounds.size.height)]);if error_bounds.get()!=rect{error_bounds.set(rect);window.request_animation_frame();}})
            .on_mouse_down(MouseButton::Left,|_,_,cx|cx.stop_propagation())
            .child(div().h_flex().items_start().gap_2()
                .child(div().id("pd-error-details").v_flex().flex_1().min_w_0().max_h(px(96.)).overflow_y_scroll()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Pd console"))
                    .children(error_messages.iter().map(|(text,count)|div().font_family("JetBrains Mono").child(if *count>1{format!("{text} (x{count})")}else{text.clone()}))))
                .child(div().flex_shrink_0().on_prepaint(move|bounds,_,_|error_close.set(Some([f32::from(bounds.origin.x),f32::from(bounds.origin.y),f32::from(bounds.size.width),f32::from(bounds.size.height)])))
                    .child(Button::new("copy-pd-error").label("Copy").small().on_click(cx.listener(|editor,_,_,cx|{
                        let text=editor.error_overlay.messages.iter().map(|(text,count)|if *count>1{format!("{text} (x{count})")}else{text.clone()}).collect::<Vec<_>>().join("\n");
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    })))
                    .child(Button::new("dismiss-pd-error").label("Dismiss").small().on_click(cx.listener(|e,_,_,cx|{e.error_overlay.clear();e.error_overlay_bounds.set(None);e.error_close_bounds.set(None);cx.notify();})))))))
    }
}
fn port_x(width: f32, i: usize, count: usize) -> f32 {
    3. + i.min(count.saturating_sub(1)) as f32 * (width - 7.) / (count.max(2) - 1) as f32
}
fn nearest_port(x: f32, w: f32, count: usize) -> usize {
    ((x - 3.) / (w - 7.).max(1.) * (count.saturating_sub(1)) as f32)
        .round()
        .clamp(0., count.saturating_sub(1) as f32) as usize
}
fn wire_points(p: &Patch, w: &Wire) -> ((f32, f32), (f32, f32)) {
    let a = &p.nodes[w.from];
    let b = &p.nodes[w.to];
    let (aw, ah) = p.dimensions(w.from);
    let (bw, _) = p.dimensions(w.to);
    (
        (a.x + port_x(aw, w.outlet, p.ports(w.from).1), a.y + ah),
        (b.x + port_x(bw, w.inlet, p.ports(w.to).0), b.y),
    )
}
fn line_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(0.001)).clamp(0., 1.);
    ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt()
}
#[derive(Clone, Copy)]
struct CanvasSpace {
    origin: Point<Pixels>,
    zoom: f32,
}
impl std::ops::Add<Point<Pixels>> for CanvasSpace {
    type Output = Point<Pixels>;
    fn add(self, p: Point<Pixels>) -> Self::Output {
        self.origin
            + point(
                px(f32::from(p.x) * self.zoom),
                px(f32::from(p.y) * self.zoom),
            )
    }
}
fn line(
    window: &mut Window,
    origin: CanvasSpace,
    a: (f32, f32),
    b: (f32, f32),
    width: f32,
    color: u32,
) {
    let mut p = PathBuilder::stroke(px(width * origin.zoom));
    p.move_to(origin + point(px(a.0), px(a.1)));
    p.line_to(origin + point(px(b.0), px(b.1)));
    if let Ok(p) = p.build() {
        window.paint_path(p, rgb(color));
    }
}
fn rect(
    window: &mut Window,
    o: CanvasSpace,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    background: u32,
    border: u32,
) {
    window.paint_quad(fill(
        Bounds::new(
            o + point(px(x), px(y)),
            size(px(w * o.zoom), px(h * o.zoom)),
        ),
        rgb(background),
    ));
    for (a, b) in [
        ((x, y), (x + w, y)),
        ((x + w, y), (x + w, y + h)),
        ((x + w, y + h), (x, y + h)),
        ((x, y + h), (x, y)),
    ] {
        line(window, o, a, b, 1., border);
    }
}
fn graph_border(window:&mut Window,o:CanvasSpace,x:f32,y:f32,w:f32,h:f32,color:u32){
    for(a,b)in [((x,y),(x+w,y)),((x+w,y),(x+w,y+h)),((x+w,y+h),(x,y+h)),((x,y+h),(x,y))]{line(window,o,a,b,1.,color);}
}
fn widget_font(style:u8)->&'static str{match style{1=>"Arial",2=>"Times New Roman",_=>"JetBrains Mono"}}
pub(crate) fn array_range(extra: &[String]) -> (f32, f32) {
    extra
        .iter()
        .find(|s| s.starts_with("#X coords "))
        .map(|s| {
            let a: Vec<_> = s.split_whitespace().collect();
            (
                a.get(3).and_then(|s| s.parse().ok()).unwrap_or(1.),
                a.get(5).and_then(|s| s.parse().ok()).unwrap_or(-1.),
            )
        })
        .unwrap_or((1., -1.))
}
fn paint_scope(window:&mut Window,o:CanvasSpace,node:&Node,w:&crate::model::Widget,data:&[f32]){
    rect(window,o,node.x,node.y,w.width,w.height,w.background,0x606060);
    let count=data.len().saturating_sub(1)/2;
    if count<2{return;}
    let mode=data[0] as u8;
    let span=(w.high-w.low).abs().max(0.000001);
    let amplitude=|v:f32|((v-w.low)/span).clamp(0.,1.);
    let mut previous=None;
    for i in 0..count {
        let t=i as f32/(count-1)as f32;
        let a=data[i*2+1];let b=data[i*2+2];
        if !a.is_finite()||!b.is_finite(){previous=None;continue;}
        let (x,y)=match mode {
            3=>(amplitude(a),1.-amplitude(b)),
            2=>(1.-amplitude(b),t),
            _=>(t,1.-amplitude(a)),
        };
        let p=(node.x+x*w.width,node.y+y*w.height);
        if let Some(old)=previous{line(window,o,old,p,1.,w.foreground);}
        previous=Some(p);
    }
}
fn paint_array(
    window: &mut Window,
    o: CanvasSpace,
    data: &[f32],
    range: (f32, f32),
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: u32,
    mark: Option<&crate::audience::Mark>,
) {
    let (fill,color)=mark.map_or((0xffffff,color),|m|(m.fill(),m.color));
    rect(window, o, x, y, w, h, fill, color);
    let step = (data.len() / (w as usize).max(1)).max(1);
    let mut previous = None;
    for i in (0..data.len()).step_by(step) {
        let p = (
            x + i as f32 / (data.len().saturating_sub(1)).max(1) as f32 * w,
            y + ((data[i] - range.0) / (range.1 - range.0)).clamp(0., 1.) * h,
        );
        if let Some(a) = previous {
            line(window, o, a, p, 1., 0);
        }
        previous = Some(p);
    }
}
fn paint_graph(
    window: &mut Window,
    o: CanvasSpace,
    p: &Patch,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: u32,
    mark: Option<&crate::audience::Mark>,
) {
    if let Some((i, _)) = p.nodes.iter().enumerate().find(|(_, n)| n.kind == "array") {
        paint_array(
            window,
            o,
            p.data.get(&i).map(Vec::as_slice).unwrap_or(&[]),
            array_range(&p.extra),
            x,
            y,
            w,
            h,
            color,
            mark,
        );
    } else {
        graph_border(window, o, x, y, w, h, color);
    }
}
fn keyboard_velocity(w:&crate::model::Widget,note:f32,y:f32)->f32{
    let black_key=matches!(note as i32%12,1|3|6|8|10);
    (y/(w.height*if black_key{2./3.}else{1.})*127.).clamp(1.,127.).floor()
}
fn keyboard_note(w:&crate::model::Widget,x:f32,y:f32)->f32{
    let key_width=w.width/(w.count as f32/12.*7.);
    if y<w.height*0.6{for octave in 0..w.count/12{for(position,note)in [(1.,1),(2.,3),(4.,6),(5.,8),(6.,10)]{let center=(octave as f32*7.+position)*key_width;if (x-center).abs()<key_width*0.3{return w.low+(octave*12+note)as f32;}}}}
    let key=(x/key_width).floor().clamp(0.,w.count as f32/12.*7.-1.)as usize;
    w.low+(key/7*12+[0,2,4,5,7,9,11][key%7])as f32
}
fn paint_scalar(window:&mut Window,o:CanvasSpace,patch:&Patch,scalar:&Node){
    // Part 1 uses a static filledpolygon. Preserve all other scalar data even
    // when a more advanced drawing instruction is not rendered yet.
    for node in &patch.nodes{let a=crate::model::atoms(&node.text);if node.kind!="obj"||a.first().is_none_or(|s|s!="filledpolygon")||a.len()<10{continue;}
        let color=a[1].parse::<u32>().unwrap_or(0);let rgb_color=((color/100%10).min(9)*255/9<<16)|((color/10%10).min(9)*255/9<<8)|((color%10).min(9)*255/9);
        let points=a[4..].chunks_exact(2).filter_map(|p|Some((p[0].parse::<f32>().ok()?+scalar.x,p[1].parse::<f32>().ok()?+scalar.y))).collect::<Vec<_>>();
        if points.len()<3{continue;}let mut path=PathBuilder::fill();path.move_to(o+point(px(points[0].0),px(points[0].1)));for p in &points[1..]{path.line_to(o+point(px(p.0),px(p.1)));}path.close();if let Ok(path)=path.build(){window.paint_path(path,rgb(rgb_color));}
    }
}
fn keyboard_color(note:usize,is_black:bool,notes:Option<&[f32]>,pressed:f32)->u32{
    let active=notes.and_then(|v|v.get(note)).is_some_and(|v|*v!=0.)||note as f32==pressed;
    if active{if is_black{0xff0000}else{0xc40000}}else if is_black{0}else if note==60{0x7adeff}else{0xffffff}
}
fn paint_widget(
    window: &mut Window,
    o: CanvasSpace,
    n: &Node,
    w: &crate::model::Widget,
    value: f32,
    peak: f32,
    notes: Option<&[f32]>,
    border: u32,
) {
    let (x, y, width, height) = (n.x, n.y, w.width, w.height);
    rect(window, o, x, y, width, height, w.background, if w.name=="cnv" && border!=0x0000ff {w.background}else{border});
    match w.name.as_str() {
        "knob"=>{
            let center=(x+width/2.,y+height/2.);let radius=width/2.-2.;let mut circle=PathBuilder::stroke(px(o.zoom));for i in 0..=48{let a=i as f32/48.*std::f32::consts::TAU;let p=o+point(px(center.0+a.cos()*radius),px(center.1+a.sin()*radius));if i==0{circle.move_to(p)}else{circle.line_to(p)}}if let Ok(path)=circle.build(){window.paint_path(path,rgb(w.foreground));}let angle=(135.+w.fraction(value).clamp(0.,1.)*270.).to_radians();line(window,o,center,(center.0+angle.cos()*radius*0.8,center.1+angle.sin()*radius*0.8),2.,w.foreground);
        }
        "circle"=>{
            let state=notes.unwrap_or(&[0.5,0.5,1.,1.]);let fg=state.get(5).copied().map(|v|v as u32).unwrap_or(w.foreground);
            if let Some(bg)=state.get(4){rect(window,o,x,y,width,height,*bg as u32,border);}
            let center=(x+width/2.,y+height/2.);let radius=width/2.-1.;
            let ring=|radius:f32,filled:bool|{let mut path=if filled{PathBuilder::fill()}else{PathBuilder::stroke(px(o.zoom))};for i in 0..=72{let angle=i as f32/72.*std::f32::consts::TAU;let p=o+point(px(center.0+angle.cos()*radius),px(center.1+angle.sin()*radius));if i==0{path.move_to(p)}else{path.line_to(p)}}path.close();path.build().ok()};
            if let Some(path)=ring(radius,true){window.paint_path(path,rgb(state.get(7).copied().unwrap_or(w.background as f32)as u32));}
            if let Some(path)=ring(radius,false){window.paint_path(path,rgb(fg));}
            if state.get(3).copied().unwrap_or(1.)!=0.{line(window,o,(center.0-radius,center.1),(center.0+radius,center.1),1.,fg);line(window,o,(center.0,center.1-radius),(center.0,center.1+radius),1.,fg);}
            let dx=(state.first().copied().unwrap_or(0.5)*2.-1.)*radius;let dy=(1.-state.get(1).copied().unwrap_or(0.5)*2.)*radius;let position=(center.0+dx,center.1+dy);
            match state.get(6).copied().unwrap_or(1.)as u8{
                1=>{let hx=(radius*radius-dy*dy).max(0.).sqrt();let hy=(radius*radius-dx*dx).max(0.).sqrt();line(window,o,(center.0-hx,position.1),(center.0+hx,position.1),1.,fg);line(window,o,(position.0,center.1-hy),(position.0,center.1+hy),1.,fg);}
                2=>{line(window,o,center,position,1.,fg);if let Some(path)=ring(dx.hypot(dy),false){window.paint_path(path,rgb(fg));}}
                _=>{}
            }
            rect(window,o,position.0-3.,position.1-3.,6.,6.,fg,fg);
        }
        "slider2d"=>{
            let coords=notes.unwrap_or(&[0.,0.,1.,0.]);let fg=coords.get(5).copied().map(|v|v as u32).unwrap_or(w.foreground);if let Some(bg)=coords.get(4){rect(window,o,x,y,width,height,*bg as u32,border);}let sx=x+coords.first().copied().unwrap_or(0.).clamp(0.,1.)*width;let sy=y+(1.-coords.get(1).copied().unwrap_or(0.).clamp(0.,1.))*height;
            if coords.get(3).copied().unwrap_or(0.)!=0.{line(window,o,(x+width/2.,y),(x+width/2.,y+height),1.,fg);line(window,o,(x,y+height/2.),(x+width,y+height/2.),1.,fg);}
            if coords.get(2).copied().unwrap_or(1.)!=0.{line(window,o,(sx,y),(sx,y+height),1.,fg);line(window,o,(x,sy),(x+width,sy),1.,fg);}
            rect(window,o,(sx-3.).clamp(x,x+width-6.),(sy-3.).clamp(y,y+height-6.),6.,6.,fg,fg);
        }
        "pad"=>{}
        "button"=>{if value!=0.{rect(window,o,x+2.,y+2.,width-4.,height-4.,w.foreground,border);}}
        "keyboard"=>{
            let key_width=width/(w.count as f32/12.*7.);
            for key in 0..w.count/12*7{let note=w.low+(key/7*12+[0,2,4,5,7,9,11][key%7])as f32;rect(window,o,x+key as f32*key_width,y,key_width,height,keyboard_color(note as usize,false,notes,value),border);}
            for octave in 0..w.count/12{for(position,note)in [(1.,1),(2.,3),(4.,6),(5.,8),(6.,10)]{let note=w.low+(octave*12+note)as f32;rect(window,o,x+(octave as f32*7.+position-0.3)*key_width,y,key_width*0.6,height*0.6,keyboard_color(note as usize,true,notes,value),border);}}
        }
        "bng" => {
            let mut p = if value != 0. {
                PathBuilder::fill()
            } else {
                PathBuilder::stroke(px(o.zoom))
            };
            for i in 0..=32 {
                let t = i as f32 / 32. * std::f32::consts::TAU;
                let a = o + point(
                    px(x + width / 2. + t.cos() * (width / 2. - 1.)),
                    px(y + height / 2. + t.sin() * (height / 2. - 1.)),
                );
                if i == 0 { p.move_to(a) } else { p.line_to(a) }
            }
            if let Ok(p) = p.build() {
                window.paint_path(p, rgb(w.foreground));
            }
        }
        "tgl" => {
            if value != 0. {
                line(
                    window,
                    o,
                    (x + 3., y + 3.),
                    (x + width - 3., y + height - 3.),
                    2.,
                    w.foreground,
                );
                line(
                    window,
                    o,
                    (x + 3., y + height - 3.),
                    (x + width - 3., y + 3.),
                    2.,
                    w.foreground,
                );
            }
        }
        "hsl" => {
            let pos = x + w.fraction(value).clamp(0., 1.) * (width - 3.);
            line(
                window,
                o,
                (pos + 1., y + 1.),
                (pos + 1., y + height - 1.),
                3.,
                w.foreground,
            );
        }
        "vsl" => {
            let pos = y + (1. - w.fraction(value).clamp(0., 1.)) * (height - 3.);
            line(
                window,
                o,
                (x + 1., pos + 1.),
                (x + width - 1., pos + 1.),
                3.,
                w.foreground,
            );
        }
        "hradio" | "vradio" => {
            for i in 0..w.count {
                let horizontal = w.name == "hradio";
                let cell = if horizontal {
                    width / w.count as f32
                } else {
                    height / w.count as f32
                };
                let cx = x + if horizontal { i as f32 * cell } else { 0. };
                let cy = y + if horizontal { 0. } else { i as f32 * cell };
                rect(window, o, cx, cy, cell, cell, w.background, border);
                if value.round() as usize == i {
                    rect(
                        window,
                        o,
                        cx + 4.,
                        cy + 4.,
                        cell - 8.,
                        cell - 8.,
                        w.foreground,
                        w.foreground,
                    );
                }
            }
        }
        "vu" => {
            let lit = crate::vu::step(value);
            let peak = crate::vu::step(peak);
            let cell = height / 40.;
            // Pd's RMS bar occupies the middle half; the peak spans its width.
            for i in 1..=40 {
                if i <= lit {
                    let c = crate::vu::color(i);
                    rect(
                        window,
                        o,
                        x + width * 0.25,
                        y + height - i as f32 * cell,
                        width * 0.5,
                        (cell - 1.).max(0.5),
                        c,
                        c,
                    );
                }
            }
            if peak > 0 {
                let c = crate::vu::color(peak);
                rect(
                    window,
                    o,
                    x + 1.,
                    y + height - peak as f32 * cell,
                    width - 2.,
                    (cell - 0.5).max(1.),
                    c,
                    c,
                );
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod canvas_tests {
    #[cfg(not(target_family="wasm"))]
    #[gpui_kit::test]
    fn first_control_loads_runtime_before_delivering_play_and_stop(cx:&mut gpui_kit::TestAppContext){
        use gpui_kit::{AppContext,Context};use std::{rc::Rc,cell::{RefCell,Cell}};
        struct Host{engine:Rc<RefCell<pd_runtime::native::Engine>>,starts:Rc<Cell<usize>>}
        impl crate::EditorHost for Host{fn dispatch(&self,command:&str,argument:&str)->Result<(),String>{match command{
            "start"=>{let doc=serde_json::from_str(argument).unwrap();self.engine.borrow_mut().editor_sync(doc,&std::env::temp_dir())?;self.engine.borrow_mut().set_dsp(true)?;self.starts.set(self.starts.get()+1);},
            "sync"=>self.engine.borrow_mut().editor_sync(serde_json::from_str(argument).unwrap(),&std::env::temp_dir())?,
            "message"=>{let v:serde_json::Value=serde_json::from_str(argument).unwrap();self.engine.borrow_mut().message(v["receiver"].as_str().unwrap(),v["selector"].as_str().unwrap(),v["values"].as_array().unwrap())?;},_=>{}}
            Ok(())}}
        cx.update(gpui_kit::init);let engine=Rc::new(RefCell::new(pd_runtime::native::Engine::new(48000).unwrap()));let starts=Rc::new(Cell::new(0));let host=Rc::new(Host{engine:engine.clone(),starts:starts.clone()});let mut entity=None;
        let handle=cx.add_window(|window,cx:&mut Context<gpui_kit::base::Root>|{let editor=cx.new(|cx|{let mut e=super::Editor::with_host(host,window,cx);e.auto_start=false;e});entity=Some(editor.clone());gpui_kit::base::Root::new(editor,window,cx)});let editor=entity.unwrap();
        cx.update_window(handle.into(),|_,_,cx|editor.update(cx,|e,cx|{
            e.command("load","#N canvas 0 0 400 300 12;#X obj 20 20 tgl 24 0 empty empty Play;#X obj 20 80 osc~ 220;#X obj 20 120 *~ 0;#X obj 20 160 dac~;#X connect 0 0 2 1;#X connect 1 0 2 0;#X connect 2 0 3 0;#X connect 2 0 3 1;",cx).unwrap();
            let id=e.patch.ids[0];e.command("interact",&serde_json::json!({"id":id,"action":"value","value":1}).to_string(),cx).unwrap();assert!(e.logs.is_empty(),"{:?}",e.logs);
        })).unwrap();
        let energy=(0..4096).map(|_|engine.borrow_mut().next_stereo()[0].powi(2)).sum::<f32>();assert!(energy>1.);assert_eq!(starts.get(),1);
        cx.update_window(handle.into(),|_,_,cx|editor.update(cx,|e,cx|{let id=e.patch.ids[0];e.command("interact",&serde_json::json!({"id":id,"action":"value","value":0}).to_string(),cx).unwrap();assert!(e.logs.is_empty());})).unwrap();
        for _ in 0..128{engine.borrow_mut().next_stereo();}let energy=(0..4096).map(|_|engine.borrow_mut().next_stereo()[0].powi(2)).sum::<f32>();assert!(energy<1e-8);assert_eq!(starts.get(),1);
    }
    #[gpui_kit::test]
    fn overlay_canvas_hides_tour_chrome_and_restores_full_document_view(cx:&mut gpui_kit::TestAppContext){
        use gpui_kit::{AppContext,Context};
        struct Host;impl crate::EditorHost for Host{fn dispatch(&self,_:&str,_:&str)->Result<(),String>{Ok(())}}
        cx.update(gpui_kit::init);let mut entity=None;
        let handle=cx.add_window(|window,cx:&mut Context<gpui_kit::base::Root>|{
            let editor=cx.new(|cx|{let mut e=super::Editor::with_host(std::rc::Rc::new(Host),window,cx);e.auto_start=false;e});entity=Some(editor.clone());gpui_kit::base::Root::new(editor,window,cx)
        });let editor=entity.unwrap();
        cx.update_window(handle.into(),|_,_,cx|editor.update(cx,|e,cx|{
            e.command("load","#N canvas 0 0 900 650 12;#X text 20 0 A very long heading;#X obj 20 90 tgl 24 0 empty empty Play;",cx).unwrap();
            e.command("agent-reference",r#"{"objects":[1]}"#,cx).unwrap();assert!(!e.agent_scene.display_lines().is_empty());
            e.tour_comment.thinking=true;e.zoom=2.5;e.fit_restore=Some(super::CanvasViewState{zoom:1.,offset:Default::default(),padding:(0.,0.),auto_home:true});
            e.set_overlay_view(true);assert_eq!(e.zoom,1.);assert!(e.fit_restore.is_none());assert!(e.canvas_padding.1>0.);assert_eq!(e.source_layout.height,0.);
            let state:serde_json::Value=serde_json::from_str(&e.command("tour-comment","",cx).unwrap()).unwrap();assert!(state["visible"].is_null());
        })).unwrap();
        cx.update_window(handle.into(),|_,window,cx|{window.draw(cx).clear(cx);}).unwrap();
        cx.update_window(handle.into(),|_,_,cx|editor.update(cx,|e,cx|{
            assert_eq!(e.source_layout.height,0.);assert!(e.tour_placement.is_none());assert!(!e.agent_scene.display_lines().is_empty());
            e.set_overlay_view(false);assert_eq!(e.zoom,2.5);assert!(e.fit_restore.is_some());assert!(e.tour_comment.thinking);
            let state:serde_json::Value=serde_json::from_str(&e.command("tour-comment","",cx).unwrap()).unwrap();assert!(!state["visible"].is_null());
        })).unwrap();
    }
    #[test]
    fn keyboard_black_keys_and_note_range_follow_else_arguments(){
        let patch=crate::model::Patch::parse("#N canvas 0 0 500 300 12;#X obj 0 0 else/keyboard 17 80 2 3 0 0 empty empty;").unwrap();
        let widget=patch.nodes[0].widget().unwrap();
        assert_eq!((widget.width,widget.height,widget.low,widget.high),(238.,80.,48.,71.));
        assert_eq!(super::keyboard_note(&widget,17.,20.),49.);
        assert_eq!(super::keyboard_note(&widget,17.,70.),50.);
        assert_eq!(super::keyboard_note(&widget,237.,70.),71.);
    }
    #[test]
    fn keyboard_colors_follow_polyphonic_feedback_and_upstream_middle_c(){
        let mut notes=vec![0.;128];notes[60]=1.;notes[61]=1.;notes[67]=1.;
        assert_eq!(super::keyboard_color(60,false,Some(&notes),-1.),0xc40000);
        assert_eq!(super::keyboard_color(61,true,Some(&notes),-1.),0xff0000);
        assert_eq!(super::keyboard_color(67,false,Some(&notes),-1.),0xc40000);
        notes[60]=0.;assert_eq!(super::keyboard_color(60,false,Some(&notes),-1.),0x7adeff);
        assert_eq!(super::keyboard_color(62,false,Some(&notes),-1.),0xffffff);
    }
    #[test]
    fn wire_ports_stay_inside_object_bounds() {
        for count in [0,1,2,16] {
            for index in 0..20 {
                let x=super::port_x(120.,index,count);
                assert!((0. ..=120.).contains(&x));
            }
        }
        assert_eq!(super::port_x(120.,15,16),116.);
    }
}

impl Drop for Editor{fn drop(&mut self){crate::speech::forget_document(&self.speech_identity);}}

#[path = "shared_pd.rs"]
mod shared_pd;
pub use shared_pd::SessionDocument;
