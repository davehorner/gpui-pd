#[path="arrangement_workspace.rs"]
mod arrangement_io;
#[path="group_workspace.rs"]mod group_io;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::menu::DropdownMenu;
use crate::editor::Editor;
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::{
    button::Button,
    dock::{
        BasePanel, DockArea, DockLayout, DockSkin, Panel, PanelControl, PanelEvent, TabGroup, ToggleZoom, panel_handle,
    },
    sidebar::{Sidebar, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem},
    *,
};
use gpui_kit::{prelude::*, *};
use std::rc::Rc;

struct Console {
    requested:bool,
    console_generation:u64,
    editor: Entity<Editor>,
    focus: FocusHandle,
    output:Entity<TextareaState>,
    group:Option<WeakEntity<TabGroup>>,
    zoomed:bool,
    tail_revision:u64,
}
impl EventEmitter<PanelEvent> for Console {}
impl Focusable for Console {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl BasePanel for Console {
    fn visible(&self,cx:&App)->bool{self.requested||!self.editor.read(cx).logs.is_empty()}
    fn set_zoomed(&mut self,zoomed:bool,_:&mut Window,cx:&mut Context<Self>){self.zoomed=zoomed;cx.notify();}
    fn set_active(&mut self,active:bool,_:&mut Window,cx:&mut Context<Self>){if active{let panel=cx.entity().downgrade();cx.defer(move|cx|{let _=panel.update(cx,|panel,cx|{panel.zoomed=panel.group.as_ref().and_then(WeakEntity::upgrade).is_some_and(|group|group.read(cx).is_zoomed());cx.notify();});});}}

    fn on_added_to(&mut self,group:WeakEntity<TabGroup>,_:&mut Window,_:&mut Context<Self>){self.group=Some(group);}

    fn panel_name(&self) -> &'static str {
        "PdConsole"
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
}
impl Panel for Console {
    fn title(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement{"Pd console"}
    fn zoom_control(&self,_:&App)->Option<PanelControl>{Some(PanelControl::Toolbar)}
    fn dropdown_menu(&mut self,menu:menu::PopupMenu,_:&mut Window,_cx:&mut Context<Self>)->menu::PopupMenu{
        let zoomed=self.zoomed;
        let editor=self.editor.clone();
        menu.menu(if zoomed{"Zoom Out"}else{"Zoom In"},Box::new(ToggleZoom))
            .item(menu::PopupMenuItem::new("Dock").on_click(|_,_,cx|{let _=crate::control::execute("editor","dock","{\"toggle\":true}",cx);}))
            .item(menu::PopupMenuItem::new("Clear Console").on_click(move|_,_,cx|editor.update(cx,|editor,cx|{editor.clear_console();cx.notify();})))
    }
}
impl Render for Console {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
        let revision=self.editor.read(cx).console_revision;
        if revision!=self.tail_revision{self.tail_revision=revision;self.output.update(cx,|output,cx|output.set_scroll_y_f64(-1e12,cx));}
        let text=self.editor.read(cx).logs.join("\n");
        if self.output.read(cx).value().as_str()!=text{self.output.update(cx,|output,cx|{output.set_value(text,window,cx);output.set_scroll_y_f64(-1e12,cx);});}
        div().id("console").size_full().min_w_0().font_family("JetBrains Mono").text_size(px(12.))
            .child(Textarea::new(&self.output).readonly(true).bordered(false).appearance(false).size_full())
    }
}

struct SourcePanel{viewport:Rc<std::cell::Cell<Option<[f32;4]>>>,pending_line:Option<usize>,selected_line:Option<usize>,jump_until:Option<web_time::Instant>,editor:Entity<Editor>,text:Entity<TextareaState>,focus:FocusHandle,generation:u64,scope:u32,baseline:String,draft:bool,error:Option<String>,pending:Option<Task<()>>,zoomed:bool,group:Option<WeakEntity<TabGroup>>}
impl EventEmitter<PanelEvent> for SourcePanel{}
impl Focusable for SourcePanel{fn focus_handle(&self,_:&App)->FocusHandle{self.focus.clone()}}
impl BasePanel for SourcePanel{
    fn set_zoomed(&mut self,zoomed:bool,_:&mut Window,cx:&mut Context<Self>){self.zoomed=zoomed;cx.notify();}
    fn on_added_to(&mut self,group:WeakEntity<TabGroup>,_:&mut Window,_:&mut Context<Self>){self.group=Some(group);}
    fn set_active(&mut self,active:bool,_:&mut Window,cx:&mut Context<Self>){if active{let panel=cx.entity().downgrade();cx.defer(move|cx|{let _=panel.update(cx,|panel,cx|{panel.zoomed=panel.group.as_ref().and_then(WeakEntity::upgrade).is_some_and(|group|group.read(cx).is_zoomed());cx.notify();});});}}
    fn panel_name(&self)->&'static str{"PdSource"}fn closable(&self,_:&App)->bool{false}}
impl Panel for SourcePanel{fn title(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement{"Source"}
    fn zoom_control(&self,_:&App)->Option<PanelControl>{Some(PanelControl::Toolbar)}
    fn dropdown_menu(&mut self,menu:menu::PopupMenu,_:&mut Window,_:&mut Context<Self>)->menu::PopupMenu{menu.menu(if self.zoomed{"Zoom Out"}else{"Zoom In"},Box::new(ToggleZoom)).item(menu::PopupMenuItem::new("Dock").on_click(|_,_,cx|{let _=crate::control::execute("editor","dock","{\"toggle\":true}",cx);}))}
}
impl SourcePanel{
    fn changed(&mut self,cx:&mut Context<Self>){
        self.pending_line=None;self.jump_until=None;self.draft=true;self.error=None;let source=self.text.read(cx).value().to_string();let baseline=self.baseline.clone();let editor=self.editor.clone();let generation=self.generation;let scope=self.scope;
        self.pending=Some(cx.spawn(async move|panel,cx|{cx.background_executor().timer(std::time::Duration::from_millis(250)).await;
            let _=panel.update(cx,|panel,cx|{
                if editor.read(cx).console_generation!=generation||editor.read(cx).source_scope()!=scope{return;}
                match editor.update(cx,|editor,cx|{let result=editor.apply_source_text(&source,&baseline);if result.is_ok(){cx.notify();}result}){
                    Ok(())=>{panel.draft=false;panel.error=None;panel.baseline=editor.read(cx).save_source();},
                    Err(error)=>panel.error=Some(error),
                }cx.notify();
            });
        }));cx.notify();
    }
}
impl Render for SourcePanel{
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
        let editor=self.editor.read(cx);let generation=editor.console_generation;let scope=editor.source_scope();let source=editor.save_source();
        let document_changed=self.generation!=generation||self.scope!=scope;
        if document_changed{self.selected_line=None;self.pending=None;self.generation=generation;self.scope=scope;self.draft=false;self.error=None;self.text.update(cx,|text,cx|text.set_scroll_offset(point(px(0.),px(0.)),cx));}
        if document_changed||(!self.draft&&!self.text.read(cx).focus_handle(cx).is_focused(window)&&source!=self.baseline){self.baseline=source.clone();self.text.update(cx,|text,cx|text.set_value(source,window,cx));}
        if let Some(line)=self.pending_line{
            let text=self.text.read(cx).value().to_string();
            if let Some(range)=crate::source_edit::line_range(&text,line){self.text.update(cx,|text,cx|{text.set_selected_range(range,cx);text.focus(window,cx);});self.selected_line=Some(line);}
            if self.jump_until.is_some_and(|until|until>web_time::Instant::now()){window.request_animation_frame();}else{self.pending_line=None;self.jump_until=None;}
        }
        let viewport=self.viewport.clone();
        div().id("pd-source").on_prepaint(move|bounds,_,_|viewport.set(Some([f32::from(bounds.origin.x),f32::from(bounds.origin.y),f32::from(bounds.size.width),f32::from(bounds.size.height)]))).v_flex().size_full().min_w_0().font_family("JetBrains Mono").text_size(px(12.))
            .child(div().flex_1().min_h_0().w_full().overflow_hidden().child(Textarea::new(&self.text).bordered(false).appearance(false).h(relative(1.)).w_full()))
            .when_some(self.error.as_ref(),|view,error|view.child(div().px_2().py_1().text_color(rgb(0xb91c1c)).child(format!("{} â€” last valid patch is still active",error))))
    }
}
#[derive(Clone)]struct SidebarResize{width:f32,start:Rc<std::cell::Cell<f32>>}
impl Render for SidebarResize{fn render(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement{Empty}}

struct JavaScriptConsole {
    editor_observer:Option<Subscription>,tail_revision:u64,output_revision:u64,requested:bool,pending_source:Option<String>,editor:Entity<Editor>,input:Entity<TextareaState>,output_text:Entity<TextareaState>,group:Option<WeakEntity<TabGroup>>,zoomed:bool,output:Vec<String>,console_generation:u64,running:bool,script_name:String,focus:FocusHandle,generation:Rc<std::cell::Cell<u64>>,scheduled:Rc<std::cell::RefCell<Vec<Task<()>>>>,
}
impl EventEmitter<PanelEvent> for JavaScriptConsole {}
impl Focusable for JavaScriptConsole{fn focus_handle(&self,_:&App)->FocusHandle{self.focus.clone()}}
impl BasePanel for JavaScriptConsole{
    fn visible(&self,cx:&App)->bool{self.requested||!self.output.is_empty()||!self.editor.read(cx).script_logs.is_empty()}
    fn set_zoomed(&mut self,zoomed:bool,_:&mut Window,cx:&mut Context<Self>){self.zoomed=zoomed;cx.notify();}
    fn set_active(&mut self,active:bool,_:&mut Window,cx:&mut Context<Self>){if active{let panel=cx.entity().downgrade();cx.defer(move|cx|{let _=panel.update(cx,|panel,cx|{panel.zoomed=panel.group.as_ref().and_then(WeakEntity::upgrade).is_some_and(|group|group.read(cx).is_zoomed());cx.notify();});});}}
fn on_added_to(&mut self,group:WeakEntity<TabGroup>,_:&mut Window,_:&mut Context<Self>){self.group=Some(group);}fn panel_name(&self)->&'static str{"PdJavaScriptConsole"}fn closable(&self,_:&App)->bool{false}}
impl Panel for JavaScriptConsole{
    fn title(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement{"JavaScript"}
    fn zoom_control(&self,_:&App)->Option<PanelControl>{Some(PanelControl::Toolbar)}
    fn dropdown_menu(&mut self,menu:menu::PopupMenu,_:&mut Window,cx:&mut Context<Self>)->menu::PopupMenu{
        let zoomed=self.zoomed;
        let panel=cx.entity().clone();
        menu.menu(if zoomed{"Zoom Out"}else{"Zoom In"},Box::new(ToggleZoom))
            .item(menu::PopupMenuItem::new("Dock").on_click(|_,_,cx|{let _=crate::control::execute("editor","dock","{\"toggle\":true}",cx);}))
            .item(menu::PopupMenuItem::new("Clear Console").on_click(move|_,_,cx|panel.update(cx,|panel,cx|{panel.clear_output(cx);})))
            .item(menu::PopupMenuItem::new("Clear Editor").on_click({let panel=cx.entity().clone();move|_,window,cx|panel.update(cx,|panel,cx|{panel.input.update(cx,|input,cx|input.set_value("",window,cx));cx.notify();})}))
    }
}
impl JavaScriptConsole{
    fn editor_changed(&mut self,editor:Entity<Editor>,cx:&mut Context<Self>){
        if self.editor!=editor{return;}
let generation=editor.read(cx).console_generation;if self.console_generation!=generation{self.console_generation=generation;self.output.clear();self.requested=false;self.running=false;}if editor.read(cx).cancel_scripts{editor.update(cx,|editor,_|editor.cancel_scripts=false);self.scheduled.borrow_mut().clear();self.generation.set(self.generation.get()+1);}
if let Some(source)=editor.read(cx).script_source_requested.clone(){editor.update(cx,|e,_|e.script_source_requested=None);self.run_source(source,cx);}
let script=editor.read(cx).script_requested.clone();let creation=script.is_some();if creation{editor.update(cx,|e,_|{e.script_requested=None;});let source={crate::patch_script::read(&editor.read(cx).patch,script.as_deref().unwrap()).unwrap_or_else(||"throw new Error('Missing embedded JavaScript text buffer');".into())};self.run_source(source,cx);}cx.notify();
    }
    fn bind_editor(&mut self,editor:Entity<Editor>,cx:&mut Context<Self>){
        if self.editor==editor{return;}
        self.scheduled.borrow_mut().clear();self.generation.set(self.generation.get().wrapping_add(1));self.editor=editor.clone();self.console_generation=u64::MAX;
        self.editor_observer=Some(cx.observe(&editor,|panel,editor,cx|panel.editor_changed(editor,cx)));
        self.editor_changed(editor,cx);cx.notify();
    }
    fn clear_output(&mut self,cx:&mut Context<Self>){
        self.output.clear();self.requested=false;
        self.editor.update(cx,|editor,cx|{editor.script_logs.clear();cx.notify();});

        cx.notify();
    }

    fn run(&mut self,cx:&mut Context<Self>){
        let source=self.input.read(cx).value().to_string();
        self.run_source(source,cx);
    }
    fn run_source(&mut self,source:String,cx:&mut Context<Self>){
        self.pending_source=Some(source.clone());
        self.scheduled.borrow_mut().clear();let scheduled=self.scheduled.clone();
        self.generation.set(self.generation.get()+1);let generation=self.generation.clone();let run_id=generation.get();
        #[cfg(target_family="wasm")]
        {if let Err(error)=self.editor.read(cx).host_bridge.dispatch("script",&source){self.output.push(error);}}
        #[cfg(all(feature="native-host",not(target_family="wasm")))]
        {self.running=true;let editor=self.editor.clone();cx.spawn(async move|panel,cx|{if generation.get()!=run_id{return;}let host_cx=cx.clone();let result=crate::native_js::run(&source,move|command,argument|host_cx.update(|cx|{if !matches!(command,"schedule-message"|"schedule-command"){
            let result=crate::control::execute("editor",command,argument,cx);
            // A script may replace the document and then schedule messages for
            // the new graph. Discard its old timers now, before the observer
            // can cancel the new timers along with the previous document.
            if command=="load" && result.is_ok() && editor.read(cx).cancel_scripts {
                scheduled.borrow_mut().clear();
                editor.update(cx,|e,_|e.cancel_scripts=false);
            }
            return result;
        }editor.update(cx,|e,cx|match command{"schedule-message"=>{let mut value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;let delay=value["delay"].as_u64().filter(|v|*v<=60000).ok_or("Delay must be 0..60000 ms")?;value.as_object_mut().unwrap().remove("delay");let host=e.host_bridge.clone();let generation=generation.clone();let timer=cx.background_executor().timer(std::time::Duration::from_millis(delay));scheduled.borrow_mut().push(cx.spawn(async move|_,_|{timer.await;if generation.get()!=run_id{return;}let _=host.dispatch("message",&value.to_string());}));Ok(String::new())},"schedule-command"=>{
            let value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;let delay=value["delay"].as_u64().filter(|v|*v<=60000).ok_or("Delay must be 0..60000 ms")?;
            let command=value["command"].as_str().filter(|c|matches!(*c,"sidebar"|"status"|"chrome"|"dock"|"menu"|"catalog"|"help"|"canvas-view"|"agent-pointer"|"session")).ok_or("Unsupported scheduled UI command")?.to_owned();let argument=value["argument"].as_str().unwrap_or("").to_owned();
            let generation=generation.clone();let timer=cx.background_executor().timer(std::time::Duration::from_millis(delay));scheduled.borrow_mut().push(cx.spawn(async move|_,cx|{timer.await;if generation.get()!=run_id{return;}let _=cx.update(|cx|crate::control::execute("editor",&command,&argument,cx));}));Ok(String::new())
        },"start"|"stop"=>{e.host(command,cx);Ok(String::new())},"message"=>{e.host_bridge.dispatch("message",argument)?;Ok(String::new())},_=>e.command(command,argument,cx)})}).map_err(|e|e.to_string()));let _=panel.update(cx,|panel,cx|{if panel.generation.get()!=run_id{return;}panel.running=false;match result{Ok(lines)=>{if !lines.is_empty(){panel.output_revision=panel.output_revision.wrapping_add(1);}panel.output.extend(lines);},Err(error)=>{panel.output_revision=panel.output_revision.wrapping_add(1);panel.output.push(error);}}if panel.output.len()>200{panel.output.drain(..panel.output.len()-200);}cx.notify();});}).detach();}
        #[cfg(all(not(feature="native-host"),not(target_family="wasm")))]
        self.output.push("Enable native-host to run the native JavaScript console.".into());
        cx.notify();
    }
}
impl Render for JavaScriptConsole{
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
        if let Some(source)=self.pending_source.take(){self.input.update(cx,|input,cx|input.set_value(source,window,cx));}
        let revision=self.output_revision.wrapping_add(self.editor.read(cx).script_revision);
        if self.tail_revision!=revision{self.tail_revision=revision;self.output_text.update(cx,|output,cx|output.set_scroll_y_f64(-1e12,cx));}
        #[allow(unused_mut)] let mut text=self.output.join("\n");
        #[cfg(target_family="wasm")]
        {let logs=self.editor.read(cx).script_logs.iter().rev().take(200).rev().cloned().collect::<Vec<_>>().join("\n");if !logs.is_empty(){if !text.is_empty(){text.push('\n');}text.push_str(&logs);}}
        if self.output_text.read(cx).value().as_str()!=text{self.output_text.update(cx,|output,cx|{output.set_value(text,window,cx);output.set_scroll_y_f64(-1e12,cx);});}
        div().v_flex().size_full().min_h_0().p_2().gap_1()
        .child(div().id("javascript-toolbar").h_flex().overflow_x_scroll().flex_shrink_0().gap_2().items_center()
            .child(Button::new("run-js").label(if self.running{"Runningâ€¦"}else{"Run JavaScript"}).small().disabled(self.running).on_click(cx.listener(|e,_,_,cx|e.run(cx))))
            .child(Button::new("inspect-js").label("Inspect example").small().on_click(cx.listener(|e,_,w,cx|{e.input.update(cx,|input,cx|input.set_value(include_str!("console-inspect.js"),w,cx));})))
            .child(Button::new("tone-js").label("Demo example").small().on_click(cx.listener(|e,_,w,cx|{e.input.update(cx,|input,cx|input.set_value(include_str!("console-tone.js"),w,cx));})))
            .child(Button::new("patch-script").label("Onload script").small().on_click(cx.listener(|e,_,w,cx|{match crate::patch_script::read(&e.editor.read(cx).patch,"onload"){Some(source)=>{e.script_name="onload".into();e.input.update(cx,|input,cx|input.set_value(source,w,cx));},None=>e.output.push("This patch has no embedded script.".into())}cx.notify();})))
            .child(Button::new("onbang-script").label("Onbang script").small().on_click(cx.listener(|e,_,w,cx|{if let Some(source)=crate::patch_script::read(&e.editor.read(cx).patch,"onbang"){e.script_name="onbang".into();e.input.update(cx,|input,cx|input.set_value(source,w,cx));}else{e.output.push("No embedded onbang script.".into());}cx.notify();})))
            .child(Button::new("save-patch-script").label("Save script to patch").small().on_click(cx.listener(|e,_,_,cx|{let source=e.input.read(cx).value().to_string();let result=e.editor.update(cx,|editor,cx|editor.command("save-patch-script",&serde_json::json!({"name":e.script_name,"source":source}).to_string(),cx));e.output.push(match result{Ok(_)=>"Script saved in patch. Save .pd to keep it on disk.".into(),Err(error)=>error});cx.notify();})))
            .child(Button::new("clear-js").label("Clear Console").small().on_click(cx.listener(|e,_,_,cx|{e.clear_output(cx);}))))
        .child(Textarea::new(&self.input).w_full().flex_1().min_h(px(60.)))
        .child(div().id("javascript-output").h(px(52.)).flex_shrink_0().font_family("JetBrains Mono").text_size(px(12.))
            .child(Textarea::new(&self.output_text).readonly(true).bordered(false).appearance(false).size_full()))
    }
}

#[cfg(all(feature = "shell", not(target_family = "wasm")))]
struct ScriptPanel {
    root: Entity<gpui_shell::ShellRoot>,
    focus: FocusHandle,
}
#[cfg(all(feature = "shell", not(target_family = "wasm")))]
impl EventEmitter<PanelEvent> for ScriptPanel {}
#[cfg(all(feature = "shell", not(target_family = "wasm")))]
impl Focusable for ScriptPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
#[cfg(all(feature = "shell", not(target_family = "wasm")))]
impl BasePanel for ScriptPanel {
    fn panel_name(&self) -> &'static str {
        "PdJavaScript"
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
}
#[cfg(all(feature = "shell", not(target_family = "wasm")))]
impl Panel for ScriptPanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "GPUI Shell"
    }
}
#[cfg(all(feature = "shell", not(target_family = "wasm")))]
impl Render for ScriptPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.root.clone())
    }
}

#[derive(Action, Clone, PartialEq, Eq, serde::Deserialize)]
#[action(namespace = pd, no_json)]
pub struct PdMenuAction {
    pub(crate) command: String,
}

fn pd_menus(state: (bool, bool, bool, bool, bool), shown: &[(&str,bool)]) -> Vec<OwnedMenu> {
    let (undo, redo, selected, edit, parent) = state;
    let item = |label: &'static str, command: &str, enabled: bool| {
        MenuItem::action(
            label,
            PdMenuAction {
                command: command.into(),
            },
        )
        .disabled(!enabled)
    };
    let menu = |name: &'static str, items| {
        Menu {
            name: name.into(),
            items,
            disabled: false,
        }
        .owned()
    };
    vec![
        menu(
            "File",
            vec![
                item("New", "new", true),
                item("Openâ€¦", "open", true),
                MenuItem::Separator,
                item("Save", "save", true),
                item("Save Patch Folder…", "save-patch-folder", true),
                item("New Group", "new-group", true),
                item("Add Patch to Group", "add-to-group", true),
                item("Duplicate Group Instance", "duplicate-group-instance", true),
                item("Save Group…", "save-group", true),
                item("Export Group…", "export-group", true),
                item("Open Group…", "open-group", true),
                item("Save Arrangement…", "save-arrangement", true),
                item("Open Arrangement…", "open-arrangement", true),
                item("Save Asâ€¦", "save", true),
                MenuItem::Separator,
                item("Quit", "quit", true),
            ],
        ),
        menu(
            "Edit",
            vec![
                item("Undo", "undo", undo),
                item("Redo", "redo", redo),
                MenuItem::Separator,
                item("Cut", "cut", edit && selected),
                item("Copy", "copy", selected),
                item("Paste", "paste", edit),
                item("Paste Replace", "", false),
                MenuItem::Separator,
                item("Select All", "select-all", edit),
                MenuItem::Separator,
                item("Duplicate", "duplicate", edit && selected),
                item("Tidy Up", "tidy", edit && selected),
                item(
                    "(Dis)Connect Selection",
                    "connect-selection",
                    edit && selected,
                ),
                item("Triggerize", "triggerize", edit && selected),
                MenuItem::Separator,
                item("Fit", "toggle-fit", true),
                item("Zoom In", "zoom-in", true),
                item("Zoom Out", "zoom-out", true),
                item("Reset Zoom", "zoom-reset", true),
                MenuItem::Separator,
                item("Clear Console", "clear-console", true),
                MenuItem::Separator,
                item("Edit Mode", "edit-mode", true).checked(edit),
            ],
        ),
        menu(
            "Put",
            vec![
                item("Object", "put:1", true),
                item("Message", "put:2", true),
                item("Number", "put:3", true),
                item("List", "put:4", true),
                item("Symbol", "put:symbol", true),
                item("Comment", "put:5", true),
                item("Array", "put:a", true),
                MenuItem::Separator,
                item("Bang", "put:b", true),
                item("Toggle", "put:t", true),
                item("Number2", "put:n", true),
                item("Vslider", "put:v", true),
                item("Hslider", "put:j", true),
                item("Vradio", "put:d", true),
                item("Hradio", "put:i", true),
                item("VU Meter", "put:u", true),
                item("Canvas", "put:c", true),
                MenuItem::Separator,
                item("Scalar", "", false),
            ],
        ),
        menu(
            "Find",
            vec![
                item("Findâ€¦", "find", true),
                item("Find Again", "find-next", true),
                item("Find Last Error", "", false),
            ],
        ),
        menu("Window", {
            let mut rows=vec![
                ("Assistant","assistant-panel",true),("Close Subwindows","root",parent),
                ("Dock","toggle-dock",true),("Document Toolbar","document-toolbar",true),
                ("Floating VU monitor","monitor",true),("JavaScript Console","javascript",true),
                ("MCP","mcp-panel",crate::mcp_panel_available()),("Menu","menu",true),("Parent Window","parent",parent),
                ("Pd Window","console",true),("Sidebar","sidebar",true),("Source","source-panel",true),("Statusbar","statusbar",true),
            ];
            rows.sort_by_key(|row|row.0.to_lowercase());
            rows.into_iter().map(|(label,command,enabled)|item(label,command,enabled).checked(shown.iter().any(|(key,value)|*key==command&&*value))).collect()
        }),
        menu(
            "Media",
            vec![
                item("DSP On", "start", true),
                item("DSP Off", "stop", true),
                MenuItem::Separator,
                item("Audio Settingsâ€¦", "", false),
                item("MIDI Settingsâ€¦", "", false),
            ],
        ),
        menu(
            "Tools",
            vec![item("Settings...", "settings", true), item("Record Interactions", "record-interactions", true), item("Stop Recording", "stop-recording", true), item("Copy Interaction Log", "copy-interactions", true), item("Clear Interaction Log", "clear-interactions", true), item("Load Meter", "", false), item("Messageâ€¦", "", false)],
        ),
        menu(
            "Help",
            vec![
                item("Catalog", "catalog-view", true).checked(shown.iter().any(|(key,value)|*key=="catalog-view"&&*value)),
                item("HTML Manualâ€¦", "manual", true),
                item("List of Objectsâ€¦", "objects", true),
                item("puredata.info", "website", true),
            ],
        ),
    ]
}

pub struct Workspace {
    group:Option<group_io::State>,
    arrangement_pending:Option<arrangement_io::Pending>,
    #[cfg(test)]assistant_geometry_scans:usize,
    assistant_float:Option<Entity<crate::floating_assistant::Floating>>,sidebar_content_bottom:std::rc::Rc<std::cell::Cell<f32>>,assistant_auto:Option<[f32;4]>,assistant_layout_key:u64,
    assistant_canvas:u64,scratch_dismissed:bool,session_dismissed:bool,empty_catalog:bool,
    split_selection_explicit:bool,session_keys:Vec<u64>,session_source:String,scratch_template:String,session_materialized:std::collections::BTreeMap<(u64,u64),u64>,
    document_area:Entity<crate::split_view::DocumentArea>,pending_toc_drop:Option<(String,u64,String)>,
    split_focus:Option<u64>,split_focus_request:Option<String>,split_activate_request:Option<String>,split_size:[f32;2],split_fit:std::collections::BTreeMap<u64,u8>,split_multi:bool,split_hosts:Rc<crate::split_view::Hosts>,split_panes:Vec<crate::split_view::Pane>,split_selection:crate::split_view::Selection,split_visible:Vec<u64>,split_layout:Option<crate::split_view::Layout>,split_loading:Option<String>,split_queue:std::collections::VecDeque<String>,split_next:u64,
    pub(crate) assist_assets:Vec<crate::assist_assets::Asset>,
    focus:FocusHandle,
    rendered_help_catalog_open:bool,
    monitor:Entity<crate::monitor::VuMonitor>,
    monitor_visible:bool,
    menu_visible:bool,
    pub(crate) window_mode:crate::window_mode::WindowMode,
    document_header_visible:Rc<std::cell::Cell<bool>>,
    menu_extensions:Vec<OwnedMenu>,
    editor: Entity<Editor>,
    menu_bar: Entity<crate::menu_bar::PdMenuBar>,
    window_menu_state: Vec<(&'static str,bool)>,
    menu_state: (bool, bool, bool, bool, bool),
    help_catalog:Entity<crate::help_catalog::HelpCatalog>,
    help_catalog_open:bool,
    help_playback:crate::help_playback::Playback,
    help_pending:Option<(String,u64,web_time::Instant,bool)>,
    help_audition:Option<serde_json::Value>,
    last_help_result:Option<serde_json::Value>,
    help_search:Entity<combobox::ComboboxState<crate::help_search::HelpDelegate>>,
    dock: Entity<DockArea>,
    _skin: Rc<DockSkin>,
    sidebar:crate::workspace_ui::SidebarState,
    sidebar_drag_start:Rc<std::cell::Cell<f32>>,
    toc_selected:Option<String>,toc_generation:u64,toc_revision:u64,toc_versions:std::collections::BTreeMap<String,u64>,toc_path:Vec<String>,toc_reveal:Rc<std::cell::Cell<u8>>,
    status:crate::workspace_ui::StatusState,
    statusbar_visible:bool,
    dock_visible:bool,
    pending_dock:Option<(Option<String>,bool)>,
    demo_dock_restore:Option<f32>,
    dock_explicit:bool,
    ui_targets:crate::virtual_pointer::Targets,ui_prepared:Option<(String,String)>,window_pointer:Option<(f32,f32,bool)>,user_pointer:Option<serde_json::Value>,user_pointer_sample:Option<web_time::Instant>,window_size:[f32;2],toc_prepared:Option<String>,
    dock_open:bool,dock_selected:String,dock_height:f32,dock_progress:f32,dock_applied:f32,
    last_pd_output:(u64,u64,usize,String),last_js_output:(u64,u64,usize,String),
    source:Entity<SourcePanel>,
    pub(crate) assistant_panel:Entity<crate::assistant_panel::AssistantPanel>,
    mcp_panel:Entity<crate::mcp_panel::McpPanel>,
    console: Entity<Console>,
    script:Entity<JavaScriptConsole>,
    examples: Vec<crate::library::Example>,
    #[cfg(all(feature = "shell", not(target_family = "wasm")))]
    _shell: Option<(Rc<gpui_shell::ShellRuntime>, Entity<gpui_shell::ShellRoot>)>,
}
impl Workspace {
    fn ensure_session_document(&mut self,keys:&[u64],window:&mut Window,cx:&mut Context<Self>)->Result<(),String>{
        if self.session_dismissed{return Ok(());}
        use crate::split_view::ASSISTANT_SESSION;
        let mut keys=keys.iter().copied().filter(|key|*key!=ASSISTANT_SESSION).collect::<Vec<_>>();
        if keys.is_empty(){return Ok(());}
        if keys.len()<2&&self.session_source.is_empty(){return Ok(());}
        self.ensure_assistant_scratch(window,cx)?;
        for pane in &self.split_panes{if pane.loaded&&pane.key!=ASSISTANT_SESSION&&!keys.contains(&pane.key){keys.push(pane.key);}}
        if self.session_keys==keys&&!self.session_source.is_empty(){return Ok(());}
        let channels=keys.iter().filter_map(|key|self.split_panes.iter().find(|p|p.key==*key).map(|p|(*key,p.editor.read(cx).save_name(),p.host.gain.get(),p.host.muted.get()))).collect::<Vec<_>>();
        let request=serde_json::json!({"action":"ensure","documents":channels.iter().filter(|(key,_,_,_)|*key<ASSISTANT_SESSION).map(|(key,name,_,_)|serde_json::json!({"key":key,"name":name})).collect::<Vec<_>>()});
        let routes=if let Some(state)=self.split_hosts.base.session_audio_routes(&request.to_string())?{
            let state:serde_json::Value=serde_json::from_str(&state).map_err(|e|e.to_string())?;serde_json::from_value::<Vec<crate::session_document::AudioRoute>>(state["routes"].clone()).map_err(|e|e.to_string())?
        }else{Vec::new()};
        let scratch=self.split_panes.iter().find(|p|p.key==crate::split_view::ASSISTANT_SCRATCH).unwrap().editor.clone();
        let old=scratch.read(cx).patch.source();
        if self.scratch_template.is_empty()&&crate::session_document::same_structure(&old,&crate::session_document::scratch_with_routes(&crate::session_document::scratch_source(),&routes)?){self.scratch_template=old.clone();}
        let updated=crate::session_document::scratch_with_routes(&old,&routes)?;
        if old!=updated{
            let generated=crate::session_document::same_structure(&old,&self.scratch_template)||crate::session_document::same_structure(&old,&crate::session_document::legacy_scratch_source());
            scratch.update(cx,|e,cx|{let dirty=e.dirty;let conversation=e.assistant_document.clone();e.command("load",&updated,cx)?;e.document_name="Scratch.pd".into();e.dirty=dirty;e.assistant_document=conversation;Ok::<_,String>(())})?;
            if generated{self.scratch_template=scratch.read(cx).patch.source();}
        }
        let(master,muted)=self.split_hosts.master();let source=crate::session_document::source_with_routes(&channels,master,muted,&routes);
        if let Some(pane)=self.split_panes.iter().find(|p|p.key==ASSISTANT_SESSION){
            let current=pane.editor.read(cx).patch.source();
            let updated=if crate::session_document::same_structure(&current,&self.session_source){source.clone()}else{crate::session_document::extend_edited_session(&current,&self.session_source,&channels,&routes)?};
            if current!=updated{pane.editor.update(cx,|e,cx|{let conversation=e.assistant_document.clone();let dirty=e.dirty;e.command("load",&updated,cx)?;e.document_name="Session.pd".into();e.dirty=dirty;e.assistant_document=conversation;Ok::<_,String>(())})?;}
        }else{
            let target=self.assistant_panel.read(cx).conversation_target();let mut conversation=target.read(cx).assistant_document.clone();target.update(cx,|e,_|e.assistant_document.visible=false);conversation.owner="Session.pd".into();
            let host=crate::split_view::Host::new(self.split_hosts.clone(),ASSISTANT_SESSION)?;
            let toolbar=self.editor.read(cx).toolbar_visible;
            let editor=cx.new(|cx|{let mut e=Editor::with_host(host.clone(),window,cx);e.auto_start=false;e.pane_active=false;e.shared_toolbar=true;e.workspace_overlay=true;e.content_bounded=true;e.toolbar_visible=toolbar;e});
            editor.update(cx,|e,cx|{e.command("load",&source,cx)?;e.document_name="Session.pd".into();e.assistant_document=conversation;e.host("start",cx);Ok::<_,String>(())})?;
            cx.observe(&editor,|_,_,cx|cx.notify()).detach();
            let workspace=cx.entity().downgrade();let view=cx.new(|_|crate::split_view::PanelView{key:ASSISTANT_SESSION,editor:editor.clone(),workspace,bounds:Default::default(),drop_preview:None});
            self.assistant_panel.update(cx,|p,cx|{p.conversation_editor=Some(editor.clone());cx.notify();});
            self.split_fit.insert(ASSISTANT_SESSION,3);cx.notify();
            self.split_panes.push(crate::split_view::Pane{key:ASSISTANT_SESSION,example:Some("assistant-session".into()),editor,host,view,loaded:true});
        }
        self.session_keys=keys;self.session_source=crate::model::Patch::parse(&source)?.source();Ok(())
    }
    fn session_document_items(&self,cx:&App)->Vec<(String,String,bool,u64,u64)>{
        let mut rows=Vec::new();
        for pane in &self.split_panes{for(id,name,dirty)in pane.editor.read(cx).document_items(){
            if id==1&&self.session_materialized.values().any(|key|*key==pane.key){continue;}
            let original=(pane.key,id);let target=if pane.key==crate::split_view::ASSISTANT_SESSION&&id==1{None}else{self.session_materialized.get(&original).and_then(|key|self.split_panes.iter().find(|p|p.key==*key))};
            let (key,tab,name,dirty)=if let Some(target)=target{let meta=target.editor.read(cx).document_items().into_iter().find(|(id,_,_)|*id==1).unwrap();(target.key,1,meta.1,meta.2)}else{(pane.key,id,name,dirty)};
            let selected=(!self.split_selection_explicit||!self.split_selection.ids.is_empty())&&self.split_panes.iter().find(|p|p.key==key).is_some_and(|p|(p.example.as_ref().is_some_and(|id|self.split_selection.ids.contains(id))||self.split_selection.ids.is_empty()&&self.split_visible.contains(&key))&&p.editor.read(cx).document_id()==tab);
            let reference=if pane.key==crate::split_view::ASSISTANT_SESSION&&id==1{"assistant-session".into()}else{format!("doc:{}:{}",original.0,original.1)};
            rows.push((reference,format!("{name}{}",if dirty{" *"}else{""}),selected,key,tab));
        }}rows
    }
    fn select_session_document(&mut self,reference:&str,toggle:bool,window:&mut Window,cx:&mut Context<Self>)->Result<(),String>{
        self.split_focus=None;
        if toggle&&!self.split_selection_explicit&&self.split_selection.ids.is_empty(){
            let active=self.split_active();
            if let Some(pane)=self.split_panes.iter_mut().find(|p|p.key==active){
                let tag=pane.example.clone().unwrap_or_else(||format!("doc:{}:{}",pane.key,pane.editor.read(cx).document_id()));
                pane.example=Some(tag.clone());self.split_selection.ids.push(tag);
            }
        }
        self.split_selection_explicit=true;
        let row=self.session_document_items(cx).into_iter().find(|r|r.0==reference).ok_or("Unknown session document")?;
        let(_,_,selected,mut key,tab)=row;
        let current=self.split_panes.iter().find(|p|p.key==key).unwrap();
        let current_id=current.editor.read(cx).document_id();
        if current_id!=tab&&((toggle&&self.split_visible.contains(&key))||(key==crate::split_view::ASSISTANT_SESSION&&tab!=1))&&!(key==crate::split_view::ASSISTANT_SESSION&&tab==1){
            let snapshot=current.editor.update(cx,|e,_|e.document_snapshot(tab))?;
            let origin=(key,tab);key=self.split_next;self.split_next+=1;
            let host=crate::split_view::Host::new(self.split_hosts.clone(),key)?;
            if let Some(context)=snapshot.context.as_deref(){crate::EditorHost::restore_document_context(&*host,context)?;}
            let toolbar=self.editor.read(cx).toolbar_visible;
            let editor=cx.new(|cx|{let mut e=Editor::with_host(host.clone(),window,cx);e.auto_start=false;e.shared_toolbar=true;e.workspace_overlay=true;e.pane_active=false;e.toolbar_visible=toolbar;e});
            editor.update(cx,|e,cx|{e.command("load",&snapshot.source,cx)?;e.document_name=snapshot.name;e.dirty=snapshot.dirty;e.host("start",cx);Ok::<_,String>(())})?;
            cx.observe(&editor,|_,_,cx|cx.notify()).detach();let workspace=cx.entity().downgrade();let view=cx.new(|_|crate::split_view::PanelView{key,editor:editor.clone(),workspace,bounds:Default::default(),drop_preview:None});
            self.split_panes.push(crate::split_view::Pane{key,example:Some(reference.into()),editor,host,view,loaded:true});self.session_materialized.insert(origin,key);
        }else if current_id!=tab{current.editor.update(cx,|e,cx|e.command("documents",&serde_json::json!({"action":"select","id":tab}).to_string(),cx).map(|value|{e.host("start",cx);value}))?;}
        let pane=self.split_panes.iter_mut().find(|p|p.key==key).unwrap();
        let tag=if let Some(tag)=pane.example.clone().filter(|_|current_id==tab||self.session_materialized.values().any(|v|*v==key)){tag}else{reference.into()};pane.example=Some(tag.clone());
        if toggle&&selected{self.split_selection.ids.retain(|id|id!=&tag);}else{if !toggle{self.split_selection.ids.clear();}if !self.split_selection.ids.contains(&tag){self.split_selection.ids.push(tag);}self.activate_split_pane(key,false,window,cx)?;}
        self.split_layout=None;cx.notify();Ok(())
    }
    fn request_close_document(&mut self,window:&mut Window,cx:&mut Context<Self>){self.request_close_reference(None,window,cx);}
    fn request_close_reference(&mut self,reference:Option<&str>,window:&mut Window,cx:&mut Context<Self>){
        let active=self.split_active();let tab=self.editor.read(cx).document_id();
        let Some(row)=self.session_document_items(cx).into_iter().find(|r|reference.map(|id|r.0==id).unwrap_or(r.3==active&&r.4==tab))else{return;};
        let dirty=self.split_panes.iter().find(|p|p.key==row.3).and_then(|p|p.editor.update(cx,|e,_|e.document_snapshot(row.4)).ok()).is_some_and(|s|s.dirty);
        if dirty{
            let owner=cx.entity().downgrade();let reference=row.0;let name=row.1.trim_end_matches(" *").to_owned();
            window.open_dialog(cx,move|dialog,_,_|{let owner=owner.clone();let reference=reference.clone();dialog.title("Close document?").child(format!("{name} has unsaved changes."))
                .footer(div().h_flex().gap_2()
                    .child(Button::new("cancel-document-close").label("Cancel").on_click(|_,window,cx|window.close_dialog(cx)))
                    .child(Button::new("discard-document-close").label("Close without saving").on_click(move|_,window,cx|{window.close_dialog(cx);let _=owner.update(cx,|w,cx|{if let Err(error)=w.close_session_document(Some(&reference),true,window,cx){w.split_error(error,cx);}});}))) });
        }else if let Err(error)=self.close_session_document(Some(&row.0),false,window,cx){self.split_error(error,cx);}
    }
    fn close_session_document(&mut self,reference:Option<&str>,discard:bool,window:&mut Window,cx:&mut Context<Self>)->Result<(),String>{
        let behavior=self.editor.read(cx).host_bridge.load_settings().ok().flatten().and_then(|s|crate::settings::Preferences::parse(&s).ok()).map(|p|p.last_document).unwrap_or(self.editor.read(cx).preferences.last_document);
        let active=self.split_active();let tab=self.editor.read(cx).document_id();
        let rows=self.session_document_items(cx);
        let row=rows.into_iter().find(|r|reference.map(|id|r.0==id).unwrap_or(r.3==active&&r.4==tab)).ok_or("Unknown session document")?;
        let key=row.3;let tab=row.4;
        let pane=self.split_panes.iter().find(|p|p.key==key).ok_or("Document session closed")?;
        let snapshot=pane.editor.update(cx,|e,_|e.document_snapshot(tab))?;
        if snapshot.dirty&&!discard{return Err("Document has unsaved changes; save it or set discard_changes".into());}
        if key==active&&tab==self.editor.read(cx).document_id(){self.stop_assistant(cx);}
        self.leave_help(cx);self.split_queue.clear();self.split_loading=None;
        let conversation=self.assistant_panel.read(cx).conversation_target().read(cx).assistant_document.clone();
        let origin=self.session_materialized.iter().find(|(_,target)|**target==key&&tab==1).map(|(origin,_)|*origin);
        let mut remove=Vec::new();
        for (owner,id) in std::iter::once((key,tab)).chain(origin.filter(|origin|*origin!=(key,tab))){
            if let Some(pane)=self.split_panes.iter().find(|p|p.key==owner){
                let was_active=pane.editor.read(cx).document_id()==id;let running=pane.host.local.output_levels().is_some_and(|v|v[0]>0.);let old_tag=pane.example.clone();
                let empty=pane.editor.update(cx,|e,cx|e.remove_document_tab(id,true,cx))?;
                if !empty&&was_active{
                    let tag=format!("doc:{owner}:{}",pane.editor.read(cx).document_id());
                    for selected in &mut self.split_selection.ids{if Some(&*selected)==old_tag.as_ref(){*selected=tag.clone();}}
                    if let Some(pane)=self.split_panes.iter_mut().find(|p|p.key==owner){pane.example=Some(tag);if running{pane.editor.update(cx,|e,cx|e.host("start",cx));}}
                }
                if empty{if let Some(pane)=self.split_panes.iter().find(|p|p.key==owner){let _=crate::EditorHost::dispatch(&*pane.host,"stop","");}remove.push(owner);}
            }
        }
        if key==crate::split_view::ASSISTANT_SESSION&&tab==1{self.session_dismissed=true;if let Some(pane)=self.split_panes.iter().find(|p|p.key==key){pane.host.controller.set(false);}}
        self.session_materialized.retain(|source,target|Some(*source)!=origin&&*target!=key&&!remove.contains(&source.0)&&!remove.contains(target));
        if let Some(group)=&mut self.group{group.members.retain(|m|!(m.key==key&&m.tab==tab)&&!remove.contains(&m.key));}
        self.split_panes.retain(|p|!remove.contains(&p.key));if remove.contains(&crate::split_view::ASSISTANT_SCRATCH){self.scratch_dismissed=true;}
        let has_user_documents=self.split_panes.iter().any(|p|p.editor.read(cx).document_items().iter().any(|(id,_,_)|(p.key!=crate::split_view::ASSISTANT_SESSION||*id!=1)&&(p.key!=crate::split_view::ASSISTANT_SCRATCH||p.editor.read(cx).dirty||(!p.editor.read(cx).patch.nodes.is_empty()&&!crate::session_document::same_structure(&p.editor.read(cx).patch.source(),&self.scratch_template)))));
        if !has_user_documents{
            for pane in &self.split_panes{let _=crate::EditorHost::dispatch(&*pane.host,"stop","");}
            self.split_panes.clear();self.session_materialized.clear();self.session_source.clear();self.session_keys.clear();self.session_dismissed=true;self.scratch_dismissed=true;
            let key=self.split_next;self.split_next+=1;let host=crate::split_view::Host::new(self.split_hosts.clone(),key)?;
            let editor=cx.new(|cx|{let mut e=Editor::with_host(host.clone(),window,cx);e.auto_start=false;e.shared_toolbar=true;e.workspace_overlay=true;e.pane_active=false;e});
            editor.update(cx,|e,cx|{e.initialize_blank(cx)})?;
            cx.observe(&editor,|_,_,cx|cx.notify()).detach();let workspace=cx.entity().downgrade();let view=cx.new(|_|crate::split_view::PanelView{key,editor:editor.clone(),workspace,bounds:Default::default(),drop_preview:None});
            self.split_panes.push(crate::split_view::Pane{key,example:Some(format!("doc:{key}:1")),editor,host,view,loaded:true});
        }
        let remaining=self.session_document_items(cx);
        let next=remaining.iter().find(|r|r.2&&r.3!=key).or_else(||remaining.iter().find(|r|r.3==key&&self.split_panes.iter().find(|p|p.key==key).is_some_and(|p|p.editor.read(cx).document_id()==r.4))).or_else(||remaining.first()).ok_or("No fallback document")?.clone();
        self.split_selection.ids.retain(|tag|self.split_panes.iter().any(|p|p.example.as_ref()==Some(tag)&&p.editor.read(cx).document_items().iter().any(|(id,_,_)|remaining.iter().any(|r|r.3==p.key&&r.4==*id))));
        if !has_user_documents{self.split_selection.ids.clear();}
        let next_tag={let pane=self.split_panes.iter_mut().find(|p|p.key==next.3).unwrap();let tag=pane.example.clone().unwrap_or_else(||next.0.clone());pane.example=Some(tag.clone());tag};
        if self.split_selection.ids.is_empty(){self.split_selection.ids.push(next_tag);}
        if let Some(pane)=self.split_panes.iter().find(|p|p.key==next.3){if pane.editor.read(cx).document_id()!=next.4{pane.editor.update(cx,|e,cx|e.command("documents",&serde_json::json!({"action":"select","id":next.4}).to_string(),cx))?;}}
        self.split_selection_explicit=true;self.split_layout=None;
        // The previously active editor may have been removed, so force endpoint rebinding.
        self.split_hosts.active.set(u64::MAX);self.activate_split_pane(next.3,false,window,cx)?;
        if self.session_dismissed||!self.split_panes.iter().any(|p|p.key==crate::split_view::ASSISTANT_SESSION){
            self.assistant_panel.update(cx,|p,cx|{p.conversation_editor=None;cx.notify();});
            self.editor.update(cx,|e,_|{let mut conversation=conversation;conversation.owner=e.document_name.clone();e.assistant_document=conversation;});
        }
        if !has_user_documents{self.help_catalog_open=behavior.catalog();self.empty_catalog=behavior.catalog()&&behavior.blank();let _=self.editor.read(cx).host_bridge.dispatch("help-catalog-view",if behavior.catalog(){"true"}else{"false"});}
        cx.notify();Ok(())
    }
    pub(crate) fn focus_document(&mut self,key:u64,window:&mut Window,cx:&mut Context<Self>)->Result<(),String>{
        let pane=self.split_panes.iter_mut().find(|p|p.key==key).ok_or("Unknown document")?;
        let tag=pane.example.clone().unwrap_or_else(||format!("doc:{key}:{}",pane.editor.read(cx).document_id()));pane.example=Some(tag.clone());
        if !self.split_selection.ids.contains(&tag){self.split_selection.ids.push(tag);}
        self.split_focus=Some(key);self.split_layout=None;self.activate_split_pane(key,false,window,cx)?;cx.notify();Ok(())
    }
    fn focus_toc_document(&mut self,id:&str,window:&mut Window,cx:&mut Context<Self>)->Result<(),String>{
        if let Some(key)=self.split_panes.iter().find(|p|p.example.as_deref()==Some(id)&&p.loaded).map(|p|p.key){return self.focus_document(key,window,cx);}
        if !self.split_selection.ids.iter().any(|s|s==id){self.select_toc(id,true,false,cx)?;}
        self.split_focus_request=Some(id.into());cx.notify();Ok(())
    }
    fn shared_document_header(&mut self,window:&mut Window,cx:&mut Context<Self>)->AnyElement{
        use gpui_kit::component::{button::DropdownButton,menu::PopupMenuItem};
        let rows=self.session_document_items(cx);let tabs=rows.clone();let tab_owner=cx.entity().downgrade();let active=self.split_active();let active_tab=self.editor.read(cx).document_id();let owner=cx.entity().downgrade();let multiple=self.split_multi;
        let title=if self.split_visible.len()>1{self.group.as_ref().map(|g|format!("{} · {} instances",g.name,g.members.len())).unwrap_or_else(||format!("{} documents",self.split_visible.len()))}else{self.editor.read(cx).save_name()};let _=window;
        div().id("session-document-header").flex_shrink_0().h_flex().border_b_1().border_color(cx.theme().border)
            .child(DropdownButton::new("session-documents").menu_accessibility_label("Select documents").button(Button::new("session-active-tab").label(title).ghost().on_click(cx.listener(|w,event:&ClickEvent,window,cx|{if event.click_count()>=2{let _=w.focus_document(w.split_active(),window,cx);}})))
                .dropdown_menu(move|mut menu,_,menu_cx|{let toggle=owner.clone();menu=menu.item(PopupMenuItem::new("Select multiple").checked(multiple).on_click(move|_,_,cx|{let _=toggle.update(cx,|w,cx|{w.split_multi=!w.split_multi;cx.notify();});}));
                    for(reference,label,selected,_,_)in &rows{
                        let row_owner=owner.clone();let row_reference=reference.clone();let popup=menu_cx.entity().downgrade();
                        let render_owner=owner.clone();let render_reference=reference.clone();let render_label=label.clone();let selected=*selected;
                        menu=menu.item(PopupMenuItem::element(move|_,_|{
                            let check_owner=render_owner.clone();let close_owner=render_owner.clone();let check_ref=render_reference.clone();let close_ref=render_reference.clone();let check_popup=popup.clone();let close_popup=popup.clone();
                            div().h_flex().items_center().gap_1().min_w_0().flex_1()
                                .child(gpui_kit::component::checkbox::Checkbox::new(SharedString::from(format!("select-document-{check_ref}"))).checked(selected).on_click(move|_,window,cx|{cx.stop_propagation();let _=check_popup.update(cx,|_,cx|cx.emit(DismissEvent));let _=check_owner.update(cx,|w,cx|{if let Err(error)=w.select_session_document(&check_ref,w.split_multi,window,cx){w.split_error(error,cx);}});}))
                                .child(Button::new(SharedString::from(format!("close-document-{close_ref}"))).icon(IconName::Close).ghost().xsmall().tooltip(format!("Close {}",render_label)).on_mouse_down(MouseButton::Left,|_,_,cx|cx.stop_propagation()).on_click(move|_,window,cx|{cx.stop_propagation();let _=close_popup.update(cx,|_,cx|cx.emit(DismissEvent));let _=close_owner.update(cx,|w,cx|w.request_close_reference(Some(&close_ref),window,cx));}))
                                .child(div().flex_1().min_w_0().text_ellipsis().child(render_label.clone()))
                        }).accessibility_label(label.clone()).on_click(move|_,window,cx|{let _=row_owner.update(cx,|w,cx|{if let Err(error)=w.select_session_document(&row_reference,w.split_multi,window,cx){w.split_error(error,cx);}});}));
                    }menu
                }))
            .when(self.split_visible.len()<=1,|d|d.child(div().id("open-document-tabs").h_flex().flex_1().min_w_0().overflow_x_scroll().children(tabs.into_iter().map(|(reference,label,_,key,tab)|{
                let owner=tab_owner.clone();Button::new(SharedString::from(format!("open-document-tab-{reference}"))).label(label).ghost().small().when(key==active&&tab==active_tab,|b|b.font_bold()).on_click(move|_,window,cx|{let _=owner.update(cx,|w,cx|{if let Err(error)=w.select_session_document(&reference,false,window,cx){w.split_error(error,cx);}});})
            }))))
            .when(self.split_focus.is_some(),|d|d.child(Button::new("all-session-documents").label("All documents").ghost().small().on_click(cx.listener(|w,_,_,cx|{w.split_focus=None;w.split_layout=None;cx.notify();}))))
            .child(Button::new("close-session-document").icon(IconName::Close).ghost().small().tooltip("Close document").on_click(cx.listener(|w,_,window,cx|w.request_close_document(window,cx))))
            .into_any_element()
    }
    pub(crate) fn focused_overview(&self,window:&Window,cx:&Context<Self>)->Option<AnyElement>{
        self.split_focus?;let percent=self.editor.read(cx).preferences.focused_overview_percent;if percent==0{return None;}
        let panes=self.split_panes.iter().filter(|p|p.loaded&&p.example.as_ref().is_some_and(|id|self.split_selection.ids.contains(id))).collect::<Vec<_>>();if panes.len()<2{return None;}
        let height=(f32::from(window.viewport_size().height)*percent as f32/100.).max(48.);
        let width=(f32::from(window.viewport_size().width)-if self.sidebar.visible{self.sidebar.width}else{0.})/panes.len()as f32;
        let owner=cx.entity().downgrade();
        Some(div().id("focused-split-overview").h(px(height)).flex_shrink_0().h_flex().overflow_hidden().border_t_1().border_color(cx.theme().border)
            .children(panes.into_iter().map(|pane|{let key=pane.key;let owner=owner.clone();let header_owner=owner.clone();let editor=pane.editor.read(cx);
                div().id(SharedString::from(format!("overview-card-{key}"))).role(Role::Button).aria_label(format!("Focus {}",editor.save_name())).flex_1().min_w_0().h_full().v_flex().border_1().border_color(if self.split_focus==Some(key){rgb(0x4185cd).into()}else{cx.theme().border}).cursor_pointer()
                    .on_click(move|_,window,cx|{let _=owner.update(cx,|w,cx|{let _=w.focus_document(key,window,cx);});})
                    .child(Button::new(SharedString::from(format!("overview-document-{key}"))).label(editor.save_name()).ghost().small().on_click(move|_,window,cx|{cx.stop_propagation();let _=header_owner.update(cx,|w,cx|{let _=w.focus_document(key,window,cx);});}))
                    .child(div().flex_1().min_h_0().child(editor.overview_preview(width,height-22.)))
            })).into_any_element())
    }
    fn return_scratch_to_overlay(&mut self,window:&mut Window,cx:&mut Context<Self>)->Result<(),String>{
        self.assistant_canvas=crate::split_view::ASSISTANT_SCRATCH;self.scratch_dismissed=false;self.ensure_assistant_scratch(window,cx)?;
        let scratch=crate::split_view::ASSISTANT_SCRATCH;
        let tags=self.split_panes.iter().filter(|p|p.key==scratch||p.key==crate::split_view::ASSISTANT_SESSION).filter_map(|p|p.example.clone()).collect::<Vec<_>>();
        self.split_selection.ids.retain(|id|!tags.contains(id));
        if self.split_selection.ids.is_empty(){
            if let Some(pane)=self.split_panes.iter_mut().find(|p|p.key!=scratch&&p.key!=crate::split_view::ASSISTANT_SESSION&&p.loaded){
                let tag=pane.example.get_or_insert_with(||format!("doc:{}:{}",pane.key,pane.editor.read(cx).document_id()));
                self.split_selection.ids.push(tag.clone());
            }
        }
        if self.split_focus.is_some_and(|key|key==scratch||key==crate::split_view::ASSISTANT_SESSION){self.split_focus=None;}self.split_layout=None;
        self.assistant_panel.update(cx,|panel,cx|panel.show_overlay(cx));cx.notify();Ok(())
    }
    fn ensure_assistant_scratch(&mut self,window:&mut Window,cx:&mut Context<Self>)->Result<Entity<Editor>,String>{
        let key=crate::split_view::ASSISTANT_SCRATCH;
        if let Some(pane)=self.split_panes.iter().find(|p|p.key==key){return Ok(pane.editor.clone());}
        let host=crate::split_view::Host::new(self.split_hosts.clone(),key)?;
        let editor=cx.new(|cx|{let mut e=Editor::with_host(host.clone(),window,cx);e.auto_start=false;e.shared_toolbar=true;e.workspace_overlay=true;e.content_bounded=true;e.pane_active=false;e});
        editor.update(cx,|e,cx|{e.command("load",&crate::session_document::scratch_source(),cx)?;e.document_name="Scratch.pd".into();e.host("start",cx);Ok::<_,String>(())})?;
        self.scratch_template=editor.read(cx).patch.source();
        cx.observe(&editor,|_,_,cx|cx.notify()).detach();let workspace=cx.entity().downgrade();let view=cx.new(|_|crate::split_view::PanelView{key,editor:editor.clone(),workspace,bounds:Default::default(),drop_preview:None});
        self.split_panes.push(crate::split_view::Pane{key,example:Some("assistant-scratch".into()),editor:editor.clone(),host,view,loaded:true});Ok(editor)
    }
    fn session_overlay(&mut self,window:&mut Window,cx:&mut Context<Self>)->Option<AnyElement>{
        let chat=self.assistant_panel.read(cx).conversation_target();if !chat.read(cx).assistant_document.visible{for pane in &self.split_panes{pane.editor.update(cx,|e,_|e.set_overlay_view(false));}return None;}
        if let Some(panel)=self.assistant_float.as_ref().filter(|p|p.read(cx).moving()){return Some(panel.clone().into_any_element());}
        #[cfg(test)]{self.assistant_geometry_scans+=1;}
        let controls=if self.assistant_canvas==crate::split_view::ASSISTANT_SESSION{self.split_panes.iter().find(|p|p.key==self.assistant_canvas&&!self.split_visible.contains(&p.key)).map(|p|p.editor.clone())}else if self.scratch_dismissed{None}else{match self.ensure_assistant_scratch(window,cx){Ok(editor) if !self.split_visible.contains(&crate::split_view::ASSISTANT_SCRATCH)=>Some(editor),Ok(_)=>None,Err(error)=>{self.split_error(error,cx);None}}};
        for pane in &self.split_panes{let overlay=controls.as_ref()==Some(&pane.editor);pane.editor.update(cx,|e,_|e.set_overlay_view(overlay));}
        let size=window.viewport_size();let view=[8.,32.,(f32::from(size.width)-16.).max(180.),(f32::from(size.height)-64.).max(140.)];
        let mut objects=Vec::new();let mut wires=Vec::new();let mut content_top=view[1];
        for pane in self.split_panes.iter().filter(|p|self.split_visible.contains(&p.key)){
            let e=pane.editor.read(cx);let(o,w)=e.overlay_occupancy();objects.extend(o);wires.extend(w);
            let state=e.agent_pointer_state();content_top=content_top.max(state["viewport"]["origin"][1].as_f64().unwrap_or(view[1]as f64)as f32);
        }
        let sidebar=if self.sidebar.visible{self.sidebar.width}else{0.};
        if sidebar>0.{let bottom=self.sidebar_content_bottom.get();objects.push([0.,view[1],sidebar,if bottom>0.{(bottom-view[1]).max(0.)}else{view[3]}]);}
        objects.push([sidebar,view[1],view[2],(content_top-view[1]).max(0.)]);
        if self.dock_open{objects.push([sidebar,f32::from(size.height)-self.dock_height,view[2],self.dock_height]);}
        if self.monitor_visible{if let Some(r)=*crate::MONITOR_REGION.lock().unwrap(){objects.push(r);}}
        let document_view=[sidebar.max(view[0]),content_top.max(view[1]),(view[0]+view[2]-sidebar.max(view[0])).max(0.),(view[1]+view[3]-content_top.max(view[1])-if self.dock_open{self.dock_height}else{0.}).max(0.)];
        let anchor=self.split_panes.iter().find(|p|p.key==self.split_active()&&self.split_visible.contains(&p.key)).or_else(||self.split_panes.iter().find(|p|self.split_visible.contains(&p.key))).and_then(|p|p.view.read(cx).bounds.get()).unwrap_or(document_view);
        use std::hash::{Hash,Hasher};let mut hash=std::collections::hash_map::DefaultHasher::new();
        for value in document_view.iter().chain(objects.iter().flatten()).chain(wires.iter().flatten().flatten()){((*value/4.).round()as i32).hash(&mut hash);}controls.is_some().hash(&mut hash);
        let key=hash.finish();if key!=self.assistant_layout_key{
            self.assistant_layout_key=key;
            self.assistant_auto=crate::tour_layout::largest_box(document_view,anchor,&objects,&wires,self.assistant_auto);
        }
        let free=crate::tour_layout::assistant_area(self.assistant_auto,crate::tour_layout::sidebar_assistant_area(view,sidebar,self.sidebar_content_bottom.get(),controls.is_some()),controls.is_some())
            .unwrap_or([view[0]+(view[2]-720.).max(0.),view[1]+(view[3]-340.).max(0.),view[2].min(720.),view[3].min(340.)]);
        let horizontal=controls.is_some()&&free[2]>=480.;
        let controls_w=if horizontal{(free[2]*0.43).min(340.)}else{free[2].min(500.)};
        let controls_h=if horizontal{(free[3]-28.).min(240.)}else{(free[3]*0.35).clamp(100.,240.)};
        let cw=if horizontal{(free[2]-controls_w-8.).min(560.)}else{free[2].min(560.)};
        let ch=(free[3]-28.-if controls.is_some()&&!horizontal{controls_h+8.}else{0.}).min(view[3]*0.65).max(if sidebar>0.&&free[0]<sidebar{200.}else{140.});
        let rect=crate::assistant_document::fit_contents([0.,0.,cw,ch],&chat.read(cx).assistant_document.rows,&chat.read(cx).assistant_document.status);
        let total=[if horizontal{rect[2]+controls_w+8.}else{rect[2].max(if controls.is_some(){controls_w}else{0.})},28.+if horizontal{rect[3].max(controls_h)}else{rect[3]+if controls.is_some(){controls_h+8.}else{0.}}];
        let revision={use std::hash::{Hash,Hasher};let state=&chat.read(cx).assistant_document;let mut h=std::collections::hash_map::DefaultHasher::new();state.rows.hash(&mut h);state.status.hash(&mut h);h.finish()};
        let content=crate::floating_assistant::Content{chat,controls,chat_size:[rect[2],rect[3]],controls_size:[controls_w,controls_h],horizontal,revision};
        let total=[total[0],total[1]];
        if let Some(panel)=&self.assistant_float{panel.update(cx,|p,cx|p.configure(content,[free[0],free[1]],total,cx));}else{self.assistant_float=Some(cx.new(|cx|crate::floating_assistant::Floating::new(content,[free[0],free[1]],total,cx)));}
        Some(self.assistant_float.clone().unwrap().into_any_element())
    }
    pub(crate) fn session_command(&mut self,argument:&str,window:&mut Window,cx:&mut Context<Self>)->Result<String,String>{
        let request:serde_json::Value=if argument.is_empty(){serde_json::json!({})}else{serde_json::from_str(argument).map_err(|e|e.to_string())?};
        match request["action"].as_str().unwrap_or("list"){
            "routing"|"connect"|"disconnect"=>{
                if request["action"]=="connect"{
                    let key=request["document"].as_u64().or_else(||request["from"].as_u64()).ok_or("Source document key required")?;
                    if key>=crate::split_view::ASSISTANT_SESSION||!self.split_panes.iter().any(|p|p.key==key&&p.loaded){return Err("Unknown source audio document".into());}
                    if !self.split_panes.iter().any(|p|p.key==crate::split_view::ASSISTANT_SESSION)||!self.split_panes.iter().any(|p|p.key==crate::split_view::ASSISTANT_SCRATCH){
                        self.session_dismissed=false;self.scratch_dismissed=false;if self.session_source.is_empty(){self.session_source="pending".into();}
                        let keys=self.split_panes.iter().filter(|p|p.loaded&&p.key<crate::split_view::ASSISTANT_SESSION).map(|p|p.key).collect::<Vec<_>>();self.ensure_session_document(&keys,window,cx)?;
                    }
                }
                let state=self.split_hosts.base.session_audio_routes(argument)?.ok_or("This host does not expose document audio routes")?;
                if request["action"]!="routing"{if let Some(pane)=self.split_panes.iter().find(|p|p.key==crate::split_view::ASSISTANT_SESSION){
                    let state_value:serde_json::Value=serde_json::from_str(&state).map_err(|e|e.to_string())?;
                    for route in state_value["routes"].as_array().into_iter().flatten(){if route["target"]=="off"||request["document"].as_u64().or_else(||request["from"].as_u64()).is_some_and(|key|route["document"].as_u64()!=Some(key)){continue;}let key=route["document"].as_u64().unwrap();let bus=format!("gpui-session-{key}-route");
                        pane.editor.update(cx,|e,cx|{let controls:Vec<serde_json::Value>=serde_json::from_str(&e.command("controls","",cx)?).map_err(|e|e.to_string())?;
                            if let Some(control)=controls.iter().find(|v|v["text"].as_str().is_some_and(|s|crate::model::atoms(s).iter().any(|a|a==&bus))){e.command("interact",&serde_json::json!({"id":control["id"],"action":"value","value":if route["target"]=="scratch"{1}else{0}}).to_string(),cx)?;}Ok::<_,String>(())})?;
                    }
                }}return Ok(state);
            },
            "clear-pointers"=>{for pane in &self.split_panes{pane.editor.update(cx,|e,cx|e.clear_assistant_step(cx));}self.window_pointer=None;cx.notify();},
            "scratch"=>{self.return_scratch_to_overlay(window,cx)?;if request["activate"]==true{self.activate_split_pane(crate::split_view::ASSISTANT_SCRATCH,false,window,cx)?;}cx.notify();},
            "bubble"=>{self.split_focus=None;self.activate_split_pane(self.assistant_canvas,false,window,cx)?;},
            "mixer-overlay"=>{self.return_scratch_to_overlay(window,cx)?;self.session_dismissed=false;let keys=self.split_selection.ids.iter().filter_map(|id|self.split_panes.iter().find(|p|p.example.as_ref()==Some(id)).map(|p|p.key)).collect::<Vec<_>>();if self.session_source.is_empty(){self.session_source="pending".into();}self.ensure_session_document(&keys,window,cx)?;self.assistant_canvas=crate::split_view::ASSISTANT_SESSION;cx.notify();},
            "focus"=>{if request["overview"]==true{if [crate::split_view::ASSISTANT_SCRATCH,crate::split_view::ASSISTANT_SESSION].contains(&self.split_active()){let key=self.split_active();self.return_scratch_to_overlay(window,cx)?;self.assistant_canvas=key;}else{self.split_focus=None;self.split_layout=None;cx.notify();}}else{self.focus_document(request["key"].as_u64().unwrap_or(self.split_active()),window,cx)?;}},
            "activate"=>{let id=request["id"].as_str().ok_or("Document id required")?;let row=self.session_document_items(cx).into_iter().find(|r|r.0==id).ok_or("Unknown session document")?;if row.2&&!self.split_selection.ids.is_empty(){self.activate_split_pane(row.3,false,window,cx)?;}else{self.select_session_document(id,!row.2,window,cx)?;}},
            "mixer"=>{self.session_dismissed=false;if !self.split_panes.iter().any(|p|p.key==crate::split_view::ASSISTANT_SESSION){self.session_source="pending".into();let keys=self.split_visible.clone();self.ensure_session_document(&keys,window,cx)?;}},
            "arrange"=>{self.move_split_document(request["from"].as_u64().ok_or("Source pane key required")?,request["to"].as_u64().ok_or("Target pane key required")?,request["side"].as_str().ok_or("Side required")?,window,cx)?;},
            "control"=>{self.split_hosts.control(request["key"].as_u64(),request["control"].as_str().ok_or("Control required")?,request["value"].as_f64().unwrap_or(1.)as f32)?;},
            "close"=>{self.close_session_document(request["id"].as_str(),request["discard_changes"].as_bool().unwrap_or(false),window,cx)?;},
            "details"=>{let id=request["id"].as_str().ok_or("Document id required")?;let row=self.session_document_items(cx).into_iter().find(|r|r.0==id).ok_or("Unknown session document")?;let pane=self.split_panes.iter().find(|p|p.key==row.3).unwrap();let source=pane.editor.update(cx,|e,_|e.document_snapshot(row.4))?.source;return Ok(serde_json::json!({"id":id,"key":row.3,"name":row.1,"source":source,"context":pane.host.local.document_context(),"console":pane.editor.read(cx).logs.iter().rev().take(30).collect::<Vec<_>>(),"levels":pane.host.local.output_levels()}).to_string());},
            "list"=>{},_=>return Err("Session action must be list, details, activate, close, scratch, bubble, focus, arrange, mixer, mixer-overlay or control".into())
        }
        Ok(serde_json::json!({"selected":self.split_selection.ids,"active":self.split_active(),"assistant_document":"assistant-session","scratch_document":self.session_document_items(cx).into_iter().find(|r|r.3==crate::split_view::ASSISTANT_SCRATCH).map(|r|r.0),"scratch_available":true,"assistant_pointers":self.editor.read(cx).preferences.assistant_pointers,"scratch_action":{ "action":"scratch","activate":true },"overlay_document":self.assistant_canvas,"focused_overview_percent":self.editor.read(cx).preferences.focused_overview_percent,"dock_layout":self.dock.read(cx).dump(cx),"document_layout":self.split_layout.as_ref().map(|l|l.state()),"focused_document":self.split_focus,"documents":self.session_document_items(cx).into_iter().map(|(id,name,selected,key,tab)|serde_json::json!({"id":id,"name":name,"selected":selected,"key":key,"tab":tab,"assistant_owned":key==crate::split_view::ASSISTANT_SESSION&&tab==1||key==crate::split_view::ASSISTANT_SCRATCH,"role":if key==crate::split_view::ASSISTANT_SCRATCH{"assistant-scratch"}else if key==crate::split_view::ASSISTANT_SESSION{"session-controls"}else{"document"},"gain":self.split_hosts.channel(key).map(|h|h.gain.get()),"muted":self.split_hosts.channel(key).map(|h|h.muted.get()),"levels":self.split_hosts.channel(key).and_then(|host|host.local.output_levels())})).collect::<Vec<_>>(),"restoring":self.split_hosts.restoring.get(),"routing":self.split_hosts.base.session_audio_routes("")?.and_then(|s|serde_json::from_str::<serde_json::Value>(&s).ok()),"master_levels":self.split_hosts.levels()}).to_string())
    }
    pub(crate) fn pane_event_target(&mut self,key:u64,command:&str,argument:&str,_:&mut Context<Self>)->Result<Option<Entity<Editor>>,String>{if command=="event"&&self.split_hosts.control_event(argument){return Ok(None);}Ok(Some(self.split_panes.iter().find(|p|p.key==key).ok_or("Unknown Pd session")?.editor.clone()))}
    pub(crate) fn assistant_pointer_slot(&self,key:u64,cx:&App)->Result<(),String>{
        let pane=self.split_panes.iter().find(|p|p.key==key).ok_or("Unknown document pane")?;
        if pane.editor.read(cx).agent_pointer_state()["active"]==true{return Ok(());}
        let count=self.split_panes.iter().filter(|p|p.editor.read(cx).agent_pointer_state()["active"]==true).count();
        if count>=self.editor.read(cx).preferences.assistant_pointers as usize{return Err("Assistant pointer limit reached; finish another document lane first".into());}Ok(())
    }
    pub(crate) fn assistant_document_target(&mut self,key:u64,cx:&mut Context<Self>)->Result<Entity<Editor>,String>{
        if !self.split_visible.contains(&key)&&key!=self.assistant_canvas{return Err("Target document must be visible in the multi-view or assistant bubble".into());}
        let editor=self.split_panes.iter().find(|p|p.key==key).ok_or("Unknown document pane")?.editor.clone();
        let prefs=self.editor.read(cx).preferences.clone();editor.update(cx,|e,_|e.preferences=prefs);Ok(editor)
    }
    pub(crate) fn split_active(&self)->u64{self.split_hosts.active.get()}
    pub(crate) fn split_rearrange_enabled(&self)->bool{self.split_visible.len()>1&&self.split_focus.is_none()}
    pub(crate) fn move_split_document(&mut self,from:u64,to:u64,side:&str,_window:&mut Window,cx:&mut Context<Self>)->Result<(),String>{
        if from==to{return Ok(());}if !self.split_rearrange_enabled()||![from,to].iter().all(|key|self.split_visible.contains(key)){return Err("Move documents in the multi-view".into());}
        if !matches!(side,"left"|"right"|"top"|"bottom"){return Err("Side must be left, right, top or bottom".into());}
        let source=self.split_visible.iter().position(|key|*key==from).unwrap();let target=self.split_visible.iter().position(|key|*key==to).unwrap();
        let layout=self.split_layout.as_ref().ok_or("Document layout is not ready")?.moved(source,target,side);
        let views=self.split_visible.iter().map(|key|self.split_panes.iter().find(|p|p.key==*key).unwrap().view.clone()).collect();
        self.document_area.update(cx,|area,cx|area.configure(layout.clone(),views,cx));self.split_layout=Some(layout);
        cx.notify();Ok(())
    }
    pub(crate) fn drop_toc_document(&mut self,id:&str,target:u64,side:&str,cx:&mut Context<Self>)->Result<(),String>{
        if !self.examples.iter().any(|e|e.id==id){return Err("Unknown TOC example".into());}
        if !self.split_visible.contains(&target)||!matches!(side,"left"|"right"|"top"|"bottom"){return Err("Drop onto a document edge".into());}
        if self.split_selection.ids.is_empty(){let pane=self.split_panes.iter_mut().find(|p|p.key==target).ok_or("Unknown target document")?;let tag=pane.example.clone().unwrap_or_else(||format!("doc:{}:{}",target,pane.editor.read(cx).document_id()));pane.example=Some(tag.clone());pane.loaded=true;self.split_selection.ids.push(tag);}
        self.split_multi=true;self.split_focus=None;
        if !self.split_selection.ids.iter().any(|v|v==id){self.select_toc(id,true,false,cx)?;}
        self.pending_toc_drop=Some((id.into(),target,side.into()));cx.notify();Ok(())
    }
    fn finish_toc_drop(&mut self,window:&mut Window,cx:&mut Context<Self>){
        let Some((id,target,side))=self.pending_toc_drop.clone()else{return;};
        let Some(source)=self.split_panes.iter().find(|p|p.example.as_ref()==Some(&id)&&p.loaded).map(|p|p.key)else{return;};
        if self.split_visible.contains(&source)&&self.split_visible.contains(&target){self.pending_toc_drop=None;if let Err(error)=self.move_split_document(source,target,&side,window,cx){self.split_error(error,cx);}}
    }
    pub(crate) fn split_error(&mut self,error:String,cx:&mut Context<Self>){self.editor.update(cx,|e,cx|{e.logs.push(error);cx.notify();});}
    pub(crate) fn activate_split_pane(&mut self,key:u64,reload:bool,window:&mut Window,cx:&mut Context<Self>)->Result<(),String>{
        if self.split_focus.is_some()&&self.split_focus!=Some(key){self.split_focus=Some(key);self.split_layout=None;}
        if self.split_active()==key{return Ok(());}
        if reload&&self.split_loading.is_some(){return Err("Wait for the selected patch to finish loading".into());}
        let pane=self.split_panes.iter().find(|p|p.key==key).ok_or("Unknown split pane")?;
        let editor=pane.editor.clone();let host=pane.host.clone();let loaded=pane.loaded;let preferences=self.editor.read(cx).preferences.clone();editor.update(cx,|e,_|e.preferences=preferences);
        if let Some(old)=self.split_panes.iter().find(|p|p.key==self.split_active()){old.host.capture_context();}
        self.editor.update(cx,|e,cx|{e.pane_active=false;e.sync_live();cx.notify();});
        self.script.update(cx,|s,cx|s.bind_editor(editor.clone(),cx));
        host.activate()?;self.editor=editor.clone();
        self.source.update(cx,|p,cx|{p.editor=editor.clone();p.generation=u64::MAX;cx.notify();});
        self.console.update(cx,|p,cx|{p.editor=editor.clone();p.console_generation=u64::MAX;cx.notify();});
        self.assistant_panel.update(cx,|p,cx|{p.editor=editor.clone();cx.notify();});
        crate::control::activate_editor(&editor);
        editor.update(cx,|e,cx|{e.pane_active=true;let _=(reload,loaded);e.focus_handle(cx).focus(window,cx);cx.notify();Ok::<_,String>(())})?;
        cx.notify();Ok(())
    }
    fn select_toc(&mut self,id:&str,toggle:bool,range:bool,cx:&mut Context<Self>)->Result<(),String>{
        self.split_focus=None;
        if !self.examples.iter().any(|e|e.id==id){return Err("Unknown TOC example".into());}
        // A pane can survive File > New, a script or a tab switch. A cached
        // catalog ID only denotes a loaded example while that tab is active.
        for pane in &mut self.split_panes {
            if pane.loaded && pane.example.as_deref()==Some(id)
                && pane.editor.read(cx).sample_id.as_deref()!=Some(id) {
                pane.example=None;
            }
        }
        self.split_selection_explicit=true;if !toggle&&!range{self.split_activate_request=Some(id.into());}
        let active=self.split_active();if self.split_selection.ids.is_empty(){if let Some(current)=self.editor.read(cx).sample_id.clone(){self.split_selection.ids.push(current.clone());if let Some(pane)=self.split_panes.iter_mut().find(|p|p.key==active){pane.example=Some(current);}}}
        let order=self.examples.iter().map(|e|e.id.clone()).collect::<Vec<_>>();self.split_selection.click(id,&order,toggle,range);if self.split_selection.ids.len()>1{self.session_dismissed=false;}
        self.leave_help(cx);self.help_catalog_open=false;
        self.split_queue=self.split_selection.ids.iter().filter(|id|!self.split_panes.iter().any(|p|p.example.as_ref()==Some(id))).cloned().collect();
        self.split_layout=None;cx.notify();Ok(())
    }
    fn split_tick(&mut self,window:&mut Window,cx:&mut Context<Self>){
        let requests=std::mem::take(&mut *self.split_hosts.play_requests.borrow_mut());for key in requests{if let Some(pane)=self.split_panes.iter().find(|p|p.key==key){pane.editor.update(cx,|e,cx|e.host("start",cx));if let Err(error)=crate::EditorHost::dispatch(&*pane.host,"session-play",""){self.split_error(error,cx);}}}
        let mut fit=Vec::new();for(key,remaining)in &mut self.split_fit{*remaining=remaining.saturating_sub(1);if *remaining==0{fit.push(*key);}}
        for key in fit{self.split_fit.remove(&key);if let Some(p)=self.split_panes.iter().find(|p|p.key==key&&self.split_visible.contains(&key)&&p.editor.read(cx).agent_pointer_state()["active"]!=true){let _=p.editor.update(cx,|e,cx|e.command("canvas-view","fit",cx));}}
        if !self.split_fit.is_empty(){window.request_animation_frame();}
        if let Some(id)=self.split_loading.clone(){
            if self.editor.read(cx).sample_id.as_deref()!=Some(&id){return;}
            if let Some(pane)=self.split_panes.iter_mut().find(|p|p.key==self.split_hosts.active.get()){pane.loaded=true;}
            self.split_loading=None;self.split_layout=None;
        }
        if let Some(id)=self.split_queue.pop_front(){
            if !self.split_selection.ids.contains(&id){return;}
            let result=(||{
                let key=if self.split_selection.ids.len()==1&&self.split_visible.len()<=1&&![crate::split_view::ASSISTANT_SCRATCH,crate::split_view::ASSISTANT_SESSION].contains(&self.split_active()){
                    let key=self.split_active();self.editor.update(cx,|e,cx|e.command("new","",cx))?;
                    if let Some(p)=self.split_panes.iter_mut().find(|p|p.key==key){p.example=Some(id.clone());p.loaded=false;}key
                }else{
                    let key=self.split_next;self.split_next+=1;let host=crate::split_view::Host::new(self.split_hosts.clone(),key)?;
                    let editor=cx.new(|cx|{let mut e=Editor::with_host(host.clone(),window,cx);e.auto_start=false;e.pane_active=false;e.shared_toolbar=true;e.workspace_overlay=true;e});
                    cx.observe(&editor,|_,_,cx|cx.notify()).detach();
                    let workspace=cx.entity().downgrade();let view=cx.new(|_|crate::split_view::PanelView{key,editor:editor.clone(),workspace,bounds:Default::default(),drop_preview:None});
                    self.split_panes.push(crate::split_view::Pane{key,example:Some(id.clone()),editor,host,view,loaded:false});key
                };
                self.activate_split_pane(key,false,window,cx)?;self.split_loading=Some(id.clone());
                self.editor.read(cx).host_bridge.dispatch("example",&id)?;Ok::<_,String>(())
            })();if let Err(error)=result{self.split_loading=None;self.split_error(error,cx);}cx.notify();return;
        }
        if self.split_selection.ids.is_empty(){
            if self.split_selection_explicit{self.split_hosts.select(&[]);}
            if self.split_visible.len()>1{let key=self.split_active();if let Some(p)=self.split_panes.iter().find(|p|p.key==key){let views=vec![p.view.clone()];self.document_area.update(cx,|area,cx|area.configure(crate::split_view::Layout::Pane(0),views,cx));self.split_visible=vec![key];self.split_layout=Some(crate::split_view::Layout::Pane(0));cx.notify();}}
            return;
        }
        let selected=self.split_selection.ids.iter().filter_map(|id|self.split_panes.iter().find(|p|p.example.as_ref()==Some(id)&&p.loaded).map(|p|p.key)).collect::<Vec<_>>();
        if selected.is_empty(){return;}
        if let Some(id)=self.split_activate_request.clone(){if let Some(key)=self.split_panes.iter().find(|p|p.example.as_ref()==Some(&id)&&p.loaded).map(|p|p.key){self.split_activate_request=None;let _=self.activate_split_pane(key,false,window,cx);}}
        if let Some(id)=self.split_focus_request.clone(){if let Some(key)=self.split_panes.iter().find(|p|p.example.as_ref()==Some(&id)&&p.loaded).map(|p|p.key){self.split_focus_request=None;self.split_focus=Some(key);let _=self.activate_split_pane(key,false,window,cx);}}
        if self.split_focus.is_some_and(|key|!selected.contains(&key)){self.split_focus=None;}
        let visible=self.split_focus.map(|key|vec![key]).unwrap_or_else(||selected.clone());
        self.split_hosts.select(&selected);
        if !visible.contains(&self.split_active())&&![crate::split_view::ASSISTANT_SCRATCH,crate::split_view::ASSISTANT_SESSION].contains(&self.split_active()){let _=self.activate_split_pane(visible[0],true,window,cx);}
        let size=[(f32::from(window.viewport_size().width)-if self.sidebar.visible{self.sidebar.width}else{0.}).max(1.),(f32::from(window.viewport_size().height)-100.-self.dock_progress*self.dock_height).max(1.)];
        if let Err(error)=self.ensure_session_document(&selected,window,cx){self.split_error(error,cx);}
        let sizes=visible.iter().map(|key|self.split_panes.iter().find(|p|p.key==*key).unwrap().editor.read(cx).patch_extent()).collect::<Vec<_>>();
        let layout=crate::split_view::arrange(size,&sizes);
        if self.split_layout.is_some()&&self.split_visible==visible{
            if (self.split_size[0]-size[0]).abs()>2.||(self.split_size[1]-size[1]).abs()>2.{self.split_size=size;for key in &visible{self.split_fit.insert(*key,3);}window.request_animation_frame();}
            self.finish_toc_drop(window,cx);return;
        }
        let views=visible.iter().map(|key|self.split_panes.iter().find(|p|p.key==*key).unwrap().view.clone()).collect::<Vec<_>>();
        if let Some(layout)=&layout{self.document_area.update(cx,|area,cx|area.configure(layout.clone(),views,cx));}
        self.split_hosts.select(&selected);self.split_visible=visible;self.split_layout=layout;self.split_size=size;self.finish_toc_drop(window,cx);cx.notify();
        for key in &self.split_visible{self.split_fit.insert(*key,3);}window.request_animation_frame();
    }
    pub(crate) fn split_command(&mut self,argument:&str,window:&mut Window,cx:&mut Context<Self>)->Result<String,String>{
        if !argument.is_empty(){let request:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;
            if let Some(key)=request["active"].as_u64(){self.activate_split_pane(key,true,window,cx)?;}
            if let Some(ids)=request["ids"].as_array(){let ids=ids.iter().map(|v|v.as_str().map(str::to_owned).ok_or("Expected TOC IDs")).collect::<Result<Vec<_>,_>>()?;
                if ids.iter().any(|id|!self.examples.iter().any(|e|&e.id==id)&&!self.split_panes.iter().any(|p|p.example.as_ref()==Some(id))){return Err("Unknown TOC example".into());}
                self.split_selection_explicit=true;self.split_selection.ids.clear();for id in ids{if !self.split_selection.ids.contains(&id){self.split_selection.ids.push(id);}}
                self.split_queue=self.split_selection.ids.iter().filter(|id|!self.split_panes.iter().any(|p|p.example.as_ref()==Some(id))).cloned().collect();self.split_layout=None;self.leave_help(cx);self.help_catalog_open=false;
            }else if let Some(id)=request["id"].as_str(){self.select_toc(id,request["toggle"].as_bool().unwrap_or(false),request["range"].as_bool().unwrap_or(false),cx)?;}
            cx.notify();
        }
        Ok(serde_json::json!({"selected":self.split_selection.ids,"active":self.split_active(),"loading":self.split_loading,"queued":self.split_queue,"layout":self.split_layout.as_ref().map(|l|l.state()),"panes":self.split_visible.iter().filter_map(|key|self.split_panes.iter().find(|p|p.key==*key)).map(|p|serde_json::json!({"key":p.key,"id":p.example,"name":p.editor.read(cx).save_name(),"bounds":p.view.read(cx).bounds.get(),"active":p.key==self.split_active()})).collect::<Vec<_>>()}).to_string())
    }
    pub(crate) fn refresh_help_metadata(&mut self,cx:&mut Context<Self>){self.help_catalog.update(cx,|catalog,cx|catalog.refresh_metadata(cx));}
    pub(crate) fn set_onload_source(&mut self,source:String,cx:&mut Context<Self>){self.editor.update(cx,|editor,_|editor.onload_source=Some(source));}
    pub(crate) fn javascript_command(&mut self,argument:&str,cx:&mut Context<Self>)->Result<String,String>{
        #[derive(serde::Deserialize,Default)]
        #[serde(deny_unknown_fields)]
        struct Request{source:Option<String>,#[serde(default)]run:bool,#[serde(default)]clear:bool}
        let request:Request=if argument.is_empty(){Request::default()}else{serde_json::from_str(argument).map_err(|e|e.to_string())?};
        if request.source.as_ref().is_some_and(|s|s.len()>1024*1024){return Err("JavaScript exceeds 1 MiB".into());}
        self.script.update(cx,|panel,cx|{
            if request.clear{panel.clear_output(cx);}
            if let Some(source)=request.source{panel.pending_source=Some(source);}
            let source=panel.pending_source.clone().unwrap_or_else(||panel.input.read(cx).value().to_string());
            if request.run{panel.run_source(source.clone(),cx);}
            cx.notify();Ok(serde_json::json!({"source":source,"run_requested":request.run,"output":panel.output.iter().chain(panel.editor.read(cx).script_logs.iter()).cloned().collect::<Vec<_>>()}).to_string())
        })
    }
    pub(crate) fn shell_chrome(&self,cx:&App)->String{serde_json::json!({"menu_visible":self.menu_visible,"document_header_visible":self.document_header_visible.get(),"fullwindow":self.window_mode.enabled,"fullwindow_controls":self.window_mode.controls,"fullscreen_controls":self.window_mode.fullscreen_controls,"toolbar_visible":self.editor.read(cx).toolbar_visible,"statusbar_visible":self.statusbar_visible,"dock_visible":self.dock_visible,"sidebar_visible":self.sidebar.visible,"sidebar_width":if self.sidebar.visible{self.sidebar.width}else{0.},"sidebar_expanded_width":self.sidebar.width}).to_string()}
    fn begin_window_control(&mut self,id:&'static str,position:Point<Pixels>,window:&mut Window,cx:&mut Context<Self>){
        self.window_mode.start_control(id,[f32::from(position.x),f32::from(position.y)],window);
        {
            let generation=self.window_mode.control_generation;let handle=window.window_handle();let owner=cx.entity().downgrade();
            cx.spawn(async move|_,cx|{loop{
                cx.background_executor().timer(std::time::Duration::from_millis(8)).await;
                let active=cx.update(|cx|handle.update(cx,|_,window,cx|owner.update(cx,|workspace,cx|{
                    if workspace.window_mode.control_generation!=generation{return false;}
                    #[cfg(target_os="windows")]
                    let dragging=workspace.window_mode.poll_control_drag(window);
                    #[cfg(not(target_os="windows"))]
                    let dragging=false;
                    let holding=workspace.window_mode.poll_hold(web_time::Instant::now());
                    cx.notify();dragging||holding
                }))).ok().and_then(Result::ok).unwrap_or(false);
                if !active{break;}
            }}).detach();
        }
        cx.notify();
    }
    fn select_window_mode(&mut self,fullscreen:bool,controls:bool,window:&mut Window,cx:&mut Context<Self>){
        self.window_mode.control_menu=None;
        #[cfg(target_family="wasm")]let _=(fullscreen,controls,window);
        #[cfg(not(target_family="wasm"))]
        if fullscreen{
            self.window_mode.fullscreen_controls=controls;
            if !window.is_fullscreen(){window.toggle_fullscreen();}
        }else if window.is_fullscreen(){
            window.toggle_fullscreen();
            let handle=window.window_handle();let owner=cx.entity().downgrade();
            cx.spawn(async move|_,cx|{for _ in 0..300{
                cx.background_executor().timer(std::time::Duration::from_millis(16)).await;
                let pending=cx.update(|cx|handle.update(cx,|_,window,cx|owner.update(cx,|w,cx|{
                    if window.is_fullscreen(){return true;}
                    let _=w.window_mode.apply(Some(true),Some(controls),window);cx.notify();false
                }))).ok().and_then(Result::ok).unwrap_or(false);
                if !pending{break;}
            }}).detach();
        }else{let _=self.window_mode.apply(Some(true),Some(controls),window);}
        cx.notify();
    }
    fn quit_editor(&mut self, window:&mut Window, cx:&mut Context<Self>){
        #[cfg(target_family="wasm")]
        {let _=self.editor.read(cx).host_bridge.dispatch("stop","");window.remove_window();}
        #[cfg(not(target_family="wasm"))]
        {let _=window;cx.quit();}
    }
    pub(crate) fn fullwindow_command(&mut self,argument:&str,window:&mut Window,cx:&mut Context<Self>)->Result<String,String>{let result=self.window_mode.command(argument,window);cx.notify();result}
    pub(crate) fn sidebar_command(&mut self,argument:&str,cx:&mut Context<Self>)->Result<String,String>{if !argument.is_empty(){self.sidebar.apply(argument)?;cx.notify();}let mut state=serde_json::to_value(&self.sidebar).map_err(|e|e.to_string())?;state["selected"]=serde_json::json!(self.toc_selected);state["path"]=serde_json::json!(self.toc_path);Ok(state.to_string())}
    pub(crate) fn status_command(&mut self,argument:&str,cx:&mut Context<Self>)->Result<String,String>{if !argument.is_empty(){self.status.apply(argument)?;cx.notify();}let mut state=serde_json::to_value(&self.status).map_err(|e|e.to_string())?;state["pd_status"]=serde_json::json!(self.editor.read(cx).audio);Ok(state.to_string())}
    pub(crate) fn chrome_command(&mut self,argument:&str,window:&mut Window,cx:&mut Context<Self>)->Result<String,String>{
        if argument.is_empty(){return Ok(self.shell_chrome(cx));}
        #[derive(serde::Deserialize)]#[serde(deny_unknown_fields)]struct Request{fullscreen_controls:Option<bool>,fullwindow:Option<bool>,fullwindow_controls:Option<bool>,menu_visible:Option<bool>,document_header_visible:Option<bool>,sidebar_visible:Option<bool>,sidebar_width:Option<f32>,toolbar_visible:Option<bool>,statusbar_visible:Option<bool>,dock_visible:Option<bool>}
        let r:Request=serde_json::from_str(argument).map_err(|e|e.to_string())?;
        let mut sidebar=self.sidebar.clone();let mut options=serde_json::Map::new();if let Some(v)=r.sidebar_visible{options.insert("visible".into(),v.into());}if let Some(v)=r.sidebar_width{options.insert("width".into(),serde_json::json!(v));}sidebar.apply(&serde_json::Value::Object(options).to_string())?;
        self.window_mode.apply(r.fullwindow,r.fullwindow_controls,window)?;
        if let Some(value)=r.fullscreen_controls{self.window_mode.fullscreen_controls=value;}
        if let Some(v)=r.toolbar_visible{self.editor.update(cx,|e,cx|{e.toolbar_visible=v;cx.notify();});}if let Some(v)=r.statusbar_visible{self.statusbar_visible=v;}if let Some(v)=r.dock_visible{self.dock_visible=v;}
        if let Some(v)=r.document_header_visible{self.document_header_visible.set(v);self.dock.update(cx,|_,cx|cx.notify());}
        self.sidebar=sidebar;if let Some(v)=r.menu_visible{self.menu_visible=v;}cx.notify();Ok(self.shell_chrome(cx))
    }
    pub(crate) fn agent_pointer_command(&mut self,argument:&str,cx:&mut Context<Self>)->Result<String,String>{
        if argument=="state"{if let Some((x,y,pressed))=self.window_pointer{return Ok(serde_json::json!({"space":"window","active":true,"visible":x>=0.&&y>=0.&&x+20.<=self.window_size[0]&&y+20.<=self.window_size[1],"pointer":{"x":x,"y":y,"pressed":pressed,"screen":[x,y]},"viewport":{"origin":[0.,0.],"size":self.window_size}}).to_string());}let mut value=self.editor.read(cx).agent_pointer_state();value["space"]="canvas".into();return Ok(value.to_string());}
        if argument.is_empty(){self.window_pointer=None;self.editor.update(cx,|editor,cx|editor.command("agent-pointer","",cx))?;cx.notify();return self.agent_pointer_command("state",cx);}
        let mut value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;let space=value["space"].as_str().unwrap_or("canvas").to_owned();value.as_object_mut().ok_or("Expected pointer options")?.remove("space");
        if space=="window"{#[derive(serde::Deserialize)]#[serde(deny_unknown_fields)]struct Pointer{x:f32,y:f32,#[serde(default)]pressed:bool}let p:Pointer=serde_json::from_value(value).map_err(|e|e.to_string())?;if !p.x.is_finite()||!p.y.is_finite(){return Err("Pointer coordinates must be finite".into());}self.editor.update(cx,|editor,cx|editor.command("agent-pointer","",cx))?;self.window_pointer=Some((p.x,p.y,p.pressed));}
        else if space=="canvas"{self.window_pointer=None;self.editor.update(cx,|editor,cx|editor.command("agent-pointer",&value.to_string(),cx))?;}
        else{return Err("Pointer space must be canvas or window".into());}cx.notify();self.agent_pointer_command("state",cx)
    }
    fn reveal_sidebar_lesson(&mut self,id:&str)->Result<(),String>{let index=self.examples.iter().position(|e|e.id==id).ok_or("Unknown catalog id")?;self.sidebar.visible=true;self.toc_prepared=Some(id.into());self.toc_revision=self.toc_revision.wrapping_add(1);for section in crate::library::catalog_tree(&self.examples){if let Some(path)=crate::workspace_ui::catalog_path(&section.entries,index){for(key,_)in path{self.toc_versions.insert(key,self.toc_revision);}break;}}self.toc_reveal.set(4);Ok(())}
    pub(crate) fn catalog_command(&mut self,argument:&str,cx:&mut Context<Self>)->Result<String,String>{
        let query=crate::assistant_catalog::Query::parse(argument)?;let rows=crate::assistant_catalog::entries(&self.examples);let search=if query.query.trim().is_empty(){std::collections::BTreeMap::new()}else{crate::help_catalog::host_search()};let current=self.editor.read(cx).sample_id.clone();
        if query.action=="prepare"{
            let id=query.id.as_deref().ok_or("Expected lesson id")?;let entry=rows.iter().find(|r|r.id==id).ok_or("Unknown catalog id")?;self.ui_targets.clear();
            let role=if self.help_catalog_open{self.help_catalog.update(cx,|catalog,cx|catalog.prepare_pointer(id,cx))?;"catalog"}else{self.reveal_sidebar_lesson(id)?;"sidebar"};
            self.ui_prepared=Some((id.into(),role.into()));cx.notify();return Ok(serde_json::json!({"entry":entry,"role":role,"status":"revealing","settle_ms":300}).to_string());
        }
        if query.action=="target"{let id=query.id.as_deref().ok_or("Expected lesson id")?;let role=self.ui_prepared.as_ref().filter(|p|p.0==id).map(|p|p.1.as_str()).ok_or("Prepare this lesson before requesting its measured target")?;return Ok(serde_json::json!({"target":self.ui_targets.get(role,id)}).to_string());}
        if query.action=="activate"{
            let id=query.id.as_deref().ok_or("Expected lesson id")?;let role=self.ui_prepared.as_ref().filter(|p|p.0==id).map(|p|p.1.clone()).ok_or("Prepare this lesson first")?;let target=self.ui_targets.get(&role,id).ok_or("The lesson has no rendered target")?;
            if (role=="catalog"&&!self.help_catalog_open)||(role=="sidebar"&&!self.sidebar.visible)||!self.window_pointer.is_some_and(|(x,y,pressed)|pressed&&target.contains([x,y])){return Err("Move and press the virtual window pointer inside the visible lesson target before activating it".into());}
            let entry=rows.iter().find(|r|r.id==id).ok_or("Unknown catalog id")?.clone();
            self.select_toc(id,false,false,cx)?;
            self.ui_prepared=None;self.toc_prepared=None;cx.notify();return Ok(serde_json::json!({"status":"loading","requested":entry,"clicked":target}).to_string());
        }
        if matches!(query.action.as_str(),"open"|"next"|"previous"){
            let target=crate::assistant_catalog::selection(&rows,&query,current.as_deref(),&search)?.clone();
            self.select_toc(&target.id,false,false,cx)?;cx.notify();
            return Ok(serde_json::json!({"status":"loading","requested":target,"current":current,"verification":"Poll catalog state or title; inspect the new source, console and screenshot after loading"}).to_string());
        }
        if query.action=="hide"{
            self.leave_help(cx);self.help_catalog_open=false;
            #[cfg(target_family="wasm")]let _=self.editor.read(cx).host_bridge.dispatch("help-catalog-view","false");
            cx.notify();return Ok(serde_json::json!({"view":"document"}).to_string());
        }
        if query.action=="show"{
            let library=if query.scope=="lessons"{"Examples"}else if query.scope=="tests"{"Tests"}else{"All"};
            self.help_catalog.update(cx,|catalog,cx|catalog.filter(&serde_json::json!({"query":query.query,"library":library,"sound":"all","status":"all","controls":"all","console":"all","interaction":"all","files":"all","audition":"all"}),cx))?;self.help_back(cx);
            return Ok(serde_json::json!({"view":"catalog","ui_filters":self.help_catalog.read(cx).route_filters(),"note":"Folder-scoped browsing uses tree/list; the visual catalog uses its query and library filters"}).to_string());
        }
        let mut result=crate::assistant_catalog::inspect(&rows,&query,current.as_deref(),&search)?;result["view"]=serde_json::json!(if self.help_catalog_open{"catalog"}else{"document"});
        if query.action=="details"{if let Some(id)=query.id.as_deref(){result["metadata"]=self.help_catalog.read(cx).assistant_details(id).unwrap_or(serde_json::Value::Null);}}
        Ok(result.to_string())
    }
    pub(crate) fn document_view_visible(&self,cx:&App)->bool{!self.help_catalog_open&&!self.source.read(cx).zoomed&&!self.console.read(cx).zoomed&&!self.script.read(cx).zoomed}
    pub(crate) fn source_line_command(&mut self,argument:&str,cx:&mut Context<Self>)->Result<String,String>{
        if argument!="state"{
            let line:usize=argument.trim().trim_start_matches('L').parse().map_err(|_|"Expected a one-based source line number")?;
            if crate::source_edit::line_range(&self.editor.read(cx).save_source(),line).is_none(){return Err("Source line is outside the current document".into())}
            self.source.update(cx,|panel,cx|{panel.pending_line=Some(line);panel.jump_until=Some(web_time::Instant::now()+std::time::Duration::from_millis(350));cx.notify();});
            self.dock_command("{\"panel\":\"source\",\"open\":true}",cx)?;
        }
        let links=self.editor.update(cx,|editor,cx|editor.command("agent-reference","",cx))?;
        let source=self.source.read(cx);let text=source.text.read(cx);let range=text.selected_range();let value=text.value().to_string();let bounds=text.range_to_bounds(&range).map(|b|[f32::from(b.origin.x),f32::from(b.origin.y),f32::from(b.size.width),f32::from(b.size.height)]);
        Ok(serde_json::json!({"line":source.pending_line.or(source.selected_line),"selected_range":[range.start,range.end],"selected_bounds":bounds,"viewport_bounds":source.viewport.get(),"selected_text":value.get(range).unwrap_or(""),"scroll_y":text.scroll_y_f64(),"links":serde_json::from_str::<serde_json::Value>(&links).map_err(|e|e.to_string())?["source_links"]}).to_string())
    }
    pub(crate) fn user_pointer_command(&mut self,argument:&str,cx:&mut Context<Self>)->Result<String,String>{
        if argument=="state" {return Ok(self.user_pointer.clone().unwrap_or(serde_json::json!({"visible":false})).to_string());}
        if argument.is_empty(){self.user_pointer=None;}else{
            let value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;
            if value["visible"]==false {self.user_pointer=None;}else{
                for key in ["x","y","width","height"] {if !value[key].as_f64().is_some_and(|v|v.is_finite()){return Err("User pointer requires finite x/y/width/height".into());}}
                let(x,y,w,h)=(value["x"].as_f64().unwrap(),value["y"].as_f64().unwrap(),value["width"].as_f64().unwrap(),value["height"].as_f64().unwrap());
                if w<=0.||h<=0.||x<0.||y<0.||x>w||y>h{return Err("User pointer must be inside its window".into());}
                self.user_pointer=Some(value);
            }
        }
        cx.notify();Ok(self.user_pointer.clone().unwrap_or(serde_json::json!({"visible":false})).to_string())
    }
    #[cfg(not(target_family="wasm"))]
    fn capture_user_pointer(&mut self,position:Point<Pixels>,pressed:bool,cx:&mut Context<Self>){
        if crate::control::assist_status()["recording"]!=true{return;}
        let now=web_time::Instant::now();if self.user_pointer_sample.is_some_and(|last|now.duration_since(last).as_millis()<30&&self.user_pointer.as_ref().is_some_and(|p|p["pressed"]==pressed)){return;}self.user_pointer_sample=Some(now);
        let argument=serde_json::json!({"x":f32::from(position.x),"y":f32::from(position.y),"width":self.window_size[0],"height":self.window_size[1],"pressed":pressed,"visible":true,"kind":"mouse"}).to_string();
        if self.user_pointer_command(&argument,cx).is_ok(){crate::control::capture_user_pointer(self.editor.entity_id(),&argument);}
    }
    pub(crate) fn pause_assist(&mut self,cx:&mut Context<Self>){crate::speech::stop();if let Some(pointer)=&mut self.window_pointer{pointer.2=false;}self.editor.update(cx,|editor,cx|{editor.pause_agent_pointer();cx.notify();});cx.notify();}
    fn assistant_activity(&self,cx:&App)->Option<&'static str>{
        if self.split_panes.iter().any(|p|p.editor.read(cx).assistant_thinking()){Some("Thinking…")}
        else if self.assistant_panel.read(cx).is_running(){Some("Assistant working…")}else{None}
    }
    pub(crate) fn assistant_annotation(&mut self,action:&str,argument:&str,cx:&mut Context<Self>)->Result<String,String>{
        let active=self.split_active();let clearing=argument.is_empty()||action=="thinking-comment"&&argument=="false";
        for pane in &self.split_panes{if clearing||pane.key!=active{pane.editor.update(cx,|e,cx|{let _=e.command(action,if action=="thinking-comment"{"false"}else{""},cx);});}}
        if !clearing{self.editor.update(cx,|e,cx|e.command(action,argument,cx))?;}Ok(String::new())
    }
    pub(crate) fn stop_assistant(&mut self,cx:&mut Context<Self>){
        crate::control::assist_stop();
        self.assistant_panel.update(cx,|panel,cx|panel.stop(cx));self.window_pointer=None;self.user_pointer=None;
        for pane in &self.split_panes{pane.editor.update(cx,|editor,cx|{editor.stop_agent_pointer();let _=editor.command("thinking-comment","false",cx);let _=editor.command("progress-comment","",cx);let _=editor.command("narration-comment","",cx);cx.notify();});}cx.notify();
    }
    #[cfg(not(target_family="wasm"))]
    pub(crate) fn assist_file(&mut self,save:bool,data:String,cx:&mut Context<Self>){
        let picker=if save{cx.prompt_for_new_path(&std::env::current_dir().unwrap_or_default(),Some("tour.assist.json"))}else{
            let picker=cx.prompt_for_paths(PathPromptOptions{files:true,directories:false,multiple:false,prompt:Some("Open assistance timeline".into())});
            let(tx,rx)=futures_channel::oneshot::channel();cx.spawn(async move|_,_|{if let Ok(result)=picker.await{let _=tx.send(result.map(|p|p.and_then(|v|v.into_iter().next())));}}).detach();rx
        };
        cx.spawn(async move|workspace,cx|{if let Ok(Ok(Some(path)))=picker.await{
            let result=if save{std::fs::write(&path,data).map(|_|None)}else{std::fs::read_to_string(&path).map(Some)};
            let _=workspace.update(cx,|w,cx|{match result{
                Ok(Some(data))=>{cx.defer(move|cx|{let result=serde_json::from_str::<serde_json::Value>(&data).map_err(|e|e.to_string()).and_then(|recording|crate::control::execute("editor","assist",&serde_json::json!({"action":"load","recording":recording}).to_string(),cx));if let Err(error)=result{let _=crate::control::execute("editor","status",&serde_json::json!({"text":error}).to_string(),cx);}});},
                Ok(None)=>{},Err(error)=>{let text=error.to_string();let _=w.status_command(&serde_json::json!({"text":text}).to_string(),cx);}
            }cx.notify();});
        }}).detach();
    }
    pub(crate) fn assist_caption(&mut self,argument:&str,cx:&mut Context<Self>)->Result<String,String>{
        self.assistant_panel.update(cx,|p,cx|{if !argument.is_empty(){
            p.replay_messages=Some(serde_json::from_str(argument).map_err(|e|e.to_string())?);
            p.conversation_target().update(cx,|editor,cx|{editor.assistant_document.open(editor.document_name.clone(),0);editor.assistant_document.from=0;cx.notify();});
            p.sync_canvas(cx);p.reader.restore_history();p.conversation_target().update(cx,|e,cx|{e.assistant_document.reader.restore_history();cx.notify();});cx.notify();
        }serde_json::to_string(&p.transcript()).map_err(|e|e.to_string())})
    }
    pub(crate) fn assistant_command(&mut self,argument:&str,cx:&mut Context<Self>)->Result<String,String>{self.assistant_panel.update(cx,|panel,cx|panel.command(argument,cx))}
    pub(crate) fn mcp_connection(&mut self,argument:&str,cx:&mut Context<Self>)->Result<String,String>{if argument=="Bridge disconnected"||argument.is_empty(){self.stop_assistant(cx);self.assistant_panel.update(cx,|panel,_|panel.remote_status="Assistant disconnected".into());}self.assistant_panel.update(cx,|panel,cx|{panel.bridge=if argument.is_empty(){None}else{Some(argument.into())};cx.notify();});cx.notify();Ok(String::new())}
    pub(crate) fn dock_command(&mut self,argument:&str,cx:&mut Context<Self>)->Result<String,String>{
        if !argument.is_empty(){
            #[derive(serde::Deserialize)]#[serde(deny_unknown_fields)]struct Request{panel:Option<String>,open:Option<bool>,#[serde(default)]toggle:bool}
            let r:Request=serde_json::from_str(argument).map_err(|e|e.to_string())?;
            if r.open==Some(false)||r.toggle{self.demo_dock_restore=None;}
            if r.panel.as_deref().is_some_and(|p|!matches!(p,"source"|"pd"|"javascript"|"mcp"|"assistant")){return Err("Dock panel must be source, pd, javascript, mcp or assistant".into());}
            if r.panel.as_deref()==Some("mcp")&&!self.assistant_panel.read(cx).enabled(){return Err("MCP is not enabled".into());}
            if r.panel.as_deref()==Some("assistant"){self.dock_height=self.dock_height.max(320.);}
            if r.panel.as_deref()==Some("pd"){self.console.update(cx,|panel,cx|{panel.requested=r.open.unwrap_or(true);cx.notify();});}
            if r.panel.as_deref()==Some("javascript"){self.script.update(cx,|panel,cx|{panel.requested=true;cx.notify();});}
            if r.panel.is_some(){self.help_catalog_open=false;}
            let open=if r.toggle{!self.dock_open}else{r.open.unwrap_or(true)};
            self.dock_explicit=open;self.demo_dock_restore=None;
            if open{self.dock_visible=true;}
            self.pending_dock=Some((r.panel,open));cx.notify();
        }
        Ok(serde_json::json!({"open":self.pending_dock.as_ref().map(|r|r.1).unwrap_or(self.dock_open),"selected_panel":self.pending_dock.as_ref().and_then(|r|r.0.as_ref()).unwrap_or(&self.dock_selected),"explicit_open":self.dock_explicit,"animation_progress":self.dock_progress,"visible_height":self.dock_progress*self.dock_height,"tail":{"pd_scroll_y":self.console.read(cx).output.read(cx).scroll_y_f64(),"javascript_scroll_y":self.script.read(cx).output_text.read(cx).scroll_y_f64()},"panels":{"assistant":true,"mcp":self.assistant_panel.read(cx).enabled(),"source":true,"pd":self.console.read(cx).visible(cx),"javascript":self.script.read(cx).visible(cx)}}).to_string())
    }
    pub(crate) fn configure_canvas_view(&mut self,view:&str,cx:&mut Context<Self>)->Result<(),String>{self.editor.update(cx,|editor,cx|editor.command("canvas-view",view,cx)).map(|_|())}
    pub fn menu_bar(&self)->Entity<crate::menu_bar::PdMenuBar>{self.menu_bar.clone()}
    /// Initial layout supplied by a standalone shell application.
    pub(crate) fn configure_shell_chrome(&mut self,menu_visible:bool,sidebar_visible:bool,cx:&mut Context<Self>){
        self.menu_visible=menu_visible;self.sidebar.visible=sidebar_visible;cx.notify();
    }
    /// Let an embedding application hoist the menu without duplicating Pd menus.
    pub fn configure_menu(&mut self,visible:bool,extensions:Vec<OwnedMenu>,cx:&mut Context<Self>){
        self.menu_visible=visible;self.menu_extensions=extensions;
        let mut menus=pd_menus(self.menu_state,&self.window_menu_state(cx));menus.extend(self.menu_extensions.clone());
        gpui_kit::component::GlobalState::global_mut(cx).set_app_menus(menus);
        self.menu_bar.update(cx,|bar,cx|bar.reload(cx));cx.notify();
    }
    fn window_menu_state(&self,cx:&App)->Vec<(&'static str,bool)>{
        let open=self.dock_visible&&self.pending_dock.as_ref().map(|p|p.1).unwrap_or(self.dock_open);
        let selected=self.pending_dock.as_ref().and_then(|p|p.0.as_deref()).unwrap_or(&self.dock_selected);
        vec![("assistant-panel",open&&selected=="assistant"),("source-panel",open&&selected=="source"),("console",open&&selected=="pd"),("javascript",open&&selected=="javascript"),("mcp-panel",open&&selected=="mcp"),("toggle-dock",open),("document-toolbar",self.editor.read(cx).toolbar_visible),("monitor",self.monitor_visible),("sidebar",self.sidebar.visible),("menu",self.menu_visible),("statusbar",self.statusbar_visible),("catalog-view",self.help_catalog_open)]
    }
    pub(crate) fn menu_command(&mut self,argument:&str,window:&mut Window,cx:&mut Context<Self>)->Result<String,String>{
        let value:serde_json::Value=if argument.is_empty(){serde_json::json!({})}else{serde_json::from_str(argument).map_err(|e|e.to_string())?};
        match value["action"].as_str().unwrap_or("list"){
            "list"|"state"=>{},
            "open"=>{self.menu_visible=true;self.window_mode.control_menu=None;let name=value["name"].as_str().ok_or("Menu name required")?;self.menu_bar.update(cx,|bar,cx|bar.open_menu(name,window,cx))?;},
            "close"=>self.menu_bar.update(cx,|bar,cx|bar.close_menu(cx)),
            "invoke"=>{let action=self.menu_bar.read(cx).find_action(value["command"].as_str().ok_or("Menu command required")?)?;self.menu_bar.update(cx,|bar,cx|bar.close_menu(cx));self.menu_action(&action,window,cx);},
            _=>return Err("Menu action must be list, state, open, close or invoke".into())
        }cx.notify();Ok(self.menu_bar.read(cx).state().to_string())
    }
    pub fn menu_action(&mut self,action:&PdMenuAction,window:&mut Window,cx:&mut Context<Self>){
        if let Some(action)=match action.command.as_str(){"new-group"=>Some("new"),"add-to-group"|"duplicate-group-instance"=>Some("add"),"save-group"=>Some("save"),"export-group"=>Some("export"),"open-group"=>Some("open"),_=>None}{if let Err(error)=self.group_command(&serde_json::json!({"action":action}).to_string(),window,cx){self.split_error(error,cx);}return;}
        if matches!(action.command.as_str(),"save-arrangement"|"open-arrangement"){self.arrangement_file(action.command=="save-arrangement",window,cx);return;}
        if action.command=="catalog-view"{
            if self.help_catalog_open{
                self.help_catalog_open=false;
                #[cfg(target_family="wasm")]
                let _=self.editor.read(cx).host_bridge.dispatch("help-catalog-view","false");
            }else{self.help_back(cx);}
            cx.notify();return;
        }
        if action.command=="document-toolbar"{self.editor.update(cx,|e,cx|{e.toolbar_visible=!e.toolbar_visible;cx.notify();});return;}
        let panel=match action.command.as_str(){"assistant-panel"=>Some("assistant"),"mcp-panel"=>Some("mcp"),"source-panel"=>Some("source"),"console"=>Some("pd"),"javascript"=>Some("javascript"),_=>None};
        if let Some(panel)=panel{
            let open=!(self.dock_visible&&self.dock_open&&self.dock_selected==panel);
            if open{self.dock_visible=true;}else{self.dock.update(cx,|dock,cx|dock.set_zoomed_out(window,cx));}
            let _=self.dock_command(&serde_json::json!({"panel":panel,"open":open}).to_string(),cx);return;
        }
        if action.command=="toggle-dock"{let open=!(self.dock_visible&&self.dock_open);if open{self.dock_visible=true;}else{self.dock.update(cx,|dock,cx|dock.set_zoomed_out(window,cx));}let _=self.dock_command(&serde_json::json!({"open":open}).to_string(),cx);return;}
        if action.command=="quit"{self.quit_editor(window,cx);return;}
        if action.command=="statusbar"{self.statusbar_visible=!self.statusbar_visible;cx.notify();return;}
        if action.command=="menu"{self.menu_visible=!self.menu_visible;self.window_mode.control_menu=None;cx.notify();return;}
        if action.command=="sidebar"{self.sidebar.visible=!self.sidebar.visible;cx.notify();return;}
        if action.command=="monitor"{self.monitor_visible=!self.monitor_visible;cx.notify();return;}
        self.editor.update(cx,|editor,cx|editor.menu_action(&action.command,window,cx));
    }
    /// Forward an explicit host action, for example opening a bundled example.
    pub fn host_command(&self,command:&str,argument:&str,cx:&App)->Result<(),String>{
        self.editor.read(cx).host_bridge.dispatch(command,argument)
    }
    /// Resolve the same pane that owns the active editor, including forked audio sessions.
    #[cfg(all(feature="native-host",not(target_family="wasm")))]
    pub fn active_native_playback(&self)->Option<std::rc::Rc<crate::native_host::NativeHost>>{
        self.split_panes.iter().find(|p|p.key==self.split_active())?.host.local.clone().native_playback()
    }
    #[cfg(feature="pd-timing")]
    pub fn select_probe_example(&mut self,id:&str,toggle:bool,cx:&mut Context<Self>)->Result<(),String>{
        self.select_toc(id,toggle,false,cx)
    }
    pub fn session_document(&self,cx:&App)->Result<Option<crate::SessionDocument>,String>{
        self.editor.read(cx).session_document()
    }
    pub fn follow_document(&self,doc:&crate::SessionDocument,cx:&mut App)->Result<(),String>{
        self.editor.update(cx,|e,cx|e.follow_document(doc,cx))
    }
    pub fn apply_stroke(&self,stroke:&crate::audience::Stroke,cx:&mut App)->Option<crate::audience::Stroke>{
        let editor=self.split_panes.iter().find(|p|p.key==self.split_active()).map_or(&self.editor,|p|&p.editor);
        editor.update(cx,|e,cx|e.apply_stroke(stroke,cx))
    }
    pub fn editor_command(&self,command:&str,argument:&str,cx:&mut App)->Result<String,String>{
        if command=="pane-event"{
            let request:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;
            let key=request["key"].as_u64().ok_or("Session key required")?;let command=request["command"].as_str().ok_or("Command required")?;let argument=request["argument"].as_str().unwrap_or("");
            if command=="event"&&self.split_hosts.control_event(argument){return Ok(String::new());}
            let pane=self.split_panes.iter().find(|p|p.key==key).ok_or("Unknown Pd session")?;
            return pane.editor.update(cx,|e,cx|e.command(command,argument,cx));
        }
        self.editor.update(cx,|editor,cx|editor.command(command,argument,cx))
    }
    pub(crate) fn leave_help(&mut self,cx:&mut Context<Self>){self.empty_catalog=false;self.finish_help_audition("replaced",cx);self.help_playback.back(web_time::Instant::now());self.help_pending=None;cx.notify();}
    fn help_back(&mut self,cx:&mut Context<Self>){
        self.editor.update(cx,|e,cx|e.host("help-load",cx));
        self.finish_help_audition("back",cx);
        if self.help_playback.active||self.help_pending.is_some(){self.editor.update(cx,|e,cx|e.host("stop",cx));}
        self.help_playback.back(web_time::Instant::now());self.help_catalog_open=true;cx.notify();
        #[cfg(target_family="wasm")]
        let _=self.editor.read(cx).host_bridge.dispatch("help-catalog-view","true");
    }
    fn publish_help_playlist(&self,cx:&App){
        #[cfg(target_family="wasm")]
        if self.help_playback.active{
            let item=self.help_playback.current();
            let example=item.and_then(|item|self.examples.iter().find(|e|e.id==item.id)).filter(|e|!e.id.starts_with("pd-help-")&&!e.id.starts_with("else-help-")&&!e.id.starts_with("cyclone-help-"));
            let example_link=example.map(|e|{let name=e.path.rsplit('/').next().unwrap_or(&e.path);if self.examples.iter().filter(|other|other.path.rsplit('/').next()==Some(name)).count()>1{e.path.as_str()}else{name}});
            let _=self.editor.read(cx).host_bridge.dispatch("help-playlist-route",&serde_json::json!({"help":if example.is_none(){item.map(|i|&i.id)}else{None},"example":example_link,"duration":self.help_playback.seconds,"paused":!self.help_playback.playing,"filters":self.help_catalog.read(cx).route_filters()}).to_string());
        }
        #[cfg(not(target_family="wasm"))]
        let _=cx;
    }
    fn collect_help_results(&mut self,cx:&mut Context<Self>){
        for result in self.editor.read(cx).host_bridge.take_help_results(){self.help_catalog.update(cx,|catalog,cx|catalog.apply_result(&result,cx));self.last_help_result=Some(crate::help_audition::summary(&result));}
    }
    fn finish_help_audition(&mut self,reason:&str,cx:&mut Context<Self>){
        let Some(mut report)=self.help_audition.take() else{return;};
        let captured=self.editor.update(cx,|e,_|e.end_help_capture());
        report.as_object_mut().unwrap().extend(captured.as_object().unwrap().clone());
        report["finished_at_ms"]=serde_json::json!(crate::help_audition::now_ms());report["completed"]=serde_json::json!(reason=="duration_elapsed");report["reason"]=serde_json::json!(reason);
        report["elapsed_seconds"]=serde_json::json!(self.help_playback.elapsed.as_secs_f64());report["selected_seconds"]=serde_json::json!(self.help_playback.seconds);report["modified"]=serde_json::json!(self.editor.read(cx).dirty);
        if let Some(error)=self.help_playback.error.as_ref(){report["load_error"]=serde_json::json!(error);}
        if let Err(error)=self.editor.read(cx).host_bridge.dispatch("help-audition-save",&report.to_string()){
            report["save_error"]=serde_json::json!(error);report["saved"]=serde_json::json!(false);crate::help_audition::classify(&mut report);self.last_help_result=Some(crate::help_audition::summary(&report));
            self.editor.update(cx,|e,cx|{e.logs.push(format!("Help results: {error}"));cx.notify();});
        }
        self.collect_help_results(cx);
    }
    fn help_load(&mut self,cx:&mut Context<Self>)->Result<(),String>{
        let id=self.help_playback.current().ok_or("No help selection")?.id.clone();
        self.help_audition=Some(serde_json::json!({"kind":"help-audition","schema_version":1,"id":id,"source_sha256":self.help_catalog.read(cx).source_hash(&id),"platform":if cfg!(target_family="wasm"){"wasm"}else if cfg!(target_os="android"){"android"}else{"native"},"editor_version":env!("CARGO_PKG_VERSION"),"started_at_ms":crate::help_audition::now_ms(),"loaded":false,"scope":"Timed help audition: captured Pd stereo signal and console, including manual control messages. Not complete interaction or device-audibility validation."}));
        self.editor.update(cx,|e,_|e.begin_help_capture());
        if let Err(error)=self.editor.read(cx).host_bridge.dispatch("help-audition-begin",&serde_json::json!({"id":id,"seconds":self.help_playback.seconds}).to_string()){if let Some(report)=self.help_audition.as_mut(){report["capture_error"]=serde_json::json!(error);}}
        let generation=self.editor.read(cx).console_generation;
        self.help_pending=Some((id.clone(),generation,web_time::Instant::now(),false));
        self.publish_help_playlist(cx);
        if let Err(error)=self.editor.read(cx).host_bridge.dispatch("example",&id){self.help_pending=None;self.help_playback.pause(web_time::Instant::now());self.help_playback.loading=false;self.help_playback.error=Some(error.clone());self.finish_help_audition("load_error",cx);return Err(error);}
        self.help_catalog_open=false;cx.notify();Ok(())
    }
    fn help_open(&mut self,id:&str,cx:&mut Context<Self>)->Result<(),String>{
        let items=self.help_catalog.read(cx).filtered_items();if !items.iter().any(|i|i.id==id){return Err("Help patch is not in filtered results".into());}self.finish_help_audition("replaced",cx);self.help_playback.open(items,id)?;self.help_load(cx)
    }
    fn help_step(&mut self,delta:isize,cx:&mut Context<Self>)->Result<(),String>{
        if !self.help_playback.active{return Err("Open a help result first".into());}
        let next=self.help_playback.index as isize+delta;if next<0||next as usize>=self.help_playback.items.len(){return Err("End of filtered results".into());}
        self.finish_help_audition("skipped",cx);
        if !self.help_playback.step(delta){return Err("End of filtered results".into());}self.help_load(cx)
    }
    fn help_duration(&mut self,seconds:u64,cx:&mut Context<Self>)->Result<(),String>{self.help_playback.duration(seconds,web_time::Instant::now())?;self.help_catalog.update(cx,|catalog,cx|catalog.set_duration(seconds,cx));self.publish_help_playlist(cx);cx.notify();Ok(())}
    fn help_toggle(&mut self,cx:&mut Context<Self>)->Result<(),String>{
        let now=web_time::Instant::now();
        if self.help_playback.playing{self.help_playback.pause(now);self.editor.update(cx,|e,cx|e.host("stop",cx));}
        else if self.help_playback.completed{self.help_playback.index=0;self.help_playback.play(now);self.help_playback.begin_load();self.help_load(cx)?;}
        else {self.help_playback.play(now);if !self.help_playback.loading{self.editor.update(cx,|e,cx|e.host("start",cx));}}
        self.publish_help_playlist(cx);cx.notify();Ok(())
    }
    fn help_tick(&mut self,cx:&mut Context<Self>){
        self.collect_help_results(cx);
        let now=web_time::Instant::now();
        if let Some((id,generation,since,timed_out))=self.help_pending.clone(){
            let editor=self.editor.read(cx);
            if editor.console_generation!=generation&&editor.sample_id.as_deref()!=Some(id.as_str()){self.leave_help(cx);return;}
            if editor.help_ready(&id,generation){
                self.help_pending=None;self.help_playback.ready(now);if let Some(report)=self.help_audition.as_mut(){report["loaded"]=serde_json::json!(true);}
                if !self.help_playback.active||!self.help_playback.playing{self.editor.update(cx,|e,cx|e.host("stop",cx));}
            }else if !timed_out&&now.saturating_duration_since(since)>std::time::Duration::from_secs(15){
                self.help_playback.pause(now);self.help_playback.error=Some("Help patch did not finish loading; playback paused.".into());
                self.help_pending.as_mut().unwrap().3=true;self.editor.update(cx,|e,cx|e.host("stop",cx));self.finish_help_audition("load_error",cx);
            }
        }else if self.help_playback.active&&self.editor.read(cx).sample_id.as_deref()!=self.help_playback.current().map(|i|i.id.as_str()){
            self.leave_help(cx);return;
        }
        if self.help_playback.tick(now){
            self.finish_help_audition("duration_elapsed",cx);
            if self.help_playback.step(1){let _=self.help_load(cx);}else{self.help_playback.finish();self.editor.update(cx,|e,cx|e.host("stop",cx));}
        }
        if self.help_playback.active{cx.notify();}
    }
    pub(crate) fn help_command(&mut self,argument:&str,cx:&mut Context<Self>)->Result<String,String>{
        let value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;
        let action=value["action"].as_str().unwrap_or("state");
        match action{
            "filter"=>{if self.help_playback.active{self.help_back(cx);}self.help_catalog.update(cx,|catalog,cx|catalog.filter(&value,cx))?;self.help_catalog_open=true;}
            "catalog"|"back"=>self.help_back(cx),
            "random"=>{let items=self.help_catalog.read(cx).filtered_items();if items.is_empty(){return Err("No filtered results".into());}let value=web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).unwrap_or_default().as_nanos() as usize;let id=items[value%items.len()].id.clone();self.help_open(&id,cx)?;},
            "open"=>self.help_open(value["id"].as_str().ok_or("Expected help id")?,cx)?,
            "next"=>self.help_step(1,cx)?,"previous"=>self.help_step(-1,cx)?,
            "play"=>{if !self.help_playback.active{let first=self.help_catalog.read(cx).filtered_items().first().cloned().ok_or("No filtered results")?;self.help_open(value["id"].as_str().unwrap_or(&first.id),cx)?;}else if !self.help_playback.playing{self.help_toggle(cx)?;}},
            "pause"=>{if self.help_playback.playing{self.help_toggle(cx)?;}},
            "duration"=>self.help_duration(value["seconds"].as_u64().ok_or("Expected duration in seconds")?,cx)?,
            "scroll"=>self.help_catalog.update(cx,|catalog,cx|catalog.scroll_to(value["y"].as_f64().ok_or("Expected scroll position")? as f32,cx))?,
            "state"=>{},_=>return Err("Unknown help action".into()),
        }
        cx.notify();let p=&self.help_playback;
        Ok(serde_json::json!({"catalog_scroll":self.help_catalog.read(cx).scroll_offset(),"catalog":self.help_catalog_open,"active":p.active,"playing":p.playing,"loading":p.loading,"completed":p.completed,"index":p.index,"duration":p.seconds,"elapsed":p.elapsed.as_secs_f64(),"current":p.current(),"results":self.help_catalog.read(cx).filtered_items(),"queue":p.items,"error":p.error,"last_result":self.last_help_result}).to_string())
    }
    fn help_toolbar(&self,cx:&mut Context<Self>)->AnyElement {
        use gpui_kit::component::menu::{DropdownMenu,PopupMenuItem};
        let p=&self.help_playback;let seconds=p.seconds;let target=cx.entity().downgrade();
        let title=p.current().map(|i|i.title.clone()).unwrap_or_default();
        let remaining=p.seconds.saturating_sub(p.elapsed.as_secs());
        div().v_flex().flex_shrink_0().gap_1().p_2().border_b_1().border_color(cx.theme().border)
            .child(div().h_flex().flex_wrap().items_center().gap_2()
                .child(Button::new("help-player-back").label("Back to Catalog").small().on_click(cx.listener(|w,_,_,cx|w.help_back(cx))))
                .child(Button::new("help-player-prev").label("Previous").small().disabled(p.index==0).on_click(cx.listener(|w,_,_,cx|{let _=w.help_step(-1,cx);})))
                .child(Button::new("help-player-next").label("Next").small().disabled(p.index+1>=p.items.len()).on_click(cx.listener(|w,_,_,cx|{let _=w.help_step(1,cx);})))
                .child(Button::new("help-player-play").label(if p.playing{"Pause"}else{"Play"}).small().on_click(cx.listener(|w,_,_,cx|{let _=w.help_toggle(cx);})))
                .child(Button::new("help-player-duration").label(format!("{seconds}s â–¾")).small().dropdown_menu(move|mut menu,_,_|{
                    for value in [1u64,2,3,4,5,15,30,60,120,300]{let target=target.clone();menu=menu.item(PopupMenuItem::new(format!("{value} seconds")).checked(seconds==value).on_click(move|_,_,cx|{let _=target.update(cx,|w,cx|{let _=w.help_duration(value,cx);});}));}menu
                }))
                .child(div().text_xs().child(if p.loading{"Loadingâ€¦".into()}else if p.completed{"Finished".into()}else{format!("{}:{:02} remaining",remaining/60,remaining%60)})))
            .child(div().text_sm().child(format!("{} / {} Â· {}",p.index+1,p.items.len(),title)))
             .when_some(self.last_help_result.as_ref(),|bar,result|bar.child(div().text_xs().text_color(rgb(if result["saved"]==true{0x0369a1}else{0xb91c1c})).child(format!("{}: {} Â· {} messages Â· {} errors{}",result["id"].as_str().unwrap_or("Audition"),result["sound_behavior"].as_str().unwrap_or("unknown"),result["console_message_count"],result["console_error_count"],if result["saved"]==true{" Â· saved"}else{" Â· not saved"}))))
            .when_some(p.error.clone(),|bar,error|bar.child(div().text_xs().text_color(rgb(0xb91c1c)).child(error))).into_any_element()
    }
    pub fn new(editor: Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_examples(editor,crate::library::examples(),window,cx)
    }
    pub fn with_examples(editor: Entity<Editor>, examples:Vec<crate::library::Example>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_examples_and_tools(editor,examples,true,window,cx)
    }
    pub(crate) fn with_examples_and_tools(editor: Entity<Editor>, mut examples:Vec<crate::library::Example>, shell_tools:bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_bounds(window,|_,window,cx|crate::window_state::record("main",window,cx)).detach();
        cx.on_app_quit(|_,_|{crate::window_state::flush();async{}}).detach();
        let split_hosts=crate::split_view::Hosts::new(editor.read(cx).host_bridge.clone());
        let split_host=crate::split_view::Host::new(split_hosts.clone(),0).expect("Primary Pd session");editor.update(cx,|e,_|{e.host_bridge=split_host.clone();e.shared_toolbar=true;e.workspace_overlay=true;});
        let split_workspace=cx.entity().downgrade();let split_view=cx.new(|_|crate::split_view::PanelView{key:0,editor:editor.clone(),workspace:split_workspace,bounds:Default::default(),drop_preview:None});
        let split_panes=vec![crate::split_view::Pane{key:0,example:editor.read(cx).sample_id.clone(),editor:editor.clone(),host:split_host,view:split_view,loaded:true}];
        let mut ids=examples.iter().map(|example|example.id.clone()).collect::<std::collections::BTreeSet<_>>();
        examples.extend(crate::library::help_examples().into_iter().filter(|example|ids.insert(example.id.clone())));
        examples.extend(crate::library::tests().into_iter().filter(|example|ids.insert(example.id.clone())));
        crate::control::register(&editor,&examples,cx.entity().downgrade(),window.window_handle());
        let help_groups=crate::help_search::groups(&examples);
        let help_catalog=cx.new(|cx|crate::help_catalog::HelpCatalog::new(&help_groups,&examples,window,cx));
        cx.subscribe(&help_catalog,|workspace,_,event,cx|{
            let result=match event{
                crate::help_catalog::Event::Open(id)=>workspace.help_open(id,cx),
                crate::help_catalog::Event::Duration(seconds)=>workspace.help_duration(*seconds,cx),
                crate::help_catalog::Event::Play=>workspace.help_command("{\"action\":\"play\"}",cx).map(|_|()),
                crate::help_catalog::Event::Back=>{workspace.help_catalog_open=false;
                    #[cfg(target_family="wasm")]
                    let _=workspace.editor.read(cx).host_bridge.dispatch("help-catalog-view","false");
                    Ok(())},
            };
            if let Err(error)=result{workspace.editor.update(cx,|editor,cx|{editor.logs.push(error);cx.notify();});}cx.notify();
        }).detach();
        for result in editor.read(cx).host_bridge.take_help_results(){help_catalog.update(cx,|catalog,cx|catalog.apply_result(&result,cx));}
        let help_search=cx.new(|cx|combobox::ComboboxState::new(searchable_list::SearchableVec::new(help_groups),vec![],window,cx).searchable(true));
        cx.subscribe(&help_search,|workspace,state,event,cx|{
            if let combobox::ComboboxEvent::Change(values)=event{if let Some(id)=values.first(){workspace.leave_help(cx);workspace.help_catalog_open=false;cx.notify();
                if let Err(error)=workspace.editor.read(cx).host_bridge.dispatch("example",id){workspace.editor.update(cx,|editor,cx|{editor.logs.push(error);cx.notify();});}
                let state=state.clone();cx.defer(move|cx|state.update(cx,|state,cx|state.clear_selection(cx)));
            }}
        }).detach();
        let _=shell_tools;
        if let Err(error)=editor.read(cx).host_bridge.dispatch("test-assets",&crate::library::test_bundle()){editor.update(cx,|editor,_|editor.logs.push(error));}
        let monitor=cx.new(|_|crate::monitor::VuMonitor::new());
        cx.subscribe(&monitor,|workspace,_,event,cx|{
            let host=workspace.editor.read(cx).host_bridge.clone();
            match event{
                crate::monitor::Event::Close=>{workspace.monitor_visible=false;workspace.monitor.update(cx,|m,cx|{m.breakout.return_to_app(cx);cx.notify();});},
                crate::monitor::Event::Mute=>host.mute_output(!workspace.monitor.read(cx).muted),
                crate::monitor::Event::Volume(value)=>host.volume_output(*value as f32/100.),
            }cx.notify();
        }).detach();
        cx.spawn(async move |workspace,cx|{let mut was_speaking=false;let mut conversation_tick=0_u8;loop{
            cx.background_executor().timer(std::time::Duration::from_millis(33)).await;
            if workspace.update(cx,|workspace,cx|{conversation_tick=(conversation_tick+1)%3;if conversation_tick==0{workspace.assistant_panel.update(cx,|panel,cx|panel.sync_canvas(cx));}workspace.help_tick(cx);cx.defer(|cx|crate::control::assist_tick(cx));let speaking=crate::speech::state()["speaking"]==true;if speaking||was_speaking{cx.notify();}was_speaking=speaking;if workspace.monitor_visible{
                {let data=workspace.split_hosts.levels();
                    workspace.monitor.update(cx,|monitor,cx|monitor.update_levels(crate::monitor::Levels{rms:[data[2],data[3]],peak:[data[4],data[5]]},true,data[1]>0.,(data[6]*100.).round() as u8,cx));
                }cx.notify();
            }}).is_err(){break;}
        }}).detach();
        let menu_state = editor.read(cx).menu_state();
        gpui_kit::component::GlobalState::global_mut(cx).set_app_menus(pd_menus(menu_state,&[]));
        let focus=cx.focus_handle();
        let menu_bar = crate::menu_bar::PdMenuBar::new(cx.entity().downgrade(),focus.clone(),cx);
        let ui_targets=help_catalog.read(cx).targets.clone();
        let document_header_visible=Rc::new(std::cell::Cell::new(true));
        let mut skin=None;
        let dock=cx.new(|cx|{let s=DockSkin::new(cx);skin=Some(s.clone());DockArea::new("pd-dock",Some(1),window,cx).with_renderer(crate::document_chrome::DocumentChrome::new(s,document_header_visible.clone()))});
        let skin=skin.expect("Dock skin constructed");
        skin.set_collapsed_tab_bar_visible(false,cx);
        let console = cx.new(|cx| Console {
            requested:false,console_generation:editor.read(cx).console_generation,
            editor: editor.clone(),
            output:cx.new(|cx|TextareaState::new(window,cx).rows(10)),group:None,zoomed:false,tail_revision:0,
            focus: cx.focus_handle(),
        });
        let assistant_panel=cx.new(|cx|crate::assistant_panel::AssistantPanel{conversation_editor:None,editor:editor.clone(),input:cx.new(|cx|TextareaState::new(window,cx).rows(2)),reading_scroll:ScrollHandle::new(),reader:Default::default(),message_rows:Vec::new(),focus:cx.focus_handle(),inbox:Default::default(),bridge:None,remote_status:String::new(),error:None,replay_messages:None,#[cfg(all(feature="mcp",not(target_family="wasm")))]chat:crate::codex_chat::Chat::new()});
        if {let saved=crate::window_state::get("assistant");saved.detached||saved.visible}{assistant_panel.update(cx,|p,cx|p.show_overlay(cx));}
        let mcp_panel=cx.new(|cx|crate::mcp_panel::McpPanel{assistant:assistant_panel.clone(),focus:cx.focus_handle()});
        #[cfg(all(feature="mcp",not(target_family="wasm")))]{let panel=assistant_panel.downgrade();cx.spawn(async move|_,cx|{let mut was_running=false;loop{cx.background_executor().timer(std::time::Duration::from_millis(100)).await;if panel.update(cx,|panel,cx|{let running=panel.chat.state.lock().unwrap().running;if running||was_running{cx.notify();}was_running=running;}).is_err(){break;}}}).detach();}
        cx.observe(&assistant_panel,|_,_,cx|cx.notify()).detach();
        cx.observe(&editor,{let panel=assistant_panel.clone();move|_,_,cx|panel.update(cx,|_,cx|cx.notify())}).detach();
        let source=cx.new(|cx|SourcePanel{viewport:Default::default(),pending_line:None,selected_line:None,jump_until:None,editor:editor.clone(),text:cx.new(|cx|TextareaState::new(window,cx).rows(1).soft_wrap(false)),focus:cx.focus_handle(),generation:0,scope:0,baseline:String::new(),draft:false,error:None,pending:None,zoomed:false,group:None});
        cx.observe(&editor,{let source=source.clone();move|_,_,cx|source.update(cx,|_,cx|cx.notify())}).detach();
        source.update(cx,|panel,cx|cx.subscribe(&panel.text,|panel,_,event,cx|{if matches!(event,gpui_kit::component::input::InputEvent::Change){panel.changed(cx);}}).detach());
        let script=cx.new(|cx|{let editor_observer=cx.observe(&editor,|panel:&mut JavaScriptConsole,editor,cx|panel.editor_changed(editor,cx));JavaScriptConsole{editor_observer:Some(editor_observer),tail_revision:0,output_revision:0,requested:false,pending_source:None,editor:editor.clone(),output_text:cx.new(|cx|TextareaState::new(window,cx).rows(5)),group:None,zoomed:false,input:cx.new(|cx|TextareaState::new(window,cx).rows(3).default_value(include_str!("console-tone.js"))),output:vec![],console_generation:editor.read(cx).console_generation,running:false,script_name:"onload".into(),focus:cx.focus_handle(),generation:Rc::new(std::cell::Cell::new(0)),scheduled:Rc::new(std::cell::RefCell::new(Vec::new()))}});
        #[cfg(all(feature = "shell", not(target_family = "wasm")))]
        let shell = shell_tools.then(||crate::scripting::init(editor.clone(), window, cx));
        #[cfg(all(feature = "shell", not(target_family = "wasm")))]
        let shell_panel = shell.as_ref().map(|shell|cx.new(|cx| ScriptPanel {
            root: shell.1.clone(),
            focus: cx.focus_handle(),
        }));
        cx.observe(&editor, |workspace, editor, cx| {
            editor.update(cx, |editor, _| editor.sync_live());
            if workspace.editor!=editor{return;}let state = editor.read(cx).menu_state();
            if workspace.menu_state != state {
                workspace.menu_state = state;
                let mut menus=pd_menus(state,&workspace.window_menu_state(cx));menus.extend(workspace.menu_extensions.clone());
                gpui_kit::component::GlobalState::global_mut(cx).set_app_menus(menus);
                workspace.menu_bar.update(cx, |bar, cx| bar.reload(cx));
            }
            cx.notify();
        })
        .detach();
        cx.observe(&editor, {
            let console = console.clone();
            move |_, editor, cx| console.update(cx, |panel, cx| {let generation=editor.read(cx).console_generation;if panel.console_generation!=generation{panel.console_generation=generation;panel.requested=false;}cx.notify();})
        })
        .detach();
        let document_area=cx.new(|_|crate::split_view::DocumentArea{layout:crate::split_view::Layout::Pane(0),views:vec![split_panes[0].view.clone()]});
        dock.update(cx, |d, cx| {
            let bottom = DockLayout::tabs().panel_view(panel_handle(source.clone()), cx).panel_view(panel_handle(console.clone()),cx);
            let bottom = bottom.panel_view(panel_handle(script.clone()), cx).panel_view(panel_handle(mcp_panel.clone()),cx).panel_view(panel_handle(assistant_panel.clone()),cx);
            #[cfg(all(feature = "shell", not(target_family = "wasm")))]
            let bottom = if let Some(shell_panel)=shell_panel {bottom.panel_view(panel_handle(shell_panel), cx)}else{bottom};
            d.set_center(bottom,window,cx);
        });
        Self {
            #[cfg(test)]assistant_geometry_scans:0,
            assistant_float:None,sidebar_content_bottom:Default::default(),assistant_auto:None,assistant_layout_key:0,
            group:None,arrangement_pending:None,assistant_canvas:crate::split_view::ASSISTANT_SCRATCH,scratch_dismissed:false,session_dismissed:false,empty_catalog:false,split_selection_explicit:false,session_keys:vec![],session_source:String::new(),scratch_template:String::new(),session_materialized:Default::default(),document_area,pending_toc_drop:None,split_focus:None,split_focus_request:None,split_activate_request:None,split_size:[0.;2],split_fit:Default::default(),split_multi:false,split_hosts,split_panes,split_selection:Default::default(),split_visible:vec![0],split_layout:None,split_loading:None,split_queue:Default::default(),split_next:1,
            focus,rendered_help_catalog_open:false,
            monitor,monitor_visible:{let saved=crate::window_state::get("vu-monitor");saved.detached||saved.visible},
            assist_assets:Vec::new(),window_mode:Default::default(),document_header_visible,menu_visible:true,menu_extensions:Vec::new(),
            editor,
            menu_bar,
            window_menu_state:vec![],
            menu_state,help_search,help_catalog,help_catalog_open:false,help_playback:Default::default(),help_pending:None,help_audition:None,last_help_result:None,
            dock,
            _skin: skin,
            sidebar:Default::default(),sidebar_drag_start:Rc::new(std::cell::Cell::new(0.)),toc_selected:None,toc_generation:0,toc_revision:0,toc_versions:Default::default(),toc_path:vec![],toc_reveal:Rc::new(std::cell::Cell::new(0)),status:Default::default(),statusbar_visible:true,dock_visible:true,pending_dock:None,demo_dock_restore:None,dock_explicit:false,ui_targets,ui_prepared:None,window_pointer:None,user_pointer:None,user_pointer_sample:None,window_size:[0.,0.],toc_prepared:None,dock_open:false,dock_selected:"source".into(),dock_height:260.,dock_progress:0.,dock_applied:260.,last_pd_output:Default::default(),last_js_output:Default::default(),source,assistant_panel,mcp_panel,
            console,script,
            examples,
            #[cfg(all(feature = "shell", not(target_family = "wasm")))]
            _shell: shell,
        }
    }
}
impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut ids=self.examples.iter().map(|e|e.id.clone()).collect::<std::collections::BTreeSet<_>>();
        let added=crate::library::help_examples().into_iter().filter(|e|ids.insert(e.id.clone())).collect::<Vec<_>>();
        if !added.is_empty(){
            self.examples.extend(added);
            self.help_catalog.update(cx,|catalog,cx|catalog.add_examples(&self.examples,cx));
            self.help_search=cx.new(|cx|combobox::ComboboxState::new(searchable_list::SearchableVec::new(crate::help_search::groups(&self.examples)),vec![],window,cx).searchable(true));
            cx.subscribe(&self.help_search,|workspace,_,event,cx|{
                if let combobox::ComboboxEvent::Change(values)=event{if let Some(id)=values.first(){workspace.leave_help(cx);workspace.help_catalog_open=false;if let Err(error)=workspace.editor.read(cx).host_bridge.dispatch("example",id){workspace.editor.update(cx,|e,cx|{e.logs.push(error);cx.notify();});}}}
            }).detach();
            crate::control::register(&self.editor,&self.examples,cx.entity().downgrade(),window.window_handle());
        }


        self.arrangement_tick(window,cx);
        crate::window_state::update("vu-monitor",cx,|p|p.visible=self.monitor_visible);
        let assistant_visible=self.assistant_panel.read(cx).conversation_target().read(cx).assistant_document.visible;
        crate::window_state::update("assistant",cx,|p|p.visible=assistant_visible);
        self.split_tick(window,cx);
        let parent=self.split_focus.is_some()||self.split_visible.iter().any(|key|[crate::split_view::ASSISTANT_SCRATCH,crate::split_view::ASSISTANT_SESSION].contains(key));self.editor.update(cx,|e,_|e.multi_view_parent=parent);
        let menu_state=self.editor.read(cx).menu_state();if self.menu_state!=menu_state{self.menu_state=menu_state;self.window_menu_state.clear();}
        let assistant_activity=self.assistant_activity(cx);let assistant_overlay=self.session_overlay(window,cx);let focused_overview=self.focused_overview(window,cx);
        let shown=self.window_menu_state(cx);
        if self.window_menu_state!=shown{
            self.window_menu_state=shown.clone();
            let mut menus=pd_menus(self.menu_state,&shown);menus.extend(self.menu_extensions.clone());
            gpui_kit::component::GlobalState::global_mut(cx).set_app_menus(menus);
            self.menu_bar.update(cx,|bar,cx|bar.reload(cx));
        }
        self.window_size=[f32::from(window.viewport_size().width),f32::from(window.viewport_size().height)];
        let demo_height=self.editor.read(cx).agent_canvas_height();
        if demo_height.is_none(){if let Some(height)=self.demo_dock_restore.take(){self.dock_height=height;self.pending_dock=Some((None,true));}}
        if self.dock_open&&!self.dock_explicit{if let Some(height)=demo_height.filter(|h|*h<160.){let wanted=self.dock_height-(160.-height);let minimum=if self.dock_selected=="assistant"{260.}else{100.};if wanted<minimum{self.demo_dock_restore.get_or_insert(self.dock_height);self.pending_dock=Some((None,false));}else if (wanted-self.dock_height).abs()>0.5{self.dock_height=wanted;self.dock_applied=wanted;window.request_animation_frame();}}}

        let editor=self.editor.read(cx);let script=self.script.read(cx);
        let pd_stamp=(editor.console_generation,editor.console_revision,editor.logs.len(),editor.logs.last().cloned().unwrap_or_default());
        let js_stamp=(editor.console_generation,editor.script_revision.wrapping_add(script.output_revision),editor.script_logs.len()+script.output.len(),script.output.last().or_else(||editor.script_logs.last()).cloned().unwrap_or_default());
        let pd_count=if pd_stamp.0!=self.last_pd_output.0{pd_stamp.2}else{pd_stamp.1.saturating_sub(self.last_pd_output.1).max(1) as usize};
        let pd_new=pd_stamp!=self.last_pd_output&&pd_stamp.2>0&&editor.logs.iter().rev().take(pd_count).any(|line|!crate::assistant_console::is_error(line)&&!line.starts_with("verbose("));let js_new=js_stamp!=self.last_js_output&&js_stamp.2>0;
        let had_output=self.last_pd_output.2+self.last_js_output.2>0;let has_output=pd_stamp.2+js_stamp.2>0;
        let script_overlay_lines=if js_new{Some(script.output.iter().chain(editor.script_logs.iter()).cloned().collect::<Vec<_>>())}else if js_stamp.0!=self.last_js_output.0||js_stamp.2==0&&self.last_js_output.2>0{Some(vec![])}else{None};
        self.last_pd_output=pd_stamp;self.last_js_output=js_stamp;
        if let Some(lines)=script_overlay_lines{self.editor.update(cx,|editor,cx|editor.show_script_output(&lines,cx));}

        if self.pending_dock.is_none(){
            if pd_new&&!self.dock_explicit{self.pending_dock=Some((Some("pd".into()),true));}
            else if !self.dock_explicit&&had_output&&!has_output&&!(self.dock_selected=="pd"&&self.console.read(cx).requested){self.pending_dock=Some((None,false));}
        }
        if let Some((panel,open))=self.pending_dock.take(){
            self.dock_open=open;if let Some(panel)=panel.as_ref(){self.dock_selected=panel.clone();}
            let id=panel.as_deref().map(|p|match p{"pd"=>self.console.entity_id(),"javascript"=>self.script.entity_id(),"mcp"=>self.mcp_panel.entity_id(),"assistant"=>self.assistant_panel.entity_id(),_=>self.source.entity_id()});
            if let Some(id)=id{self.dock.update(cx,|dock,cx|dock.select_panel(id.into(),window,cx));}
        }
        let progress=gpui_kit::base::transition("pd-dock-reveal",if self.dock_visible&&self.dock_open{1_f32}else{0_f32},gpui_kit::base::Transition::new(std::time::Duration::from_millis(220)),window,cx);
        self.dock_progress=progress;let dock_zoomed=self.dock_open&&self.dock.read(cx).is_zoomed();
        let dock_extent=progress*self.dock_height;
        // Menus dispatch through the previously focused view. Switching Help
        // removes that view, so keep their action context in the workspace.
        if self.rendered_help_catalog_open!=self.help_catalog_open{
            self.focus.focus(window,cx);
            self.rendered_help_catalog_open=self.help_catalog_open;
        }
        let editor = self.editor.clone();
        let workspace=cx.entity().downgrade();
        let sections=crate::library::catalog_tree(&self.examples);
        let selected=self.editor.read(cx).sample_id.clone();let generation=self.editor.read(cx).console_generation;
        if self.toc_selected!=selected||self.toc_generation!=generation{
            self.toc_prepared=None;self.toc_selected=selected;self.toc_generation=generation;self.toc_revision=self.toc_revision.wrapping_add(1);self.toc_path.clear();
            if let Some(index)=self.examples.iter().position(|e|Some(e.id.as_str())==self.toc_selected.as_deref()){
                for section in &sections{if let Some(path)=crate::workspace_ui::catalog_path(&section.entries,index){self.toc_path.push(section.name.clone());for(key,name)in path{self.toc_versions.insert(key,self.toc_revision);self.toc_path.push(name);}self.toc_path.push(self.examples[index].title.clone());self.toc_reveal.set(3);break;}}
            }
        }

        let main_sections=sections.iter().filter(|section|section.name!="Help").collect::<Vec<_>>();
        let sidebar_title=if main_sections.len()==1&&main_sections[0].name!="Music examples"{main_sections[0].name.clone()}else{"Pure Data".into()};
        let (position,width)=self.monitor.read(cx).geometry(window.viewport_size());
        *crate::MONITOR_REGION.lock().unwrap()=(self.monitor_visible&&!self.monitor.read(cx).breakout.active()).then_some([position[0],position[1],width,112.]);
        div()
            .on_drag_move(cx.listener(|this,event:&DragMoveEvent<SidebarResize>,window,cx|{let drag=event.drag(cx);this.sidebar.width=(drag.width+f32::from(event.event.position.x)-drag.start.get()).clamp(140.,720.).min((f32::from(window.viewport_size().width)-100.).max(140.));cx.notify();}))
            .track_focus(&self.focus)
            .relative()
            .on_mouse_move(cx.listener(|this,event:&MouseMoveEvent,window,cx|{if this.monitor.read(cx).dragging(){this.monitor.update(cx,|monitor,cx|monitor.drag_to(event.position,window,cx));}}))
            .on_mouse_up(MouseButton::Left,cx.listener(|this,event:&MouseUpEvent,window,cx|{this.monitor.update(cx,|monitor,cx|{if monitor.dragging(){monitor.drag_to(event.position,window,cx);}monitor.end_drag();});cx.notify();}))
            .on_mouse_up_out(MouseButton::Left,cx.listener(|this,event:&MouseUpEvent,window,cx|{this.monitor.update(cx,|monitor,cx|{if monitor.dragging(){monitor.drag_to(event.position,window,cx);}monitor.end_drag();});cx.notify();}))
            .v_flex()
            .on_action(cx.listener(|e, action: &PdMenuAction, window, cx| {
                e.menu_action(action,window,cx);
            }))
            .on_action(cx.listener(|e,_:&crate::editor::ShowConsole,_,cx|{let _=e.dock_command("{\"panel\":\"pd\"}",cx);}))
            .on_action(cx.listener(|e,_:&crate::editor::ShowJavaScript,_,cx|{let _=e.dock_command("{\"panel\":\"javascript\"}",cx);}))
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .when(self.menu_visible&&!matches!(self.window_mode.control_menu,Some("fullwindow-maximize"|"fullwindow-close")),|view|view.child(div().flex_shrink_0().child(self.menu_bar.clone())))
            .when(!self.assist_assets.is_empty(),|view|view.child(div().id("bundled-assist-controls").h_flex().flex_shrink_0().items_center().gap_2().px_2().py_1().overflow_x_scroll()
                .children(self.assist_assets.clone().into_iter().map(|asset|Button::new(SharedString::from(format!("assist-asset-{}",asset.id))).label(format!("Play {}",asset.title)).small().on_click(move|_,_,cx|{let id=asset.id.clone();cx.defer(move|cx|{if let Err(error)=crate::control::execute("editor","assist",&serde_json::json!({"action":"asset","id":id,"play":true}).to_string(),cx){let _=crate::control::execute("editor","status",&serde_json::json!({"text":error}).to_string(),cx);}});})))
                .child(Button::new("asset-assist-pause").label("Pause").small().on_click(|_,_,cx|cx.defer(|cx|{let _=crate::control::execute("editor","assist","{\"action\":\"pause\"}",cx);})))
                .child(Button::new("asset-assist-resume").label("Resume").small().on_click(|_,_,cx|cx.defer(|cx|{let _=crate::control::execute("editor","assist","{\"action\":\"play\"}",cx);})))
                .child(Button::new("asset-assist-stop").label("Stop").small().on_click(|_,_,cx|cx.defer(|cx|{let _=crate::control::execute("editor","assist","{\"action\":\"stop\"}",cx);})))
            ))
            .child(
                div()
                    .h_flex()
                    .flex_1()
                    .min_h_0()
                    .when(true,|d| {
                        d.child(
                            div().relative().h_full().flex_shrink_0()
                            .child(Sidebar::new("pd-sidebar").collapsible(gpui_kit::component::sidebar::SidebarCollapsible::Offcanvas).collapsed(!self.sidebar.visible)
                                .w(px(self.sidebar.width.min((f32::from(window.viewport_size().width)-100.).max(140.))))
                                .header(
                                    SidebarHeader::new().flex_col().items_stretch().gap_1()
                                        .child(gpui_kit::component::checkbox::Checkbox::new("toc-multi-select").label("Select multiple").checked(self.split_multi).on_click(cx.listener(|this,checked:&bool,_,cx|{this.split_multi=*checked;cx.notify();})))
                                        .child(div().h_flex().w_full().justify_between().gap_2().child(div().text_size(px(12.)).font_bold().child(sidebar_title.clone())).child(Button::new("toggle-sidebar").label("Sidebar").small().on_click(cx.listener(|this,_,window,cx|{this.focus.focus(window,cx);this.sidebar.visible=!this.sidebar.visible;cx.notify();})))),
                                )
                                .children(sections.into_iter().map(|section|{
                                    let is_help=section.name=="Help";
                                    let mut group=SidebarGroup::new(if is_help||section.name==sidebar_title{String::new()}else{section.name}).child(SidebarMenu::new().children(
                                        catalog_items(&section.entries,&self.examples,&editor,self.editor.read(cx).sample_id.as_deref(),&workspace,&self.toc_versions,&self.toc_reveal,self.toc_prepared.as_deref().or(self.editor.read(cx).sample_id.as_deref()),&self.ui_targets,&self.split_selection.ids)
                                    ));
                                    if is_help{let search=self.help_search.clone();let workspace=workspace.clone();group=group.suffix(move|window,_|{let workspace=workspace.clone();let search_workspace=workspace.clone();div().on_mouse_down(gpui::MouseButton::Left,move|_,_,cx|{let _=search_workspace.update(cx,|w,cx|w.editor.update(cx,|e,cx|e.host("help-load",cx)));}).h_flex().w_full().justify_between().gap_2().child(link::Link::new("help-catalog-link").child("Catalog").on_click(move|_,_,cx|{let _=workspace.update(cx,|workspace,cx|{workspace.help_back(cx);});})).child(combobox::Combobox::new(&search).small().w(px(138.)).placeholder("Search catalog...").search_placeholder("Search catalog...").highlight_matches(true).menu_width(px((f32::from(window.viewport_size().width)-24.).min(420.))))});}
                                    group
                                }))
                                .child(SidebarGroup::new("").child(
                                    SidebarMenu::new().child(
                                        SidebarMenuItem::new("Put").id("put-tools").text_size(px(11.)).click_to_toggle(true).default_open(false).children(
                                            [
                                                ("Object", "obj", "osc~ 440"),
                                                ("Message", "msg", "bang"),
                                                ("Comment", "text", "comment"),
                                                ("Multiply signal", "obj", "*~ 0.05"),
                                                ("Audio output", "obj", "dac~"),
                                                ("Receive", "obj", "r frequency"),
                                                ("Subpatch", "subpatch", "new-subpatch"),
                                                ("Array", "graph", "new-array"),
                                                ("Bang", "obj", "bng 20 250 50 0 empty empty empty 0 -8 0 10 #fcfcfc #000000 #000000"),
                                                ("Toggle", "obj", "tgl 20 0 empty empty empty 0 -8 0 10 #fcfcfc #000000 #000000 0 1"),
                                                ("Horizontal slider", "obj", "hsl 128 20 0 127 0 0 empty empty empty 0 -8 0 10 #fcfcfc #000000 #000000 0 1"),
                                                ("Vertical slider", "obj", "vsl 20 128 0 127 0 0 empty empty empty 0 -8 0 10 #fcfcfc #000000 #000000 0 1"),
                                                ("Radio", "obj", "hradio 20 1 0 8 empty empty empty 0 -8 0 10 #fcfcfc #000000 #000000 0"),
                                                ("Number", "obj", "nbx 5 20 -1000 1000 0 0 empty empty empty 0 -8 0 10 #fcfcfc #000000 #000000 0 256"),
                                                ("Canvas", "obj", "cnv 15 100 60 empty empty panel 4 12 0 12 #e0e0e0 #000000 0"),
                                                ("VU meter", "obj", "vu 20 120 empty empty -1 -8 0 10 #404040 #000000 1 0"),
                                            ]
                                            .into_iter()
                                            .map(
                                                |(label, kind, text)| {
                                                    let editor = editor.clone();
                                                    SidebarMenuItem::new(label).text_size(px(11.)).on_click(
                                                        move |_, window, cx| {
                                                            editor.update(cx, |e, cx| {
                                                                e.add(kind, text, window, cx)
                                                            })
                                                        },
                                                    )
                                                },
                                            ),
                                        ),
                                    ),
                                )).child({let bottom=self.sidebar_content_bottom.clone();SidebarGroup::new("").child(SidebarMenu::new()).suffix(move|_,_|{let bottom=bottom.clone();canvas(move|b,_,_|bottom.set(f32::from(b.origin.y)+f32::from(b.size.height)),|_,_,_,_|{}).h(px(1.)).w(px(1.))})}) )
                            .when(self.sidebar.visible,|d|d.child(gpui_kit::component::resizable::resize_handle("pd-sidebar-resize",Axis::Horizontal).inside(gpui_kit::component::resizable::HandleEdge::Trailing)
                                .on_mouse_down(MouseButton::Left,{let start=self.sidebar_drag_start.clone();move|event,_,cx|{start.set(f32::from(event.position.x));cx.stop_propagation();}})
                                .on_drag(SidebarResize{width:self.sidebar.width,start:self.sidebar_drag_start.clone()},|info,_,_,cx|{cx.stop_propagation();cx.new(|_|info.clone())}))),
                        )
                    })
                    .child(
                        div()
                            .v_flex().flex_1()
                            .min_w_0().min_h_0()
                            .size_full()
                            .when(self.document_header_visible.get(),|view|view.child(self.shared_document_header(window,cx))).when(self.editor.read(cx).toolbar_visible,|view|view.child(self.editor.update(cx,|e,cx|e.document_toolbar(window,cx)))).when(self.help_catalog_open,|view|view.child(div().flex().when(f32::from(window.viewport_size().width)<800.,|d|d.flex_col()).flex_1().min_h_0().min_w_0().when(self.empty_catalog,|d|d.child(div().flex_1().min_h_0().min_w_0().overflow_hidden().child(self.document_area.clone().cached(StyleRefinement::default().size_full())))).child(div().flex_1().min_h_0().min_w_0().overflow_hidden().child(self.help_catalog.clone())))).when(!self.help_catalog_open,|view|view.when(self.help_playback.active,|view|view.child(self.help_toolbar(cx))).child(div().v_flex().flex_1().min_h_0().overflow_hidden() .when(!dock_zoomed,|view|view.child(div().v_flex().flex_1().min_h_0().child(self.document_area.clone().cached(StyleRefinement::default().size_full()))).when_some(focused_overview,|view,overview|view.child(overview)))
                .when(progress>0.,|view|view.child(div().id("pd-tools-dock").min_h_0().overflow_hidden().when(dock_zoomed,|d|d.flex_1()).when(!dock_zoomed,|d|d.h(px(dock_extent)).flex_shrink_0()).child(self.dock.clone().cached(StyleRefinement::default().size_full())))))),
                    ),
            )
            .when_some(assistant_overlay,|view,overlay|view.child(overlay))
            .when(self.window_mode.show_controls(window.is_fullscreen()),|view|view.child(div().id("fullwindow-controls").absolute().top_0().right_0().w(px(if cfg!(target_family="wasm"){84.}else{104.})).h(px(28.)).h_flex().items_center().bg(rgba(0xffffffcc))
                .when(!cfg!(target_family="wasm"),|view|view.child(div().id("fullwindow-drag").w(px(20.)).h(px(28.)).cursor_move().window_control_area(WindowControlArea::Drag).on_mouse_down(MouseButton::Left,|_,window,cx|{cx.stop_propagation();crate::window_mode::WindowMode::move_window(window);})))
                .children([("fullwindow-minimize",IconName::WindowMinimize),("fullwindow-maximize",if window.is_maximized()||window.is_fullscreen(){IconName::WindowRestore}else{IconName::WindowMaximize}),("fullwindow-close",IconName::WindowClose)].into_iter().map(|(id,icon)|{
                    div().id(id).role(Role::Button).aria_label(match id{"fullwindow-minimize"=>"Minimize","fullwindow-maximize"=>if window.is_maximized()||window.is_fullscreen(){"Restore"}else{"Maximize"},_=>"Close"}).w(px(28.)).h(px(28.)).flex().items_center().justify_center().cursor_pointer().rounded_sm().hover(|style|style.bg(rgba(0x00000018)))
                        .on_mouse_down(MouseButton::Left,cx.listener(move|this,event:&MouseDownEvent,window,cx|{this.begin_window_control(id,event.position,window,cx);cx.stop_propagation();}))
                        .on_click(cx.listener(move|this,_,_,cx|{cx.stop_propagation();if this.window_mode.click_control(){this.window_mode.control_menu=if this.window_mode.control_menu==Some(id){None}else{Some(id)};cx.notify();}}))
                        .child(Icon::new(icon).small())
                }))))
            .when(self.window_mode.show_controls(window.is_fullscreen()),|view|view.when_some(self.window_mode.control_menu,|view,id|{
                view.child(div().id("fullwindow-hold-menu").on_mouse_down_out(cx.listener(|this,event:&MouseDownEvent,_,cx|{
                    if f32::from(event.position.y)>30.||f32::from(event.position.x)<this.window_size[0]-104.{this.window_mode.control_menu=None;cx.notify();}
                })).absolute().top(px(30.)).right(px(4.)).bg(cx.theme().background).border_1().border_color(cx.theme().border).rounded_md().shadow_md().p_1()
                    .when(id=="fullwindow-close",|menu|menu.child(self.menu_bar.clone()))
                    .when(id=="fullwindow-maximize",|menu|menu.child(div().v_flex().children([
                        ("Fullwindow",false,false),("Fullwindow /w controls",false,true),
                        ("Fullscreen",true,false),("Fullscreen /w controls",true,true)
                    ].into_iter().enumerate().map(|(index,(label,fullscreen,controls))|{
                        let active=window.is_fullscreen()==fullscreen&&if fullscreen{self.window_mode.fullscreen_controls==controls}else{self.window_mode.enabled&&self.window_mode.controls==controls};
                        Button::new(("window-mode",index)).label(if active{format!("\u{2713} {label}")}else{label.to_owned()}).ghost().justify_start()
                            .on_click(cx.listener(move|this,_,window,cx|this.select_window_mode(fullscreen,controls,window,cx)))
                            .on_prepaint({let host=self.editor.read(cx).host_bridge.clone();move|bounds,window,_|{
                                #[cfg(target_family="wasm")]
                                {let size=window.viewport_size();let _=host.dispatch("window-mode-target",&serde_json::json!({"id":index,"fullscreen":fullscreen,"controls":controls,"rect":[f32::from(bounds.origin.x),f32::from(bounds.origin.y),f32::from(bounds.size.width),f32::from(bounds.size.height)],"viewport":[f32::from(size.width),f32::from(size.height)]}).to_string());}
                                #[cfg(not(target_family="wasm"))]let _=(&host,bounds,window);
                            }})
                    }))))
                    .when(id=="fullwindow-minimize",|menu|{
                        let open=self.dock_visible&&self.pending_dock.as_ref().map(|p|p.1).unwrap_or(self.dock_open);
                        menu.child(div().v_flex()
                            .child(Button::new("window-dock").accessibility_label("Dock").ghost().justify_start().child(div().font_family(if cfg!(target_family="wasm")&&open{"Inter"}else if cfg!(target_family="wasm"){"Inter Variable"}else{".SystemUIFont"}).when(open,|label|label.font_bold()).child("Dock"))
                                .on_click(cx.listener(|this,_,window,cx|{
                                    let open=!(this.dock_visible&&this.pending_dock.as_ref().map(|p|p.1).unwrap_or(this.dock_open));
                                    this.dock_visible=open;
                                    if !open{this.dock.update(cx,|dock,cx|dock.set_zoomed_out(window,cx));}
                                    let _=this.dock_command(&serde_json::json!({"open":open}).to_string(),cx);cx.notify();
                                })))
                            .when(!cfg!(target_family="wasm"),|menu|menu.child(Button::new("window-minimize").label("Minimize").ghost().justify_start()
                                .on_click(cx.listener(|this,_,window,cx|{this.window_mode.control_menu=None;window.minimize_window();cx.notify();}))))
                        )
                    })
                    .when(id=="fullwindow-close",|menu|menu.child(div().v_flex()
                        .child(Button::new("window-show-me-around").label("Show me around").on_click(cx.listener(|this,_,window,cx|{
                            this.window_mode.control_menu=None;
                            // Tour conversation lives on the Pd canvas, independent of the dock.
                            this.assistant_panel.update(cx,|panel,cx|panel.show_me_around(window,cx));cx.notify();
                        })))
                        .child(Button::new("window-quit").label("Quit").on_click(cx.listener(|this,_,window,cx|this.quit_editor(window,cx))))))
                )
            }))
            .when(self.statusbar_visible&&(assistant_activity.is_some()||crate::speech::state()["speaking"]==true||self.status.visible||self.window_pointer.is_some()||self.editor.read(cx).agent_pointer_state()["active"]==true),|page|{
                let color=match self.status.level{crate::workspace_ui::StatusLevel::Error=>0xb91c1c,crate::workspace_ui::StatusLevel::Warning=>0xa16207,crate::workspace_ui::StatusLevel::Success=>0x15803d,_=>0x64748b};
                page.child(div().id("pd-status-bar").h(px(24.)).flex_shrink_0().h_flex().items_center().gap_2().px_2().border_t_1().border_color(cx.theme().border).text_size(px(11.)).text_color(rgb(color))
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().child(if self.status.text.is_empty(){self.editor.read(cx).audio.clone()}else{self.status.text.clone()}))
                    .when(!self.status.text.is_empty(),|bar|bar.child(self.editor.read(cx).audio.clone()))
                    .when_some(assistant_activity,|bar,label|bar.child(Button::new("assistant-status").label(label).ghost().small().text_color(rgb(crate::virtual_pointer::BLUE))
                        .dropdown_menu({let owner=cx.entity().downgrade();move|menu,_,_|{let owner=owner.clone();menu.item(gpui_kit::component::menu::PopupMenuItem::new("Stop").on_click(move|_,_,cx|{let _=owner.update(cx,|w,cx|w.stop_assistant(cx));}))}})))
                    .when(crate::speech::state()["speaking"]==true||self.window_pointer.is_some()||self.split_panes.iter().any(|p|p.editor.read(cx).agent_pointer_state()["active"]==true),|bar|{
                        let pointer=self.agent_pointer_command("state",cx).ok().and_then(|s|serde_json::from_str::<serde_json::Value>(&s).ok()).unwrap_or_default();
                        let count=self.split_panes.iter().filter(|p|p.editor.read(cx).agent_pointer_state()["active"]==true).count();
                        let label=if count>1{format!("{count} assistant pointers - Stop")}else if pointer["active"]!=true{"Read aloud - Stop".into()}else{format!("Virtual pointer {} {:.0}, {:.0}{} - Stop",pointer["space"].as_str().unwrap_or("canvas"),pointer["pointer"]["x"].as_f64().unwrap_or(0.),pointer["pointer"]["y"].as_f64().unwrap_or(0.),if crate::speech::state()["speaking"]==true{" / speaking"}else{""})};
                        bar.child(Button::new("pointer-stop").label(label).small().on_click(cx.listener(|workspace,_,_,cx|workspace.stop_assistant(cx))))
                    })
                    .when_some(self.status.progress,|bar,p|bar.child(div().w(px(100.)).h(px(4.)).bg(cx.theme().border).child(div().h_full().w(relative(p)).bg(rgb(color)))).child(format!("{:.0}%",p*100.))))
            })
            .when_some(self.window_pointer,|page,(x,y,pressed)|page.child(deferred(canvas(|_,_,_|{},move|_,_,window,_|crate::virtual_pointer::paint(window,x,y,pressed)).absolute().size_full()).with_priority(10000)))
            .child({let owner=cx.entity().downgrade();canvas(|_,_,_|{},move|_,_,window,_|{
                #[cfg(not(target_family="wasm"))] {
                    let weak=owner.clone();window.on_key_event(move|_:&KeyDownEvent,phase,_,cx|{if phase==DispatchPhase::Capture{let _=weak.update(cx,|w,_|crate::control::capture_input(w.editor.entity_id(),"keyboard"));}});
                    let weak=owner.clone();window.on_mouse_event(move|_:&ScrollEvent,phase,_,cx|{if phase==DispatchPhase::Capture{let _=weak.update(cx,|w,_|crate::control::capture_input(w.editor.entity_id(),"scroll"));}});
                    let weak=owner.clone();window.on_mouse_event(move|event:&MouseMoveEvent,phase,window,cx|{if phase==DispatchPhase::Capture{let _=weak.update(cx,|w,cx|{w.window_mode.drag_control([f32::from(event.position.x),f32::from(event.position.y)],event.pressed_button==Some(MouseButton::Left),window);w.capture_user_pointer(event.position,event.pressed_button.is_some(),cx);});}});
                    let weak=owner.clone();window.on_mouse_event(move|event:&MouseDownEvent,phase,_,cx|{if phase==DispatchPhase::Capture{let _=weak.update(cx,|w,cx|w.capture_user_pointer(event.position,true,cx));}});
                    let weak=owner.clone();window.on_mouse_event(move|event:&MouseUpEvent,phase,_,cx|{if phase==DispatchPhase::Capture{let _=weak.update(cx,|w,cx|{if event.button==MouseButton::Left{w.window_mode.release_control();}w.capture_user_pointer(event.position,false,cx);});}});
                    let weak=owner.clone();window.on_mouse_event(move|_:&MouseExitEvent,phase,_,cx|{if phase==DispatchPhase::Capture&&crate::control::assist_status()["recording"]==true{let _=weak.update(cx,|w,cx|{w.user_pointer=None;crate::control::capture_user_pointer(w.editor.entity_id(),"{\"visible\":false}");cx.notify();});}});
                }
                #[cfg(target_family="wasm")] {
                    let weak=owner.clone();window.on_mouse_event(move|event:&MouseMoveEvent,phase,window,cx|{if phase==DispatchPhase::Capture{let _=weak.update(cx,|w,_|w.window_mode.drag_control([f32::from(event.position.x),f32::from(event.position.y)],event.pressed_button==Some(MouseButton::Left),window));}});
                    let weak=owner.clone();window.on_mouse_event(move|event:&MouseUpEvent,phase,_,cx|{if phase==DispatchPhase::Capture&&event.button==MouseButton::Left{let _=weak.update(cx,|w,_|w.window_mode.release_control());}});
                }
            }).absolute().size_full()})
            .when_some(self.user_pointer.clone(),|page,p|{let x=p["x"].as_f64().unwrap_or(0.) as f32/p["width"].as_f64().unwrap_or(1.) as f32*self.window_size[0];let y=p["y"].as_f64().unwrap_or(0.) as f32/p["height"].as_f64().unwrap_or(1.) as f32*self.window_size[1];let pressed=p["pressed"]==true;page.child(deferred(canvas(|_,_,_|{},move|_,_,window,_|crate::virtual_pointer::paint_user(window,x,y,pressed)).absolute().size_full()).with_priority(10001))})
            .when(self.monitor_visible&&!self.monitor.read(cx).breakout.active(),|page|page.child(div().absolute().left(px(position[0])).top(px(position[1])).w(px(width)).child(self.monitor.clone())))
    }
}

fn catalog_items(entries:&[crate::library::CatalogEntry],examples:&[crate::library::Example],editor:&Entity<Editor>,active:Option<&str>,workspace:&WeakEntity<Workspace>,versions:&std::collections::BTreeMap<String,u64>,reveal:&Rc<std::cell::Cell<u8>>,reveal_id:Option<&str>,targets:&crate::virtual_pointer::Targets,selection:&[String])->Vec<SidebarMenuItem>{
    entries.iter().map(|entry|match entry{
        crate::library::CatalogEntry::Folder{name,key,entries}=>SidebarMenuItem::new(name.clone())
            .id(SharedString::from(format!("folder-{key}-{}",versions.get(key).copied().unwrap_or(0)))).text_size(px(11.))
            .click_to_toggle(true).default_open(versions.contains_key(key))
            .children(catalog_items(entries,examples,editor,active,workspace,versions,reveal,reveal_id,targets,selection)),
        crate::library::CatalogEntry::Example(index)=>{
            let example=&examples[*index];let id=example.id.clone();let workspace=workspace.clone();
            SidebarMenuItem::new(example.title.clone()).relative().text_size(px(11.))
                .id(SharedString::from(format!("example-{id}"))).active(selection.contains(&id)||selection.is_empty()&&active==Some(id.as_str()))
                .suffix({let reveal=reveal.clone();let reveal_this=reveal_id==Some(id.as_str());let targets=targets.clone();let id=id.clone();let label=example.title.clone();move|_,_|{let reveal=reveal.clone();let targets=targets.clone();let id=id.clone();let label=label.clone();let drag=crate::split_view::TocDrag{id:id.clone(),title:label.clone()};div().id(SharedString::from(format!("toc-drag-{id}"))).absolute().inset_0().on_drag(drag,|drag,_,_,cx|{cx.stop_propagation();cx.new(|_|drag.clone())}).child(canvas(move|bounds,window,_|{let rect=[f32::from(bounds.origin.x),f32::from(bounds.origin.y),f32::from(bounds.size.width),f32::from(bounds.size.height)];targets.record("sidebar",&id,&label,rect,window.content_mask().bounds);if reveal_this{let remaining=reveal.get();if remaining>0{reveal.set(remaining-1);window.request_autoscroll(bounds);window.request_animation_frame();}}},|_,_,_,_|{}).size_full())}})
                .on_click(move|event,window,cx|{let modifiers=event.modifiers();let double=event.click_count()>=2;let _=workspace.update(cx,|w,cx|{let result=if double{w.focus_toc_document(&id,window,cx)}else{w.select_toc(&id,w.split_multi||modifiers.control||modifiers.platform,modifiers.shift,cx)};if let Err(error)=result{w.split_error(error,cx);}});})
        }
    }).collect()
}
#[cfg(all(test,feature="mcp",not(target_family="wasm")))]
mod document_close_tests{
    use super::Workspace;
    use gpui_kit::{AppContext,Context,Entity,TestAppContext,Window};
    use std::{cell::RefCell,rc::Rc};
    struct Host{settings:Rc<RefCell<String>>,calls:Rc<RefCell<Vec<String>>>}
    impl crate::EditorHost for Host{
        fn fork_session(&self,_:u64)->Result<Rc<dyn crate::EditorHost>,String>{Ok(Rc::new(Self{settings:self.settings.clone(),calls:self.calls.clone()}))}
        fn load_settings(&self)->Result<Option<String>,String>{Ok(Some(self.settings.borrow().clone()))}
        fn save_settings(&self,text:&str)->Result<(),String>{*self.settings.borrow_mut()=text.into();Ok(())}
        fn dispatch(&self,command:&str,_:&str)->Result<(),String>{self.calls.borrow_mut().push(command.into());Ok(())}
    }
    fn fixture(cx:&mut TestAppContext)->(gpui_kit::WindowHandle<gpui_kit::base::Root>,Entity<Workspace>,Rc<RefCell<String>>){
        cx.update(gpui_kit::init);let settings=Rc::new(RefCell::new("{}".to_owned()));let mut workspace=None;
        let host=Rc::new(Host{settings:settings.clone(),calls:Default::default()});
        let handle=cx.add_window(|window,cx:&mut Context<gpui_kit::base::Root>|{
            let editor=cx.new(|cx|{let mut e=crate::Editor::with_host(host,window,cx);e.auto_start=false;e.initialize_blank(cx).unwrap();e.document_name="A.pd".into();e});
            let view=cx.new(|cx|Workspace::with_examples_and_tools(editor,vec![],false,window,cx));workspace=Some(view.clone());gpui_kit::base::Root::new(view,window,cx)
        });(handle,workspace.unwrap(),settings)
    }
    fn update<T>(cx:&mut TestAppContext,window:gpui_kit::WindowHandle<gpui_kit::base::Root>,workspace:&Entity<Workspace>,f:impl FnOnce(&mut Workspace,&mut Window,&mut Context<Workspace>)->T)->T{
        let result=cx.update_window(window.into(),|_,window,cx|workspace.update(cx,|w,cx|f(w,window,cx))).unwrap();
        cx.update_window(window.into(),|_,window,cx|{window.draw(cx).clear(cx);}).unwrap();result
    }
    #[gpui_kit::test]
    fn assistant_step_cleanup_clears_every_document_without_changing_selection(cx:&mut TestAppContext){
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,window,cx|{w.editor.update(cx,|e,cx|e.command("documents",r##"{"action":"open","name":"B.pd","source":"#N canvas 0 0 400 300 12;"}"##,cx)).unwrap();w.select_session_document("doc:0:1",true,window,cx).unwrap();});
        update(cx,handle,&w,|w,window,cx|{
            let selection=w.split_selection.ids.clone();let active=w.split_active();
            for pane in &w.split_panes{pane.editor.update(cx,|e,cx|{e.command("progress-comment","Preparing the next visible step...",cx).unwrap();e.command("thinking-comment","true",cx).unwrap();});}
            w.session_command(r#"{"action":"clear-pointers"}"#,window,cx).unwrap();
            assert_eq!(w.split_active(),active);assert_eq!(w.split_selection.ids,selection);
            for pane in &w.split_panes{let state:serde_json::Value=serde_json::from_str(&pane.editor.update(cx,|e,cx|e.command("tour-comment","",cx)).unwrap()).unwrap();assert_eq!(state["progress"],"");assert_eq!(state["thinking"],false);assert_eq!(state["narration"],"");}
        });
    }
    #[gpui_kit::test]
    fn document_targets_keep_independent_pointers_and_shared_focus(cx:&mut TestAppContext){
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,window,cx|{w.editor.update(cx,|e,cx|e.command("documents",r##"{"action":"open","name":"B.pd","source":"#N canvas 0 0 400 300 12;"}"##,cx)).unwrap();w.select_session_document("doc:0:1",true,window,cx).unwrap();});
        update(cx,handle,&w,|w,_,cx|{let active=w.split_active();for key in w.split_visible.clone(){let e=w.assistant_document_target(key,cx).unwrap();e.update(cx,|e,cx|{e.command("agent-pointer",&format!(r#"{{"x":{},"y":40}}"#,40+key*20),cx).unwrap();e.command("add",&format!(r#"{{"kind":"text","x":40,"y":40,"text":"document-{key}"}}"#),cx).unwrap();});}assert_eq!(w.split_active(),active);for key in &w.split_visible{let p=w.split_panes.iter().find(|p|p.key==*key).unwrap();assert!(p.editor.read(cx).patch.source().contains(&format!("document-{key}")));assert_eq!(p.editor.read(cx).agent_pointer_state()["pointer"]["x"].as_f64(),Some((40+key*20)as f64));}});
    }
    #[gpui_kit::test]
    fn routed_document_commands_preserve_focus_and_strip_canvas_space(cx:&mut TestAppContext){
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,window,cx|{w.editor.update(cx,|e,cx|e.command("documents",r##"{"action":"open","name":"B.pd","source":"#N canvas 0 0 400 300 12;"}"##,cx)).unwrap();w.select_session_document("doc:0:1",true,window,cx).unwrap();});
        let keys=update(cx,handle,&w,|w,_,_|w.split_visible.clone());
        for key in &keys{cx.update_window(handle.into(),|_,_,cx|{let request=serde_json::json!({"document":key,"action":"agent-pointer","argument":r#"{"x":80,"y":40,"space":"canvas"}"#});let state=crate::control::execute("editor","document-command",&request.to_string(),cx).unwrap();let state:serde_json::Value=serde_json::from_str(&state).unwrap();assert_eq!(state["document"],*key);assert_eq!(state["space"],"canvas");}).unwrap();}
        update(cx,handle,&w,|w,_,cx|{assert_eq!(w.split_panes.iter().filter(|p|p.editor.read(cx).agent_pointer_state()["active"]==true).count(),2);});
    }
    #[gpui_kit::test]
    fn closing_last_document_obeys_each_general_setting(cx:&mut TestAppContext){
        let(window,w,settings)=fixture(cx);
        for (mode,catalog,both)in [("catalog",true,false),("blank",false,false),("blank-and-catalog",true,true)]{
            *settings.borrow_mut()=format!("{{\"last_document\":\"{mode}\"}}");
            update(cx,window,&w,|w,window,cx|{
                w.close_session_document(None,false,window,cx).unwrap();let rows=w.session_document_items(cx);
                assert_eq!(rows.len(),1);assert_eq!(rows[0].1,"Untitled.pd");assert!(w.editor.read(cx).patch.nodes.is_empty());assert_eq!(w.help_catalog_open,catalog);assert_eq!(w.empty_catalog,both);assert!(w.split_queue.is_empty());
                assert_eq!(w.session_document_items(cx).len(),1,"Closed documents/mixer must not reappear");
            });
        }
    }
    #[gpui_kit::test]
    fn close_removes_materialized_aliases_and_preserves_dirty_documents(cx:&mut TestAppContext){
        let(window,w,_)=fixture(cx);
        update(cx,window,&w,|w,window,cx|{
            w.editor.update(cx,|e,cx|e.command("documents",r##"{"action":"open","name":"B.pd","source":"#N canvas 0 0 400 300 12;"}"##,cx)).unwrap();
            w.select_session_document("doc:0:1",true,window,cx).unwrap();
        });
        update(cx,window,&w,|w,window,cx|{assert!(w.session_materialized.contains_key(&(0,1)));
            let b=w.session_document_items(cx).into_iter().find(|r|r.1=="B.pd").unwrap();
            w.split_panes.iter().find(|p|p.key==b.3).unwrap().editor.update(cx,|e,_|e.dirty=true);
            assert!(w.close_session_document(Some(&b.0),false,window,cx).is_err());assert!(w.session_document_items(cx).iter().any(|r|r.1=="B.pd *"));
            w.close_session_document(Some("doc:0:1"),false,window,cx).unwrap();assert!(!w.session_document_items(cx).iter().any(|r|r.1=="A.pd"));assert!(w.session_materialized.is_empty());
            w.close_session_document(Some(&b.0),true,window,cx).unwrap();let rows=w.session_document_items(cx);assert_eq!(rows.len(),1);assert_eq!(rows[0].1,"Untitled.pd");assert!(w.help_catalog_open);
        });
    }
    #[gpui_kit::test]
    fn document_double_click_focuses_without_unselecting_other_playback(cx:&mut TestAppContext){
        use gpui_kit::{InputEvent,MouseButton,MouseDownEvent,MouseUpEvent,point,px};
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,window,cx|{w.editor.update(cx,|e,cx|e.command("documents",r##"{"action":"open","name":"B.pd","source":"#N canvas 0 0 400 300 12;"}"##,cx)).unwrap();w.select_session_document("doc:0:1",true,window,cx).unwrap();});
        let key=update(cx,handle,&w,|w,_,_|w.split_visible[1]);
        let bounds=update(cx,handle,&w,|w,_,cx|w.split_panes.iter().find(|p|p.key==key).unwrap().view.read(cx).bounds.get().unwrap());
        cx.update_window(handle.into(),|_,window,cx|{let position=point(px(bounds[0]+bounds[2]/2.),px(bounds[1]+bounds[3]/2.));window.dispatch_event(MouseDownEvent{position,button:MouseButton::Left,click_count:2,..Default::default()}.to_platform_input(),cx);window.dispatch_event(MouseUpEvent{position,button:MouseButton::Left,click_count:2,..Default::default()}.to_platform_input(),cx);window.draw(cx).clear(cx);}).unwrap();
        update(cx,handle,&w,|w,_,cx|{assert_eq!(w.split_focus,Some(key));assert_eq!(w.split_visible,[key]);assert_eq!(w.session_document_items(cx).iter().filter(|r|r.2&&r.3!=crate::split_view::ASSISTANT_SESSION).count(),2);for key in [0,1]{assert!(w.split_hosts.channel(key).unwrap().enabled.get());}assert!(w.editor.read(cx).multi_view_parent);});
        cx.update_window(handle.into(),|_,window,cx|{use gpui_kit::test::TestWindowExt;window.click("parent",cx);}).unwrap();
        update(cx,handle,&w,|_,_,_|{});
        update(cx,handle,&w,|w,_,_|{assert_eq!(w.split_focus,None);assert_eq!(w.split_visible.len(),2);});
    }
    #[gpui_kit::test]
    fn scratch_api_discovers_reuses_and_targets_without_replacing_documents(cx:&mut TestAppContext){
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,window,cx|{
            let before:serde_json::Value=serde_json::from_str(&w.session_command("",window,cx).unwrap()).unwrap();
            assert_eq!(before["scratch_available"],true);assert!(before["scratch_document"].is_null());
            let active=w.split_active();
            let state:serde_json::Value=serde_json::from_str(&w.session_command(r#"{"action":"scratch"}"#,window,cx).unwrap()).unwrap();
            let id=state["scratch_document"].as_str().unwrap().to_owned();assert_eq!(w.split_active(),active);let selected=w.split_selection.ids.clone();
            let scratch=w.split_panes.iter().find(|p|p.key==crate::split_view::ASSISTANT_SCRATCH).unwrap().editor.clone();
            scratch.update(cx,|e,cx|e.command("add",r#"{"kind":"text","x":20,"y":20,"text":"Preserve this experiment"}"#,cx)).unwrap();
            w.session_command(r#"{"action":"scratch","activate":true}"#,window,cx).unwrap();
            assert_eq!(w.split_active(),crate::split_view::ASSISTANT_SCRATCH);assert_eq!(w.split_selection.ids,selected);
            let details:serde_json::Value=serde_json::from_str(&w.session_command(&serde_json::json!({"action":"details","id":id}).to_string(),window,cx).unwrap()).unwrap();
            assert!(details["source"].as_str().unwrap().contains("Preserve this experiment"));
            assert_eq!(w.split_panes.iter().filter(|p|p.key==crate::split_view::ASSISTANT_SCRATCH).count(),1);
        });
    }
    #[gpui_kit::test]
    fn focused_overview_switches_documents_and_scratch_returns_to_overlay(cx:&mut TestAppContext){
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,window,cx|{
            w.editor.update(cx,|e,cx|e.command("documents",r##"{"action":"open","name":"B.pd","source":"#N canvas 0 0 400 300 12;"}"##,cx)).unwrap();
            w.select_session_document("doc:0:1",true,window,cx).unwrap();
            w.focus_document(0,window,cx).unwrap();assert!(w.focused_overview(window,cx).is_some());
        });
        cx.update_window(handle.into(),|_,window,cx|{use gpui_kit::test::TestWindowExt;window.click("overview-document-1",cx);}).unwrap();
        update(cx,handle,&w,|w,window,cx|{
            assert_eq!(w.split_focus,Some(1));assert_eq!(w.split_selection.ids.len(),2);
            w.editor.update(cx,|e,_|e.preferences.focused_overview_percent=0);assert!(w.focused_overview(window,cx).is_none());
            w.session_command(r#"{"action":"scratch","activate":true}"#,window,cx).unwrap();
            let original=w.split_selection.ids.clone();let scratch=crate::split_view::ASSISTANT_SCRATCH;
            w.focus_document(scratch,window,cx).unwrap();assert!(w.split_selection.ids.contains(&"assistant-scratch".into()));
            w.session_command(r#"{"action":"focus","overview":true}"#,window,cx).unwrap();
            assert_eq!(w.split_selection.ids,original);assert!(w.split_focus.is_none());assert_eq!(w.assistant_canvas,scratch);
            w.session_command(r#"{"action":"mixer-overlay"}"#,window,cx).unwrap();assert_eq!(w.assistant_canvas,crate::split_view::ASSISTANT_SESSION);
            assert!(w.split_panes.iter().any(|p|p.key==crate::split_view::ASSISTANT_SESSION));
            w.session_command(r#"{"action":"scratch"}"#,window,cx).unwrap();assert_eq!(w.assistant_canvas,scratch);
            assert_eq!(w.split_selection.ids,original);
        });
    }
    #[gpui_kit::test]
    fn session_bubble_remains_the_active_target_outside_main_splits(cx:&mut TestAppContext){
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,window,cx|{w.session_command(r#"{"action":"mixer-overlay"}"#,window,cx).unwrap();w.session_command(r#"{"action":"bubble"}"#,window,cx).unwrap();});
        update(cx,handle,&w,|w,_,cx|{assert_eq!(w.split_active(),crate::split_view::ASSISTANT_SESSION);let view:serde_json::Value=serde_json::from_str(&w.editor.update(cx,|e,cx|e.command("canvas-view","",cx)).unwrap()).unwrap();assert_eq!(view["overlay"],true);assert_eq!(view["zoom"],1.);assert_eq!(view["fitted"],false);});
    }
    #[gpui_kit::test]
    fn floating_scratch_prefers_documents_and_drag_skips_geometry_scans(cx:&mut TestAppContext){
        use gpui_kit::{point,px,MouseButton};use gpui_kit::test::TestEventExt;
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,_,cx|{w.assistant_panel.read(cx).conversation_target().update(cx,|e,cx|{e.assistant_document.open(e.document_name.clone(),0);e.assistant_document.rows=vec![("assistant".into(),"Explain the current document. ".repeat(30))];cx.notify();});});
        let (panel,rect,_body_count)=update(cx,handle,&w,|w,_,cx|{
            let panel=w.assistant_float.clone().unwrap();let rect=w.assistant_panel.read(cx).conversation_target().read(cx).assistant_document.placement.unwrap();assert!(rect[0]>=w.sidebar.width);let scratch=w.split_panes.iter().find(|p|p.key==crate::split_view::ASSISTANT_SCRATCH).unwrap();assert_eq!(scratch.editor.read(cx).document_name,"Scratch.pd");assert!(scratch.editor.read(cx).patch.source().contains("Separate document inputs"));let count=w.assistant_geometry_scans;(panel,rect,count)
        });
        cx.update_window(handle.into(),|_,window,cx|{let from=point(px(rect[0]+35.),px(rect[1]+12.));window.pointer_down(from,MouseButton::Left,cx);window.pointer_move(point(from.x+px(16.),from.y),Some(MouseButton::Left),cx);let scans=w.read(cx).assistant_geometry_scans;for i in 2..=10{window.pointer_move(point(from.x+px(i as f32*16.),from.y),Some(MouseButton::Left),cx);}assert_eq!(w.read(cx).assistant_geometry_scans,scans,"Pointer moves must not rescan patches");window.pointer_up(point(from.x+px(160.),from.y),MouseButton::Left,cx);}).unwrap();
        update(cx,handle,&w,|w,_,cx|{let p=panel.read(cx);assert!(p.manual.unwrap()[0]>rect[0]+100.);});
    }

    #[gpui_kit::test]
    fn toc_opens_new_documents_preserving_tabs_and_scratch(cx:&mut TestAppContext){
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,_,cx|{w.examples.push(crate::library::Example{id:"toc-test".into(),title:"TOC test".into(),category:"Tests".into(),path:"toc-test.pd".into(),description:String::new(),startup:vec![]});w.editor.update(cx,|e,cx|e.command("add",r#"{"kind":"text","x":20,"y":20,"text":"Preserve existing work"}"#,cx)).unwrap();w.select_toc("toc-test",false,false,cx).unwrap();});
        update(cx,handle,&w,|w,window,cx|{
            let old=w.split_panes[0].editor.update(cx,|e,_|e.document_snapshot(1)).unwrap();assert!(old.source.contains("Preserve existing work"));assert!(old.dirty);assert_ne!(w.editor.read(cx).document_id(),1);
            w.editor.update(cx,|e,cx|e.command("sample-info",r#"{"id":"toc-test","name":"toc-test.pd"}"#,cx)).unwrap();w.split_loading=None;
            w.session_command(r#"{"action":"scratch","activate":true}"#,window,cx).unwrap();
            w.editor.update(cx,|e,cx|e.command("add",r#"{"kind":"text","x":20,"y":20,"text":"Scratch experiment"}"#,cx)).unwrap();
            w.examples.push(crate::library::Example{id:"toc-other".into(),title:"Other".into(),category:"Tests".into(),path:"other.pd".into(),description:String::new(),startup:vec![]});w.select_toc("toc-other",false,false,cx).unwrap();
        });
        update(cx,handle,&w,|w,_,cx|{assert_ne!(w.split_active(),crate::split_view::ASSISTANT_SCRATCH);let scratch=w.split_panes.iter().find(|p|p.key==crate::split_view::ASSISTANT_SCRATCH).unwrap();assert!(scratch.editor.read(cx).patch.source().contains("Scratch experiment"));assert!(w.session_document_items(cx).len()>=3);});
    }
    #[gpui_kit::test]
    fn catalog_reopens_bachata_after_new_document(cx:&mut TestAppContext){
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,_,cx|{
            let id="brisa-bachata";
            w.examples.push(crate::library::Example{id:id.into(),title:"Brisa".into(),category:"Bachata".into(),path:"brisa-bachata.pd".into(),description:String::new(),startup:vec![]});
            w.split_panes[0].example=Some(id.into());
            w.split_panes[0].loaded=true;
            w.editor.update(cx,|e,cx|e.command("sample-info",r#"{"id":"brisa-bachata","name":"brisa-bachata.pd"}"#,cx)).unwrap();
            w.select_toc(id,false,false,cx).unwrap();
            assert!(w.split_queue.is_empty());
            w.editor.update(cx,|e,cx|e.command("new","",cx)).unwrap();
            w.select_toc(id,false,false,cx).unwrap();
            assert_eq!(w.split_queue.front().map(String::as_str),Some(id));
        });
    }
    #[gpui_kit::test]
    fn toc_drop_adds_a_split_without_replacing_existing_work(cx:&mut TestAppContext){
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,_,cx|{w.examples.push(crate::library::Example{id:"drop-test".into(),title:"Drop test".into(),category:"Tests".into(),path:"drop.pd".into(),description:String::new(),startup:vec![]});w.drop_toc_document("drop-test",0,"right",cx).unwrap();});
        update(cx,handle,&w,|w,_,cx|{w.editor.update(cx,|e,cx|e.command("sample-info",r#"{"id":"drop-test","name":"drop.pd"}"#,cx)).unwrap();});
        update(cx,handle,&w,|w,_,cx|{assert_eq!(w.split_visible.len(),2);assert!(w.pending_toc_drop.is_none());assert_eq!(w.split_layout.as_ref().unwrap().state()["axis"],"horizontal");assert_eq!(w.split_panes[0].editor.read(cx).document_name,"A.pd");assert_eq!(w.document_area.read(cx).views.len(),2);assert!(!serde_json::to_string(&w.dock.read(cx).dump(cx)).unwrap().contains("PdCanvas"));});
    }
    #[gpui_kit::test]
    fn dragging_pd_panes_repositions_without_tab_groups_or_losing_documents(cx:&mut TestAppContext){
        use gpui_kit::{MouseButton,point,px};use gpui_kit::test::TestEventExt;
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,window,cx|{w.editor.update(cx,|e,cx|e.command("documents",r##"{"action":"open","name":"B.pd","source":"#N canvas 0 0 400 300 12;"}"##,cx)).unwrap();w.select_session_document("doc:0:1",true,window,cx).unwrap();});
        let(a,b,before)=update(cx,handle,&w,|w,_,cx|{let a=w.split_panes.iter().find(|p|p.key==0).unwrap().view.read(cx).bounds.get().unwrap();let b=w.split_panes.iter().find(|p|p.key==1).unwrap().view.read(cx).bounds.get().unwrap();(a,b,w.split_layout.as_ref().unwrap().state().to_string())});
        cx.update_window(handle.into(),|_,window,cx|{let from=point(px(a[0]+a[2]/2.),px(a[1]+12.));let to=point(px(b[0]+b[2]/2.),px(b[1]+b[3]-4.));window.pointer_down(from,MouseButton::Left,cx);window.pointer_move(point(from.x+px(20.),from.y),Some(MouseButton::Left),cx);window.pointer_move(to,Some(MouseButton::Left),cx);window.pointer_up(to,MouseButton::Left,cx);}).unwrap();
        let moved=update(cx,handle,&w,|w,_,cx|{let moved=w.split_layout.as_ref().unwrap().state().to_string();assert_ne!(before,moved);assert_eq!(w.split_selection.ids.len(),2);assert_eq!(w.document_area.read(cx).views.len(),2);assert!(!serde_json::to_string(&w.dock.read(cx).dump(cx)).unwrap().contains("PdCanvas"),"Documents must never enter the tools dock");moved});
        update(cx,handle,&w,|w,_,cx|{assert_eq!(w.split_layout.as_ref().unwrap().state().to_string(),moved,"A normal render preserves the arrangement");});
    }
    #[gpui_kit::test]
    fn embedded_javascript_observer_follows_the_active_document(cx:&mut TestAppContext){
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,window,cx|{
            w.session_command(r#"{"action":"scratch","activate":true}"#,window,cx).unwrap();
            w.editor.update(cx,|e,cx|{e.command("load","#N canvas 0 0 400 300 12;#X obj 20 20 js bound;#X obj 20 60 text define -k bound;",cx).unwrap();crate::patch_script::write(&mut e.patch,"bound","pd.print('bound to Scratch');").unwrap();e.command("run-patch-script","bound",cx).unwrap();});
        });
        update(cx,handle,&w,|w,_,cx|{assert!(w.editor.read(cx).script_requested.is_none());assert_eq!(w.script.read(cx).editor,w.editor);assert!(w.script.read(cx).pending_source.as_ref().is_some_and(|s|s.contains("bound to Scratch"))||w.script.read(cx).output.iter().any(|s|s.contains("bound to Scratch"))||w.script.read(cx).input.read(cx).value().contains("bound to Scratch"));});
    }
    #[gpui_kit::test]
    fn settings_menu_can_open_and_cancel_without_reborrowing_editor(cx:&mut TestAppContext){
        use gpui_kit::test::TestWindowExt;
        let(handle,w,settings)=fixture(cx);
        for _ in 0..2{
            update(cx,handle,&w,|w,window,cx|{w.menu_command(r#"{"action":"invoke","command":"settings"}"#,window,cx).unwrap();});
            cx.update_window(handle.into(),|_,window,cx|window.click("settings-cancel",cx)).unwrap();
            update(cx,handle,&w,|w,_,cx|{assert_eq!(w.editor.read(cx).document_name,"A.pd");assert_eq!(*settings.borrow(),"{}");});
        }
    }
    #[gpui_kit::test]
    fn menu_api_lists_opens_and_invokes_actual_enabled_actions(cx:&mut TestAppContext){
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,window,cx|{let state:serde_json::Value=serde_json::from_str(&w.menu_command("",window,cx).unwrap()).unwrap();assert!(state["menus"].as_array().unwrap().iter().any(|m|m["name"]=="Window"));w.menu_command(r#"{"action":"open","name":"Window"}"#,window,cx).unwrap();});
        update(cx,handle,&w,|w,window,cx|{assert_eq!(w.menu_bar.read(cx).state()["open"],"Window");w.menu_command(r#"{"action":"close"}"#,window,cx).unwrap();assert!(w.menu_bar.read(cx).state()["open"].is_null());let before=w.editor.read(cx).toolbar_visible;w.menu_command(r#"{"action":"invoke","command":"document-toolbar"}"#,window,cx).unwrap();assert_eq!(w.editor.read(cx).toolbar_visible,!before);assert!(w.menu_command(r#"{"action":"invoke","command":"not-a-command"}"#,window,cx).is_err());});
    }
    #[gpui_kit::test]
    fn thinking_status_menu_stops_activity_across_documents(cx:&mut TestAppContext){
        use gpui_kit::test::TestWindowExt;
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,window,cx|{
            w.session_command(r#"{"action":"scratch"}"#,window,cx).unwrap();
            let scratch=w.split_panes.iter().find(|p|p.key==crate::split_view::ASSISTANT_SCRATCH).unwrap().editor.clone();
            scratch.update(cx,|e,cx|e.command("thinking-comment","true",cx)).unwrap();assert_eq!(w.assistant_activity(cx),Some("Thinking…"));cx.notify();
        });
        cx.update_window(handle.into(),|_,window,cx|{window.click("assistant-status",cx);window.press("down",cx);window.press("enter",cx);}).unwrap();
        update(cx,handle,&w,|w,_,cx|{assert_eq!(w.assistant_activity(cx),None);assert!(w.split_panes.iter().all(|p|!p.editor.read(cx).assistant_thinking()));});
    }
    #[gpui_kit::test]
    fn picker_close_icon_closes_only_its_document(cx:&mut TestAppContext){
        use gpui_kit::test::TestWindowExt;
        let(handle,w,_)=fixture(cx);
        update(cx,handle,&w,|w,window,cx|{w.editor.update(cx,|e,cx|e.command("documents",r##"{"action":"open","name":"B.pd","source":"#N canvas 0 0 400 300 12;"}"##,cx)).unwrap();w.select_session_document("doc:0:1",true,window,cx).unwrap();});
        cx.update_window(handle.into(),|_,window,cx|{window.click("popup",cx);window.click("close-document-doc:0:1",cx);}).unwrap();
        update(cx,handle,&w,|w,_,cx|{let rows=w.session_document_items(cx);assert!(!rows.iter().any(|r|r.1=="A.pd"));assert!(rows.iter().any(|r|r.1=="B.pd"));});
    }

}
