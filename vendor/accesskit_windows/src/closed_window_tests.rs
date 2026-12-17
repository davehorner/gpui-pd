// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under Apache-2.0 OR MIT, like the surrounding adapter.
use std::sync::Arc;
use accesskit::{ActionHandler, ActionRequest, Node, NodeId, Rect, Role, TreeUpdate};
use windows::{core::*, Win32::{UI::{Accessibility::*, WindowsAndMessaging::*}}};
use crate::{context::{Context, ActionHandlerWrapper}, node::PlatformNode};
struct Noop;
impl ActionHandler for Noop { fn do_action(&mut self, _: ActionRequest) {} }
#[test]
fn closed_window_retained_providers_return_element_not_available() {
    // Retain the adapter context after DestroyWindow, as can happen while GPUI
    // still owns window state and a UIA client holds or is querying a provider.
    for _ in 0..64 {
        let hwnd = unsafe { CreateWindowExW(Default::default(), w!("STATIC"), w!("AccessKit closed-window regression"), WS_OVERLAPPEDWINDOW, 0, 0, 200, 200, None, None, None, None) }.unwrap();
        let id=NodeId(1);let mut node=Node::new(Role::Window);node.set_bounds(Rect::new(0.,0.,200.,200.));
        let tree=accesskit_consumer::Tree::new(TreeUpdate { nodes:vec![(id,node)], tree:Some(accesskit::TreeInfo::new(id)), focus:id, tree_id:accesskit::TreeId::ROOT },false);
        let context=Context::new(hwnd.into(),tree,Arc::new(ActionHandlerWrapper::new(Noop)),false);
        let fragment:IRawElementProviderFragment=PlatformNode::unspecified_root(&context).into_interface();
        let root:IRawElementProviderFragmentRoot=fragment.cast().unwrap();
        assert!(unsafe { fragment.BoundingRectangle() }.is_ok());
        unsafe { DestroyWindow(hwnd) }.unwrap();
        assert_eq!(unsafe { fragment.BoundingRectangle() }.err().unwrap().code(),HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32));
        assert_eq!(unsafe { root.ElementProviderFromPoint(10.,10.) }.err().unwrap().code(),HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32));
        assert_eq!(context.client_top_left().unwrap_err().code(),HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32));
    }
}
