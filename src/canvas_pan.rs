//! Mouse chord state, independent of patch editing and platform event types.
#[derive(Default)]
pub(crate) struct MousePan {
    buttons:u8,
    latched:bool,
    left_only:bool,
    last:Option<[f32;2]>,
}
impl MousePan {
    pub fn press(&mut self,button:u8,position:[f32;2])->bool{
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
