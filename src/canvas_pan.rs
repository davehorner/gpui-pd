//! Mouse chord state, independent of patch editing and platform event types.
#[derive(Default)]
pub(crate) struct MousePan {
    buttons:u8,
    latched:bool,
    last:Option<[f32;2]>,
}
impl MousePan {
    pub fn press(&mut self,button:u8,position:[f32;2])->bool{
        self.buttons|=button;
        if self.buttons==3&&!self.latched{self.latched=true;self.last=Some(position);return true;}
        false
    }
    pub fn movement(&mut self,position:[f32;2])->Option<[f32;2]>{
        if self.buttons!=3{return None;}
        let last=self.last.replace(position)?;Some([position[0]-last[0],position[1]-last[1]])
    }
    pub fn release(&mut self,button:u8)->bool{
        let consumed=self.latched;self.buttons&=!button;self.last=None;
        if self.buttons==0{self.latched=false;}consumed
    }
    pub fn consuming(&self)->bool{self.latched}
}
#[cfg(test)]
mod tests {
    use super::*;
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
