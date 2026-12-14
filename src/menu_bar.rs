//! Application menus with explicit styling for visible controls.
use gpui_kit::{prelude::*, *};
use gpui_kit::component::{*, GlobalState, button::{Button, ButtonVariants}, menu::{DropdownMenu, PopupMenu, PopupMenuItem}};

pub struct PdMenuBar { menus: Vec<OwnedMenu>, action_context: FocusHandle, owner: WeakEntity<crate::Workspace> }
impl PdMenuBar {
    pub fn new(owner: WeakEntity<crate::Workspace>, action_context: FocusHandle, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self { menus: GlobalState::global(cx).app_menus().to_vec(), action_context, owner })
    }
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.menus=GlobalState::global(cx).app_menus().to_vec();
        cx.notify();
    }
}
impl Render for PdMenuBar {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let context=self.action_context.clone();let owner=self.owner.clone();
        div().id("pd-app-menu-bar").h_flex().items_center().gap_1().children(self.menus.iter().enumerate().map(|(index,entry)| {
            let entry=entry.clone();let context=context.clone();let owner=owner.clone();
            Button::new(("pd-menu",index)).small().compact().ghost().label(entry.name.clone()).disabled(entry.disabled)
                .dropdown_menu(move |mut menu,window,cx| {
                    menu=menu.action_context(context.clone());
                    populate_menu(menu,entry.items.clone(),matches!(entry.name.as_ref(),"Window"|"Help"),owner.clone(),window,cx)
                })
        }))
    }
}

fn populate_menu(mut menu: PopupMenu, items: Vec<OwnedMenuItem>, emphasize: bool, owner: WeakEntity<crate::Workspace>, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    for item in items {
        match item {
            OwnedMenuItem::Action { name, action, checked, disabled, .. } => {
                let row = if emphasize && checked {
                    let label=name.clone();
                    PopupMenuItem::element(move |_,_| div().font_family(".SystemUIFont").font_bold().child(label.clone())).accessibility_label(name)
                } else { PopupMenuItem::new(name) };
                // Pd actions belong to this workspace, even when a popup or a hidden
                // dock editor currently owns focus. Never route through a stale focus handle.
                let row=if let Some(action)=action.as_any().downcast_ref::<crate::PdMenuAction>() {
                    let action=action.clone();let owner=owner.clone();
                    row.on_click(move |_,window,cx|{let _=owner.update(cx,|workspace,cx|workspace.menu_action(&action,window,cx));})
                }else{row.action(action)};
                menu=menu.item(row.checked(checked).disabled(disabled));
            }
            OwnedMenuItem::Separator => menu=menu.separator(),
            OwnedMenuItem::Submenu(submenu) => {let owner=owner.clone();menu=menu.submenu(submenu.name, window, cx, move |menu,window,cx| populate_menu(menu,submenu.items.clone(),false,owner.clone(),window,cx));},
            OwnedMenuItem::SystemMenu(_) => {}
        }
    }
    menu
}
