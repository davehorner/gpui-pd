//! Keep GPUI Kit's dock appearance while allowing the Pd document title to hide.
use gpui_kit::{base::ResizeHandleContext, component::dock::*};
use gpui_kit::{prelude::*, *};
use std::{cell::Cell, rc::Rc, sync::Arc};

pub(crate) struct DocumentChrome {
    skin: Rc<DockSkin>,
    visible: Rc<Cell<bool>>,
}
impl DocumentChrome {
    pub(crate) fn new(skin: Rc<DockSkin>, visible: Rc<Cell<bool>>) -> Rc<Self> {
        Rc::new(Self { skin, visible })
    }
}
impl DockAreaRenderer for DocumentChrome {
    fn frame(&self, w: &mut Window, cx: &mut App) -> Stateful<Div> {
        self.skin.frame(w, cx)
    }
    fn split_frame(&self, n: NodeId, a: Axis, w: &mut Window, cx: &mut App) -> Stateful<Div> {
        self.skin.split_frame(n, a, w, cx)
    }
    fn center_frame(&self, w: &mut Window, cx: &mut App) -> Stateful<Div> {
        self.skin.center_frame(w, cx)
    }
    fn render_split_handle(
        &self,
        h: &ResizeHandleContext,
        w: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        self.skin.render_split_handle(h, w, cx)
    }
    fn closed_dock_extent(&self, p: DockPlacement) -> Pixels {
        self.skin.closed_dock_extent(p)
    }
    fn render_dock(
        &self,
        d: &DockContext,
        c: AnyElement,
        w: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        self.skin.render_dock(d, c, w, cx)
    }
    fn build_placeholder(
        &self,
        s: &PanelState,
        w: &mut Window,
        cx: &mut App,
    ) -> Option<Arc<dyn BasePanelView>> {
        self.skin.build_placeholder(s, w, cx)
    }
    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        Rc::new(DocumentTabs {
            inner: self.skin.tab_group_renderer(),
            visible: self.visible.clone(),
        })
    }
}
struct DocumentTabs {
    inner: Rc<dyn TabGroupRenderer>,
    visible: Rc<Cell<bool>>,
}
impl TabGroupRenderer for DocumentTabs {
    fn frame(&self, g: &TabGroupContext, w: &mut Window, cx: &mut App) -> Stateful<Div> {
        self.inner.frame(g, w, cx)
    }
    fn content_frame(&self, g: &TabGroupContext, w: &mut Window, cx: &mut App) -> Stateful<Div> {
        self.inner.content_frame(g, w, cx)
    }
    fn render_tab_bar(&self, g: &TabGroupContext, w: &mut Window, cx: &mut App) -> AnyElement {
        if g.active_panel().is_some_and(|p| p.panel_name(cx) == "PdCanvas")
        {
            Empty.into_any_element()
        } else {
            self.inner.render_tab_bar(g, w, cx)
        }
    }
    fn render_active_panel(
        &self,
        p: AnyView,
        g: &TabGroupContext,
        w: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        self.inner.render_active_panel(p, g, w, cx)
    }
    fn render_drop_indicator(
        &self,
        i: DropIndicator,
        w: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        self.inner.render_drop_indicator(i, w, cx)
    }
    fn render_empty(
        &self,
        g: &TabGroupContext,
        w: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        self.inner.render_empty(g, w, cx)
    }
}
