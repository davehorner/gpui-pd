//! Moving the overlay must not rebuild the patch panes or the conversation markdown.
use gpui_kit::{prelude::*,*};
use gpui_kit::component::{button::{Button,ButtonVariants},Sizable,StyledExt};
use gpui_kit::base::ElementExt;
use std::{cell::Cell,rc::Rc};
#[derive(Clone,PartialEq)]
pub(crate) struct Content{pub chat:Entity<crate::Editor>,pub controls:Option<Entity<crate::Editor>>,pub chat_size:[f32;2],pub controls_size:[f32;2],pub horizontal:bool,pub revision:u64}
struct Body{content:Content,detached:Rc<Cell<bool>>}
impl Render for Body{
 fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
  let mut content=self.content.clone();
  if self.detached.get(){
   let width=f32::from(window.viewport_size().width).max(1.);let height=(f32::from(window.viewport_size().height)-28.).max(1.);
   content.horizontal=content.controls.is_some()&&width>=480.;
   let controls_w=if content.horizontal{(width*0.43).min(420.)}else{width};
   let controls_h=if content.horizontal{height}else{(height*0.35).clamp(80.,300.).min(height*0.5)};
   content.controls_size=[controls_w,controls_h];content.chat_size=[if content.horizontal{(width-controls_w-8.).max(1.)}else{width},if content.controls.is_some()&&!content.horizontal{(height-controls_h-8.).max(1.)}else{height}];
  }
  let c=&content;let conversation=c.chat.update(cx,|e,cx|e.conversation_element([0.,0.,c.chat_size[0],c.chat_size[1]],window,cx));
  div().size_full().min_w_0().min_h_0().flex().when(!c.horizontal,|d|d.flex_col()).items_start().gap_2()
   .child(div().relative().w(px(c.chat_size[0])).h(px(c.chat_size[1])).child(conversation))
   .when_some(c.controls.clone(),|d,editor|d.child(div().id("assistant-session-bubble").occlude().v_flex().w(px(c.controls_size[0])).h(px(c.controls_size[1])).overflow_hidden().rounded_lg().border_1().border_color(rgba(0x568dcc88)).bg(rgba(0xe9f2ffe0))
    .child(div().px_2().py_1().text_size(px(11.)).text_color(rgb(0x2466aa)).child(editor.read(cx).save_name()))
    .child(div().flex_1().min_h_0().overflow_hidden().capture_any_mouse_down(|_,_,cx|{cx.defer(|cx|{let _=crate::control::execute("editor","session",r#"{"action":"bubble"}"#,cx);});}).child(editor))))
 }
}
#[derive(Clone)]struct Move{offset:Rc<Cell<[f32;2]>>,moving:Rc<Cell<bool>>}
impl Render for Move{fn render(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement{Empty}}
pub(crate) struct Floating{
 pub breakout:crate::overlay_window::Breakout,body:Entity<Body>,pub manual:Option<[f32;2]>,auto:[f32;2],size:[f32;2],bounds:Rc<Cell<Option<[f32;4]>>>,offset:Rc<Cell<[f32;2]>>,moving:Rc<Cell<bool>>,
}
impl Floating{
 pub fn new(content:Content,auto:[f32;2],size:[f32;2],cx:&mut Context<Self>)->Self{{let breakout=crate::overlay_window::Breakout::new("assistant");let detached=breakout.flag();Self{breakout,body:cx.new(|_|Body{content,detached}),manual:{let saved=crate::window_state::get("assistant");if saved.detached{None}else{saved.overlay}},auto,size,bounds:Default::default(),offset:Default::default(),moving:Default::default()}}}
 pub(crate) fn moving(&self)->bool{self.moving.get()}
 pub fn configure(&mut self,content:Content,auto:[f32;2],size:[f32;2],cx:&mut Context<Self>){
  if self.moving.get(){return;}
  let changed=self.auto!=auto||self.size!=size;self.auto=auto;self.size=size;
  if self.body.read(cx).content!=content{self.body.update(cx,|b,cx|{b.content=content;cx.notify();});cx.notify();}else if changed{cx.notify();}
 }
 fn move_to(&mut self,position:Point<Pixels>,window:&mut Window,cx:&mut Context<Self>){
  let offset=self.offset.get();let at=[f32::from(position.x)-offset[0],f32::from(position.y)-offset[1]];
  let at=if crate::overlay_window::Breakout::supported(){at}else{crate::tour_layout::clamp_overlay(at,self.size,[8.,32.,(f32::from(window.viewport_size().width)-16.).max(1.),(f32::from(window.viewport_size().height)-64.).max(1.)])};
  self.manual=Some(at);crate::window_state::update("assistant",cx,|p|p.overlay=Some(at));
  if crate::overlay_window::outside_fraction([at[0],at[1],self.size[0],self.size[1]],[f32::from(window.viewport_size().width),f32::from(window.viewport_size().height)])>0.100001{
   self.moving.set(false);self.breakout.detach(self.body.clone(),"gpui-pd - Assistant",[at[0],at[1],self.size[0],self.size[1]-28.],window,cx);self.manual=None;crate::window_state::update("assistant",cx,|p|p.overlay=None);
  }cx.notify();
 }

}
impl Render for Floating{
 fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
  self.breakout.restore(self.body.clone(),"gpui-pd - Assistant",[self.auto[0],self.auto[1],self.size[0],self.size[1]-28.],window,cx);
  let position=self.manual.unwrap_or_else(||crate::tour_layout::clamp_overlay(self.auto,self.size,[8.,32.,(f32::from(window.viewport_size().width)-16.).max(1.),(f32::from(window.viewport_size().height)-64.).max(1.)]));
  let chat=self.body.read(cx).content.chat.clone();chat.update(cx,|e,_|e.assistant_document.placement=Some([position[0],position[1],self.size[0],self.size[1]]));
  let bounds=self.bounds.clone();let drag=Move{offset:self.offset.clone(),moving:self.moving.clone()};
  div().id("floating-assistant-layer").absolute().top_0().left_0().size_full()
   .on_drag_move(cx.listener(|this,event:&DragMoveEvent<Move>,window,cx|{let data=event.drag(cx);this.offset.set(data.offset.get());this.move_to(event.event.position,window,cx);cx.stop_propagation();}))
   .on_mouse_up(MouseButton::Left,cx.listener(|this,_,_,_|this.moving.set(false)))
   .on_mouse_up_out(MouseButton::Left,cx.listener(|this,_,_,_|this.moving.set(false)))
   .when(!self.breakout.active(),|d|d.child(div().id("assistant-session-overlay").absolute().left(px(position[0])).top(px(position[1])).v_flex().w(px(self.size[0])).h(px(self.size[1]))
    .on_prepaint(move|b,_,_|bounds.set(Some([f32::from(b.origin.x),f32::from(b.origin.y),f32::from(b.size.width),f32::from(b.size.height)])))
    .child(div().id("assistant-overlay-drag").occlude().h(px(28.)).flex_shrink_0().h_flex().items_center().justify_between().rounded_lg().bg(rgba(0xe9f2ff88)).text_color(rgb(0x2466aa)).text_size(px(11.)).px_2().cursor_move()
     .on_mouse_down(MouseButton::Left,cx.listener(|this,event:&MouseDownEvent,_,cx|{if let Some(r)=this.bounds.get(){this.offset.set([f32::from(event.position.x)-r[0],f32::from(event.position.y)-r[1]]);}cx.stop_propagation();}))
     .on_drag(drag,|data,_,_,cx|{data.moving.set(true);cx.stop_propagation();cx.new(|_|data.clone())})
     .child(div().flex_1().min_w(px(44.)).text_ellipsis().child("Assistant"))
     .child(Button::new("assistant-open-scratch").label("Scratch").ghost().small().on_mouse_down(MouseButton::Left,|_,_,cx|cx.stop_propagation()).on_click(|_,_,cx|{cx.defer(|cx|{let _=crate::control::execute("editor","session",r#"{"action":"scratch"}"#,cx);});}))
     .child(Button::new("assistant-open-session").label("Session").ghost().small().on_mouse_down(MouseButton::Left,|_,_,cx|cx.stop_propagation()).on_click(|_,_,cx|{cx.defer(|cx|{let _=crate::control::execute("editor","session",r#"{"action":"mixer-overlay"}"#,cx);});}))
     .child(Button::new("assistant-auto-place").label("Auto").ghost().small().on_mouse_down(MouseButton::Left,|_,_,cx|cx.stop_propagation()).on_click(cx.listener(|this,_,_,cx|{this.manual=None;crate::window_state::update("assistant",cx,|p|p.overlay=None);this.moving.set(false);cx.notify();}))))
    .child(self.body.clone().cached(StyleRefinement::default().w(px(self.size[0])).h(px(self.size[1]-28.))))))
 }
}
