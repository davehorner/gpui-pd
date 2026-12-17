//! Separate native windows for live overlays; content is moved, never copied.
use gpui_kit::{prelude::*,*};
use std::{cell::Cell,rc::Rc};
#[derive(Default)]pub(crate) struct Breakout{active:Rc<Cell<bool>>,key:String,restore:Cell<bool>}
pub(crate) fn outside_fraction(rect:[f32;4],view:[f32;2])->f32{
 let [x,y,w,h]=rect;if w<=0.||h<=0.{return 0.;}
 let visible_w=((x+w).min(view[0])-x.max(0.)).max(0.);
 let visible_h=((y+h).min(view[1])-y.max(0.)).max(0.);
 (1.-visible_w*visible_h/(w*h)).clamp(0.,1.)
}
impl Breakout{
 pub fn new(key:&str)->Self{Self{key:key.into(),restore:Cell::new(crate::window_state::get(key).detached),..Default::default()}}
 pub fn restore<V:Render+'static,E:'static>(&self,content:Entity<V>,title:&str,rect:[f32;4],window:&mut Window,cx:&mut Context<E>){if self.restore.replace(false){self.detach(content,title,rect,window,cx);}}
 pub fn active(&self)->bool{self.active.get()}
 pub fn flag(&self)->Rc<Cell<bool>>{self.active.clone()}
 pub fn return_to_app(&self,cx:&mut App){self.restore.set(false);self.active.set(false);crate::window_state::update(&self.key,cx,|p|p.detached=false);}
 pub fn supported()->bool{cfg!(all(not(target_family="wasm"),any(target_os="windows",target_os="macos",target_os="linux")))}
 pub fn detach<V:Render+'static,E:'static>(&self,content:Entity<V>,title:&str,rect:[f32;4],window:&mut Window,cx:&mut Context<E>){
  if !Self::supported()||self.active.replace(true){return;}
  let active=self.active.clone();let owner=cx.entity_id();let origin=window.bounds().origin;
  let key=self.key.clone();
  crate::window_state::update(&key,cx,|p|{p.detached=true;p.visible=true;p.overlay=None;});
  let options=WindowOptions{window_bounds:crate::window_state::bounds(&key,cx).or(Some(WindowBounds::Windowed(Bounds::new(point(origin.x+px(rect[0]),origin.y+px(rect[1])),size(px(rect[2].max(180.)),px((rect[3]+28.).max(140.))))))),titlebar:Some(TitlebarOptions{title:Some(title.to_owned().into()),..Default::default()}),..Default::default()};
  cx.defer(move|cx|{
   let recovery=active.clone();let closed=active.clone();let recovery_key=key.clone();
   let task=gpui_kit::open_window(options,cx,move|window,cx|{
    let closed=closed.clone();let closed_key=key.clone();window.on_window_should_close(cx,move|window,cx|{crate::window_state::record(&closed_key,window,cx);crate::window_state::update(&closed_key,cx,|p|p.detached=false);closed.set(false);cx.notify(owner);true});
    cx.new(|cx|{let observed_key=key.clone();cx.observe_window_bounds(window,move|_,window,cx|crate::window_state::record(&observed_key,window,cx)).detach();crate::window_state::record(&key,window,cx);cx.observe(&content,|_,_,cx|cx.notify()).detach();OverlayWindow{content,active:active.clone(),owner,key}})
   });
   cx.spawn(async move|cx|{if let Err(error)=task.await{let _=cx.update(|cx|{recovery.set(false);crate::window_state::update(&recovery_key,cx,|p|p.detached=false);cx.notify(owner);});eprintln!("Overlay window: {error}");}}).detach();
  });cx.notify();
 }
}
struct OverlayWindow<V:Render+'static>{content:Entity<V>,active:Rc<Cell<bool>>,owner:EntityId,key:String}
impl<V:Render+'static>Render for OverlayWindow<V>{
 fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
  use gpui_kit::component::{button::{Button,ButtonVariants},Sizable,StyledExt};
  if !self.active.get(){window.remove_window();return div().into_any_element();}
  let active=self.active.clone();let owner=self.owner;let key=self.key.clone();
  div().v_flex().size_full().bg(rgb(0xf8fafc)).child(div().h(px(28.)).flex_shrink_0().h_flex().items_center().justify_end().child(Button::new("overlay-reattach").label("Return to app").ghost().small().on_click(move|_,window,cx|{crate::window_state::record(&key,window,cx);crate::window_state::update(&key,cx,|p|p.detached=false);active.set(false);cx.notify(owner);window.remove_window();})))
   .child(div().flex_1().min_h_0().min_w_0().overflow_hidden().child(self.content.clone())).into_any_element()
 }
}
#[cfg(test)]mod tests{
 use super::outside_fraction;
 #[test]fn threshold_is_area_and_strictly_more_than_ten_percent(){assert!(outside_fraction([-10.,0.,100.,100.],[500.,500.])<=0.100001);assert!(outside_fraction([-11.,0.,100.,100.],[500.,500.])>0.1);assert!(outside_fraction([-6.,-6.,100.,100.],[500.,500.])>0.1);assert_eq!(outside_fraction([50.,50.,100.,100.],[500.,500.]),0.);assert_eq!(outside_fraction([600.,50.,100.,100.],[500.,500.]),1.);assert!(outside_fraction([411.,0.,100.,100.],[500.,500.])>0.1);assert!(outside_fraction([0.,411.,100.,100.],[500.,500.])>0.1);}
}
