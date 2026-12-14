//! Keep the demonstration pointer inside the actual clipped canvas viewport.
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
        let margin = 24_f32.min(size / 4.);
        let start = position[axis] * zoom;
        let end = start + 20. * zoom;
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
            && position[i] * zoom + offset[i] + 20. * zoom <= viewport[i]
    })
}
#[cfg(test)]
mod tests {
    use super::*;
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
}

/// Largest scale that contains the document, with a fixed screen-space margin.
pub(crate) fn best_fit(viewport: [f32; 2], extent: [f32; 2]) -> Option<f32> {
    if viewport.iter().any(|v| !v.is_finite() || *v <= 24.) || extent.iter().any(|v| !v.is_finite() || *v <= 0.) { return None; }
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
        assert!(best_fit([824.,624.],[200.,100.]).unwrap()>1.);
        assert!(best_fit([824.,624.],[200.,800.])>best_fit([824.,124.],[200.,800.]));
        assert_eq!(best_fit([0.,0.],[100.,100.]),None);
    }
}
