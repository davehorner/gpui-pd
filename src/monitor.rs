use gpui_kit::{prelude::*,*};

#[derive(Clone,Copy)] pub(crate) struct Levels{pub rms:[f32;2],pub peak:[f32;2]}
impl Default for Levels{fn default()->Self{Self{rms:[-100.;2],peak:[-100.;2]}}}
use gpui_kit::component::{button::Button,Sizable};

const WIDTH:f32=180.;
const HEIGHT:f32=112.;
pub(crate) enum Event{Mute,Close,Volume(u8)}
pub(crate) struct VuMonitor{
    pub breakout:crate::overlay_window::Breakout,pub source_pd:bool,pub muted:bool,volume:u8,levels:Levels,
    hold:[f32;2],held_at:[u32;2],last_update:u32,
    position:Option<[f32;2]>,drag:Option<[f32;2]>,sliding:bool,
}
impl EventEmitter<Event> for VuMonitor{}
impl VuMonitor{
    pub fn new()->Self{let now=0;Self{breakout:crate::overlay_window::Breakout::new("vu-monitor"),source_pd:false,muted:false,volume:40,levels:Default::default(),hold:[-100.;2],held_at:[now;2],last_update:now,position:{let saved=crate::window_state::get("vu-monitor");if saved.detached{None}else{saved.overlay}},drag:None,sliding:false}}
    pub fn update_levels(&mut self,levels:Levels,pd:bool,muted:bool,volume:u8,cx:&mut Context<Self>){
        let now=self.last_update.wrapping_add(1);let dt=0.033;self.last_update=now;
        if self.source_pd!=pd{self.hold=[-100.;2];self.held_at=[now;2];}
        self.source_pd=pd;self.muted=muted;self.volume=volume;self.levels=levels;
        for i in 0..2{
            if levels.peak[i]>=self.hold[i]{self.hold[i]=levels.peak[i];self.held_at[i]=now;}
            else if now.wrapping_sub(self.held_at[i])>60{self.hold[i]=(self.hold[i]-24.*dt).max(levels.peak[i]);}
        }cx.notify();
    }
    fn slide(&self,position:Point<Pixels>,size:Size<Pixels>,cx:&mut Context<Self>){
        let (origin,width)=self.geometry(size);
        cx.emit(Event::Volume((((f32::from(position.x)-origin[0]-5.)/(width-10.)).clamp(0.,1.)*100.).round() as u8));
    }
    pub fn drag_to(&mut self,position:Point<Pixels>,window:&mut Window,cx:&mut Context<Self>){
        let size=window.viewport_size();
        if self.sliding{self.slide(position,size,cx);}
        else if let Some(offset)=self.drag{let at=[f32::from(position.x)+offset[0],f32::from(position.y)+offset[1]];self.position=Some(at);crate::window_state::update("vu-monitor",cx,|p|p.overlay=Some(at));
            if crate::overlay_window::Breakout::supported()&&!self.breakout.active()&&crate::overlay_window::outside_fraction([at[0],at[1],WIDTH,HEIGHT],[f32::from(size.width),f32::from(size.height)])>0.100001{self.end_drag();self.breakout.detach(cx.entity(),"gpui-pd - VU monitor",[at[0],at[1],WIDTH,HEIGHT],window,cx);self.position=None;crate::window_state::update("vu-monitor",cx,|p|p.overlay=None);}cx.notify();}
    }
    pub fn end_drag(&mut self){self.drag=None;self.sliding=false;}
    pub fn dragging(&self)->bool{self.drag.is_some()||self.sliding}
    pub fn geometry(&self,size:Size<Pixels>)->([f32;2],f32){
        if self.breakout.active(){return ([0.,28.],WIDTH.min(f32::from(size.width)));}
        let width=WIDTH.min(f32::from(size.width));
        let right=(f32::from(size.width)-width-8.).max(0.);
        let bottom=(f32::from(size.height)-HEIGHT-8.).max(24.);
        let position=self.position.unwrap_or([right,bottom]);
        (if self.drag.is_some()&&crate::overlay_window::Breakout::supported(){position}else{[position[0].clamp(0.,right),position[1].clamp(24.,bottom)]},width)
    }
}
impl Render for VuMonitor{
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
        self.breakout.restore(cx.entity(),"gpui-pd - VU monitor",[0.,0.,WIDTH,HEIGHT],window,cx);
        let fraction=|db:f32|((db+60.)/60.).clamp(0.,1.);
        div().id("floating-vu-monitor").w_full().occlude().rounded_md().border_1().border_color(rgb(0x5b738b))
            .on_mouse_move(cx.listener(|this,event:&MouseMoveEvent,window,cx|{if this.breakout.active()&&this.dragging(){this.drag_to(event.position,window,cx);}}))
            .on_mouse_up(MouseButton::Left,cx.listener(|this,_,_,_|this.end_drag()))
            .on_mouse_up_out(MouseButton::Left,cx.listener(|this,_,_,_|this.end_drag()))
            .bg(rgb(0x111e2d)).text_color(rgb(0xe5edf7)).text_size(px(10.)).shadow_lg()
            .on_mouse_down(MouseButton::Left,cx.listener(|_,_,_,cx|cx.stop_propagation()))
            .child(div().flex().items_center().px_1().border_b_1().border_color(rgb(0x35475c))
                .child(div().id("vu-drag-handle").flex_1().h(px(28.)).flex().items_center().cursor_move().child(if self.source_pd{"VU · Pd"}else{"VU · Music"})
                    .on_mouse_down(MouseButton::Left,cx.listener(|this,event:&MouseDownEvent,window,cx|{if this.breakout.active(){crate::window_mode::WindowMode::move_window(window);return;}let (position,_)=this.geometry(window.viewport_size());this.drag=Some([position[0]-f32::from(event.position.x),position[1]-f32::from(event.position.y)]);cx.stop_propagation();})))
                )
            .child(div().flex().flex_col().gap_1().p_1().children((0..2).map(|i|{
                let color=if self.levels.rms[i]>=-3.{0xed6666}else if self.levels.rms[i]>=-12.{0xeac65a}else{0x54d2aa};
                div().flex().flex_col()
                    .child(div().flex().justify_between().child(if i==0{"L"}else{"R"}).child(format!("{:.0} · peak {:.0}",self.levels.rms[i],self.hold[i])))
                    .child(div().id(("vu-volume",i)).relative().h(px(8.)).w_full().cursor_pointer().bg(rgb(0x26394c))
                        .on_mouse_down(MouseButton::Left,cx.listener(|this,event:&MouseDownEvent,window,cx|{this.sliding=true;this.slide(event.position,window.viewport_size(),cx);cx.stop_propagation();}))
                        .child(div().h_full().w(relative(fraction(self.levels.rms[i]))).bg(rgb(color)))
                        .child(div().absolute().top_0().h_full().w(px(2.)).left(relative(fraction(self.hold[i])*0.99)).bg(rgb(if self.hold[i]>=0.{0xff5555}else{0xf9e6a0})))
                        .child(div().absolute().bottom_0().h(px(2.)).w(px(4.)).left(relative(self.volume as f32/100.*0.97)).bg(rgb(0xffffff))))
            })).child(div().flex().items_center().justify_between()
                .child(format!("Vol {}% · dBFS",self.volume))
                .child(div().flex().gap_1()
                    .child(Button::new("vu-mute").label(if self.muted{"Unmute"}else{"Mute"}).xsmall().on_click(cx.listener(|_,_,_,cx|cx.emit(Event::Mute))))
                    .child(Button::new("vu-close").label("×").xsmall().on_click(cx.listener(|_,_,_,cx|cx.emit(Event::Close)))))))
    }
}
