//! Application menus with explicit styling for visible controls.
use gpui_kit::{prelude::*, *};
use gpui_kit::component::{*, GlobalState, button::{Button, ButtonVariants}, menu::{DropdownMenu, PopupMenu, PopupMenuItem}};

pub struct PdMenuBar { menus: Vec<OwnedMenu>, action_context: FocusHandle, owner: WeakEntity<crate::Workspace>,popup:Option<Entity<PopupMenu>>,popup_name:Option<String>,targets:std::rc::Rc<std::cell::RefCell<Vec<[f32;4]>>> }
impl PdMenuBar {
    pub fn new(owner: WeakEntity<crate::Workspace>, action_context: FocusHandle, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self { menus: GlobalState::global(cx).app_menus().to_vec(), action_context, owner,popup:None,popup_name:None,targets:Default::default() })
    }
    pub(crate) fn state(&self)->serde_json::Value{
        fn items(rows:&[OwnedMenuItem])->Vec<serde_json::Value>{rows.iter().filter_map(|item|match item{
            OwnedMenuItem::Action{name,action,checked,disabled,..}=>Some(serde_json::json!({"label":name,"command":action.as_any().downcast_ref::<crate::PdMenuAction>().map(|a|a.command.clone()),"checked":checked,"disabled":disabled})),
            OwnedMenuItem::Submenu(menu)=>Some(serde_json::json!({"label":menu.name,"items":items(&menu.items)})),_=>None}).collect()}
        serde_json::json!({"open":self.popup_name,"menus":self.menus.iter().enumerate().map(|(i,m)|serde_json::json!({"name":m.name,"disabled":m.disabled,"bounds":self.targets.borrow().get(i).copied(),"items":items(&m.items)})).collect::<Vec<_>>()})
    }
    pub(crate) fn find_action(&self,command:&str)->Result<crate::PdMenuAction,String>{
        fn find(rows:&[OwnedMenuItem],command:&str)->Option<Result<crate::PdMenuAction,String>>{for item in rows{match item{
            OwnedMenuItem::Action{action,disabled,..}=>if let Some(a)=action.as_any().downcast_ref::<crate::PdMenuAction>().filter(|a|a.command==command){return Some(if *disabled{Err(format!("Menu action is disabled: {command}"))}else{Ok(a.clone())});},
            OwnedMenuItem::Submenu(menu)=>if let Some(found)=find(&menu.items,command){return Some(found);},_=>{}}}None}
        self.menus.iter().filter(|m|!m.disabled).find_map(|m|find(&m.items,command)).unwrap_or_else(||Err(format!("Unknown menu command: {command}")))
    }
    pub(crate) fn close_menu(&mut self,cx:&mut Context<Self>){self.popup=None;self.popup_name=None;cx.notify();}
    pub(crate) fn open_menu(&mut self,name:&str,window:&mut Window,cx:&mut Context<Self>)->Result<(),String>{
        let entry=self.menus.iter().find(|m|m.name.eq_ignore_ascii_case(name)).cloned().ok_or("Unknown menu name")?;if entry.disabled{return Err("Menu is disabled".into());}
        let owner=self.owner.clone();let context=self.action_context.clone();let emphasize=matches!(entry.name.as_ref(),"Window"|"Help");let label=entry.name.to_string();
        let popup=PopupMenu::build(window,cx,move|menu,window,cx|populate_menu(menu.action_context(context),entry.items,emphasize,owner,window,cx));
        cx.subscribe(&popup,|this,_,_:&DismissEvent,cx|this.close_menu(cx)).detach();popup.focus_handle(cx).focus(window,cx);self.popup=Some(popup);self.popup_name=Some(label);cx.notify();Ok(())
    }
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.menus=GlobalState::global(cx).app_menus().to_vec();
        cx.notify();
    }
}
impl Render for PdMenuBar {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let context=self.action_context.clone();let owner=self.owner.clone();let targets=self.targets.clone();let popup=self.popup.clone();let popup_x=self.popup_name.as_ref().and_then(|name|self.menus.iter().position(|m|m.name.as_ref()==name)).and_then(|i|self.targets.borrow().get(i).copied()).map(|r|r[0]).unwrap_or(0.);
        div().id("pd-app-menu-bar").relative().h_flex().items_center().gap_1().children(self.menus.iter().enumerate().map(|(index,entry)| {
            let entry=entry.clone();let context=context.clone();let owner=owner.clone();
            Button::new(("pd-menu",index)).small().compact().ghost().label(entry.name.clone()).disabled(entry.disabled)
                .on_prepaint({let targets=targets.clone();move|b,_,_|{let mut v=targets.borrow_mut();if v.len()<=index{v.resize(index+1,[0.;4]);}v[index]=[f32::from(b.origin.x),f32::from(b.origin.y),f32::from(b.size.width),f32::from(b.size.height)];}})
                .dropdown_menu(move |mut menu,window,cx| {
                    menu=menu.action_context(context.clone());
                    populate_menu(menu,entry.items.clone(),matches!(entry.name.as_ref(),"Window"|"Help"),owner.clone(),window,cx)
                })
        })).when_some(popup,|d,popup|d.child(deferred(div().absolute().left(px(popup_x)).top(px(28.)).child(popup)).with_priority(200)))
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
