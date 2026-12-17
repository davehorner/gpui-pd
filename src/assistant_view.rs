//! Keep the demonstration pointer inside the actual clipped canvas viewport.
#[derive(Default)]
pub(crate) struct PointerFollow { pub enabled: bool }
impl PointerFollow {
    pub fn movement(&mut self, previous:Option<[f32;2]>, next:[f32;2]) {
        if previous!=Some(next) {self.enabled=true;}
    }
    pub fn suspend(&mut self) {self.enabled=false;}
}
#[cfg(test)]
mod follow_tests {
    use super::*;
    #[test]
    fn manual_pan_wins_until_the_next_actual_virtual_movement() {
        let mut follow=PointerFollow::default();
        follow.movement(None,[40.,80.]);assert!(follow.enabled);
        follow.suspend();assert!(!follow.enabled);
        // Press/release or repeated idle frames must not steal the user's pan.
        follow.movement(Some([40.,80.]),[40.,80.]);assert!(!follow.enabled);
        follow.movement(Some([40.,80.]),[41.,80.]);assert!(follow.enabled);
        let offset=reveal([41.,80.],1.,[300.,200.],[-500.,-500.]);
        assert!(visible([41.,80.],1.,[300.,200.],offset));
    }
}
pub(crate) fn reveal(
    position: [f32; 2],
    zoom: f32,
    viewport: [f32; 2],
    offset: [f32; 2],
) -> [f32; 2] {
    std::array::from_fn(|axis| {
        let size = viewport[axis];
        if size < 1. {
            return offset[axis];
        }
        let margin = (size*0.25).clamp(24.,120.).min(size/4.);
        let start = position[axis] * zoom;
        let end = start + 20.;
        let local = start + offset[axis];
        let end_local = end + offset[axis];
        if local < margin {
            (margin - start).min(0.)
        } else if end_local > size - margin {
            (size - margin - end).min(0.)
        } else {
            offset[axis]
        }
    })
}
pub(crate) fn visible(position: [f32; 2], zoom: f32, viewport: [f32; 2], offset: [f32; 2]) -> bool {
    (0..2).all(|i| {
        position[i] * zoom + offset[i] >= 0.
            && position[i] * zoom + offset[i] + 20. <= viewport[i]
    })
}
pub(crate) fn reveal_in(position:[f32;2],zoom:f32,viewport:[f32;4],offset:[f32;2])->[f32;2]{
    let local=reveal(position,zoom,[viewport[2],viewport[3]],[offset[0]-viewport[0],offset[1]-viewport[1]]);
    [local[0]+viewport[0],local[1]+viewport[1]]
}
pub(crate) fn visible_in(position:[f32;2],zoom:f32,viewport:[f32;4],offset:[f32;2])->bool{
    visible(position,zoom,[viewport[2],viewport[3]],[offset[0]-viewport[0],offset[1]-viewport[1]])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn cursor_visibility_uses_screen_pixels_at_extreme_document_zoom(){
        assert!(visible([1.,1.],500.,[528.,528.],[0.,0.]));
        let offset=reveal([10.,10.],500.,[528.,528.],[0.,0.]);assert!(visible([10.,10.],500.,[528.,528.],offset));
    }
    #[test]
    fn reveals_targets_under_a_dock_and_after_resize() {
        let p = [100., 360.];
        let small = [600., 110.];
        let o = reveal(p, 1., small, [0., 0.]);
        assert!(o[1] < 0.);
        assert!(visible(p, 1., small, o));
        let smaller = [400., 65.];
        let o = reveal(p, 1., smaller, o);
        assert!(visible(p, 1., smaller, o));
    }
    #[test]
    fn follows_zoom_and_does_not_move_an_already_visible_target() {
        let p = [200., 400.];
        let v = [320., 150.];
        let o = reveal(p, 2., v, [0., 0.]);
        assert!(visible(p, 2., v, o));
        assert_eq!(reveal(p, 2., v, o), o);
        assert_eq!(reveal([0., 0.], 1., v, o), [0., 0.]);
    }
    #[test]
    fn pointer_reveal_excludes_source_ribbon_and_bottom_overlays(){
        let viewport=[0.,100.,400.,200.];
        for p in [[200.,150.],[200.,600.]]{
            let offset=reveal_in(p,1.,viewport,[0.,-300.]);
            assert!(visible_in(p,1.,viewport,offset));
        }
    }
}

/// Largest scale that contains the document, with a fixed screen-space margin.
pub(crate) fn best_fit(viewport: [f32; 2], extent: [f32; 2]) -> Option<f32> {
    if viewport.iter().any(|v| !v.is_finite() || *v <= 24.) || extent.iter().any(|v| !v.is_finite() || *v <= 0.) { return None; }
    if extent[0]<=1.&&extent[1]<=1.{return Some(1.);}
    Some(((viewport[0]-24.)/extent[0]).min((viewport[1]-24.)/extent[1]))
}
#[cfg(test)]
mod fit_tests {
    use super::best_fit;
    #[test]
    fn fills_one_axis_without_clipping_and_can_enlarge() {
        for (viewport,extent) in [([824.,624.],[200.,100.]),([324.,224.],[1000.,200.]),([824.,124.],[200.,800.])] {
            let z=best_fit(viewport,extent).unwrap();
            let used=[extent[0]*z+24.,extent[1]*z+24.];
            assert!(used[0]<=viewport[0]+0.01 && used[1]<=viewport[1]+0.01);
            assert!((used[0]-viewport[0]).abs()<0.01 || (used[1]-viewport[1]).abs()<0.01);
        }
        assert_eq!(best_fit([824.,624.],[1.,1.]),Some(1.));
        assert!(best_fit([824.,624.],[200.,100.]).unwrap()>1.);
        assert!(best_fit([824.,624.],[200.,800.])>best_fit([824.,124.],[200.,800.]));
        assert_eq!(best_fit([0.,0.],[100.,100.]),None);
    }
}

/// Translate signed Pd coordinates into the nonnegative scroll surface.
/// Keep a small margin around objects above/left of the document origin.
pub(crate) fn canvas_shift(points: impl IntoIterator<Item=[f32;2]>)->[f32;2]{
    let min=points.into_iter().fold([0_f32;2],|a,p|[a[0].min(p[0]),a[1].min(p[1])]);
    min.map(|v|if v<0.{8.-v}else{0.})
}
#[cfg(test)]
mod signed_canvas_tests{
    use super::*;
    #[test]
    fn signed_document_round_trips_at_zoom_and_scroll(){
        let shift=canvas_shift([[-80.,-254.],[300.,600.]]);
        assert_eq!(shift,[88.,262.]);
        for zoom in [0.5,1.,2.]{for scroll in [[0.,0.],[-50.,-100.]]{
            let p=[-60.,-225.];
            let screen=std::array::from_fn::<_,2,_>(|i|(p[i]+shift[i])*zoom+scroll[i]);
            let local=std::array::from_fn::<_,2,_>(|i|(screen[i]-shift[i]*zoom-scroll[i])/zoom);
            assert_eq!(local,p);
        }}
        assert_eq!(canvas_shift([[20.,30.]]),[0.,0.]);
        assert_eq!(canvas_shift([]),[0.,0.]);
    }
    #[test]
    fn negative_targets_can_be_revealed_from_bottom(){
        let shift=canvas_shift([[0.,-254.]]);
        let p=[30.,-225.+shift[1]];
        let offset=reveal(p,1.,[400.,300.],[0.,-500.]);
        assert!(visible(p,1.,[400.,300.],offset));
    }
}

#[cfg(test)]
mod signed_hit_tests{
    use super::*;
    #[test]
    fn negative_controls_hit_at_rendered_position_after_zoom_and_pan(){
        let patch=crate::model::Patch::parse("#N canvas 0 0 400 300 12;#X obj -120 -80 tgl 20 0 empty empty empty 0 -10 0 12 -262144 -1 -1 0 1;#X obj 300 600 osc~ 440;").unwrap();
        let shift=canvas_shift(patch.nodes.iter().map(|n|[n.x,n.y]));
        for zoom in [0.5,1.,2.]{for scroll in [[0.,0.],[-4.,-3.]]{
            let doc=[-110.,-70.];
            let origin=[35.+shift[0]*zoom+scroll[0],90.+shift[1]*zoom+scroll[1]];
            let screen=[origin[0]+doc[0]*zoom,origin[1]+doc[1]*zoom];
            let local=[(screen[0]-origin[0])/zoom,(screen[1]-origin[1])/zoom];
            assert_eq!(patch.hit_test(local[0],local[1],true),Some(0));
            assert!(patch.hit_test(local[0]+30.,local[1],true).is_none());
        }}
    }
}
