//! Patch viewport sizing and pointer pan state.
pub(crate) fn extent(p:&crate::model::Patch,bounded:bool,editing:bool)->[f32;2] {
    let mut size=crate::session_document::canvas_extent(p,bounded||!editing);
    if !editing {
        for node in &p.nodes {
            if let Some(w)=node.widget().filter(|w|!w.label.is_empty()) {
                let width=w.label.chars().count() as f32*w.font_size*0.65;
                size[0]=size[0].max(node.x+w.label_x+width+16.);
                size[1]=size[1].max(node.y+w.label_y+w.font_size+16.);
            }
        }
    }
    size
}

#[derive(Default)]
pub(crate) struct MousePan {
    buttons:u8,
    latched:bool,
    left_only:bool,
    last:Option<[f32;2]>,
}
impl MousePan {
    pub fn press(&mut self,button:u8,position:[f32;2])->bool{
        // An interrupted drag may have lost its release outside the window.
        // Never measure a new press against that old finger position.
        if self.buttons==button {*self=Self::default();}
        self.buttons|=button;
        if self.buttons==3&&!self.latched{self.latched=true;self.last=Some(position);return true;}
        false
    }
    pub fn movement(&mut self,position:[f32;2])->Option<[f32;2]>{
        if self.buttons!=3 && !(self.left_only&&self.buttons==1){return None;}
        let last=self.last.replace(position)?;Some([position[0]-last[0],position[1]-last[1]])
    }
    pub fn start_left(&mut self,position:[f32;2]){if self.buttons==1{self.left_only=true;self.latched=true;self.last=Some(position);}}
    pub fn release(&mut self,button:u8)->bool{
        let consumed=self.latched;self.buttons&=!button;self.last=None;
        if self.buttons==0{self.latched=false;self.left_only=false;}consumed
    }
    pub fn consuming(&self)->bool{self.latched}
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_run_view_includes_labels_without_the_editing_gutter(){
        let patch=crate::model::Patch::parse("#N canvas 0 0 400 300 12;#X obj 50 50 bng 22 250 50 0 empty empty trigger 32 0 0 12 #ffffff #000000 #000000;").unwrap();
        let [w,h]=extent(&patch,false,false);
        assert!(w>130. && w<200. && h<100.);
        assert_eq!(extent(&patch,false,true),[1000.,650.]);
    }
    #[test]
    fn missing_release_never_reuses_a_previous_pan_origin(){
        let mut pan=MousePan::default();
        pan.press(1,[400.,90.]);
        pan.start_left([400.,90.]);
        assert_eq!(pan.movement([120.,90.]),Some([-280.,0.]));
        pan.press(1,[500.,100.]);
        assert!(!pan.consuming());
        pan.start_left([500.,100.]);
        assert_eq!(pan.movement([495.,100.]),Some([-5.,0.]));
    }
    #[test]fn blank_left_drag_pans_but_an_ordinary_control_press_does_not(){
        let mut pan=MousePan::default();pan.press(1,[10.,20.]);
        assert_eq!(pan.movement([20.,30.]),None);assert!(!pan.release(1));
        pan.press(1,[10.,20.]);pan.start_left([10.,20.]);
        assert_eq!(pan.movement([40.,15.]),Some([30.,-5.]));assert!(pan.release(1));
        assert!(!pan.consuming());assert_eq!(pan.movement([60.,20.]),None);
    }
    #[test]fn either_button_order_pans_and_a_remaining_button_does_not_become_a_click(){
        for order in [[1,2],[2,1]]{
            let mut pan=MousePan::default();assert!(!pan.press(order[0],[0.,0.]));
            assert!(pan.press(order[1],[10.,20.]));assert_eq!(pan.movement([15.,12.]),Some([5.,-8.]));
            assert!(pan.release(order[0]));assert!(pan.consuming());assert_eq!(pan.movement([30.,40.]),None);
            assert!(pan.release(order[1]));assert!(!pan.consuming());
            assert!(!pan.press(1,[0.,0.]));assert!(!pan.release(1));
        }
    }
}
