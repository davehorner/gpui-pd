//! Measured, clipped targets for the editor's virtual UI pointer.
use gpui_kit::*;
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
#[derive(Clone, serde::Serialize)]
pub(crate) struct Target {
    pub id: String,
    pub role: String,
    pub label: String,
    pub bounds: [f32; 4],
    pub point: [f32; 2],
    pub visible: bool,
}
#[derive(Clone, Default)]
pub(crate) struct Targets(Rc<RefCell<BTreeMap<(String, String), Target>>>);
impl Targets {
    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }
    pub fn get(&self, role: &str, id: &str) -> Option<Target> {
        self.0.borrow().get(&(role.into(), id.into())).cloned()
    }
    pub fn record(&self, role: &str, id: &str, label: &str, rect: [f32; 4], clip: Bounds<Pixels>) {
        let clip = [
            f32::from(clip.origin.x),
            f32::from(clip.origin.y),
            f32::from(clip.size.width),
            f32::from(clip.size.height),
        ];
        let left = rect[0].max(clip[0]);
        let top = rect[1].max(clip[1]);
        let right = (rect[0] + rect[2]).min(clip[0] + clip[2]);
        let bottom = (rect[1] + rect[3]).min(clip[1] + clip[3]);
        let visible = right - left >= 4. && bottom - top >= 4.;
        let point = [
            left + (right - left).clamp(0., 16.) / 2.,
            top + (bottom - top).max(0.) / 2.,
        ];
        self.0.borrow_mut().insert(
            (role.into(), id.into()),
            Target {
                id: id.into(),
                role: role.into(),
                label: label.into(),
                bounds: [left, top, (right - left).max(0.), (bottom - top).max(0.)],
                point,
                visible,
            },
        );
    }
}
impl Target {
    pub fn contains(&self, p: [f32; 2]) -> bool {
        self.visible
            && p[0] >= self.bounds[0]
            && p[1] >= self.bounds[1]
            && p[0] <= self.bounds[0] + self.bounds[2]
            && p[1] <= self.bounds[1] + self.bounds[3]
    }
}
pub(crate) const BLUE:u32=0x2563eb;
pub(crate) fn paint(window: &mut Window, x: f32, y: f32, pressed: bool) {
    let color = if pressed { 0xe04c3b } else { BLUE };
    paint_color(window,x,y,pressed,color);
}
pub(crate) fn paint_user(window:&mut Window,x:f32,y:f32,pressed:bool) {
    paint_color(window,x,y,pressed,if pressed{0xa855f7}else{0x7e22ce});
}
fn paint_color(window:&mut Window,x:f32,y:f32,pressed:bool,color:u32) {
    let mut path = PathBuilder::stroke(px(2.));
    for (a, b) in [
        ((x, y), (x + 4., y + 18.)),
        ((x + 4., y + 18.), (x + 8., y + 12.)),
        ((x + 8., y + 12.), (x + 16., y + 12.)),
        ((x + 16., y + 12.), (x, y)),
    ] {
        path.move_to(point(px(a.0), px(a.1)));
        path.line_to(point(px(b.0), px(b.1)));
    }
    if pressed {
        for (a, b) in [
            ((x - 5., y - 5.), (x + 6., y - 5.)),
            ((x - 5., y - 5.), (x - 5., y + 6.)),
        ] {
            path.move_to(point(px(a.0), px(a.1)));
            path.line_to(point(px(b.0), px(b.1)));
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, rgb(color));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn targets_use_clipped_rendered_bounds_and_reject_hidden_clicks() {
        let t = Targets::default();
        let clip = Bounds {
            origin: point(px(0.), px(100.)),
            size: size(px(220.), px(300.)),
        };
        t.record("sidebar", "a", "a", [180., 80., 24., 20.], clip);
        assert!(!t.get("sidebar", "a").unwrap().visible);
        t.record("sidebar", "a", "a", [180., 110., 24., 20.], clip);
        let row = t.get("sidebar", "a").unwrap();
        assert!(row.contains(row.point));
        assert!(!row.contains([250., 120.]));
    }
}
