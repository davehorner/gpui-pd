use crate::editor::Editor;
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::{
    button::Button,
    dock::{
        BasePanel, DockArea, DockLayout, DockPlacement, DockSkin, Panel, PanelControl, PanelEvent, TabGroup, ToggleZoom, panel_handle,
    },
    sidebar::{Sidebar, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem},
    *,
};
use gpui_kit::{prelude::*, *};
use std::rc::Rc;

struct Console {
    editor: Entity<Editor>,
    focus: FocusHandle,
    output:Entity<TextareaState>,
    group:Option<WeakEntity<TabGroup>>,
    zoomed:bool,
}
impl EventEmitter<PanelEvent> for Console {}
impl Focusable for Console {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl BasePanel for Console {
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
            .item(menu::PopupMenuItem::new("Clear Console").on_click(move|_,_,cx|editor.update(cx,|editor,cx|{editor.logs.clear();cx.notify();})))
    }
}
impl Render for Console {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
        let text=self.editor.read(cx).logs.join("\n");
        if self.output.read(cx).value().as_str()!=text{self.output.update(cx,|output,cx|output.set_value(text,window,cx));}
        div().id("console").size_full().min_w_0().font_family("JetBrains Mono").text_size(px(12.))
            .child(Textarea::new(&self.output).readonly(true).bordered(false).appearance(false).size_full())
    }
}

struct JavaScriptConsole {
    pending_source:Option<String>,editor:Entity<Editor>,input:Entity<TextareaState>,output_text:Entity<TextareaState>,group:Option<WeakEntity<TabGroup>>,zoomed:bool,output:Vec<String>,console_generation:u64,running:bool,script_name:String,focus:FocusHandle,generation:Rc<std::cell::Cell<u64>>,scheduled:Rc<std::cell::RefCell<Vec<Task<()>>>>,
}
impl EventEmitter<PanelEvent> for JavaScriptConsole {}
impl Focusable for JavaScriptConsole{fn focus_handle(&self,_:&App)->FocusHandle{self.focus.clone()}}
impl BasePanel for JavaScriptConsole{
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
            .item(menu::PopupMenuItem::new("Clear Console").on_click(move|_,_,cx|panel.update(cx,|panel,cx|{panel.clear_output(cx);})))
            .item(menu::PopupMenuItem::new("Clear Editor").on_click({let panel=cx.entity().clone();move|_,window,cx|panel.update(cx,|panel,cx|{panel.input.update(cx,|input,cx|input.set_value("",window,cx));cx.notify();})}))
    }
}
impl JavaScriptConsole{
    fn clear_output(&mut self,cx:&mut Context<Self>){
        self.output.clear();
        #[cfg(target_family="wasm")]
        self.editor.update(cx,|editor,cx|{editor.logs.clear();cx.notify();});
        cx.notify();
    }

    fn run(&mut self,cx:&mut Context<Self>){
        let source=self.input.read(cx).value().to_string();
        self.run_source(source,cx);
    }
    fn run_source(&mut self,source:String,cx:&mut Context<Self>){
        self.scheduled.borrow_mut().clear();let scheduled=self.scheduled.clone();
        self.generation.set(self.generation.get()+1);let generation=self.generation.clone();let run_id=generation.get();
        #[cfg(target_family="wasm")]
        {if let Err(error)=self.editor.read(cx).host_bridge.dispatch("script",&source){self.output.push(error);}}
        #[cfg(all(feature="native-host",not(target_family="wasm")))]
        {self.running=true;let editor=self.editor.clone();cx.spawn(async move|panel,cx|{if generation.get()!=run_id{return;}let host_cx=cx.clone();let result=crate::native_js::run(&source,move|command,argument|host_cx.update(|cx|editor.update(cx,|e,cx|match command{"schedule-message"=>{let mut value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;let delay=value["delay"].as_u64().filter(|v|*v<=60000).ok_or("Delay must be 0..60000 ms")?;value.as_object_mut().unwrap().remove("delay");let host=e.host_bridge.clone();let generation=generation.clone();let timer=cx.background_executor().timer(std::time::Duration::from_millis(delay));scheduled.borrow_mut().push(cx.spawn(async move|_,_|{timer.await;if generation.get()!=run_id{return;}let _=host.dispatch("message",&value.to_string());}));Ok(String::new())},"start"|"stop"=>{e.host(command,cx);Ok(String::new())},"message"=>{e.host_bridge.dispatch("message",argument)?;Ok(String::new())},_=>e.command(command,argument,cx)})).map_err(|e|e.to_string()));let _=panel.update(cx,|panel,cx|{if panel.generation.get()!=run_id{return;}panel.running=false;match result{Ok(lines)=>{panel.output.extend(lines);panel.output.push("JavaScript completed.".into());},Err(error)=>panel.output.push(error)}if panel.output.len()>200{panel.output.drain(..panel.output.len()-200);}cx.notify();});}).detach();}
        #[cfg(all(not(feature="native-host"),not(target_family="wasm")))]
        self.output.push("Enable native-host to run the native JavaScript console.".into());
        cx.notify();
    }
}
impl Render for JavaScriptConsole{
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
        if let Some(source)=self.pending_source.take(){self.input.update(cx,|input,cx|input.set_value(source,window,cx));}
        #[allow(unused_mut)] let mut text=self.output.join("\n");
        #[cfg(target_family="wasm")]
        {let logs=self.editor.read(cx).logs.iter().rev().take(5).rev().cloned().collect::<Vec<_>>().join("\n");if !logs.is_empty(){if !text.is_empty(){text.push('\n');}text.push_str(&logs);}}
        if self.output_text.read(cx).value().as_str()!=text{self.output_text.update(cx,|output,cx|output.set_value(text,window,cx));}
        div().v_flex().size_full().min_h_0().p_2().gap_1()
        .child(div().id("javascript-toolbar").h_flex().overflow_x_scroll().flex_shrink_0().gap_2().items_center()
            .child(Button::new("run-js").label(if self.running{"Running…"}else{"Run JavaScript"}).small().disabled(self.running).on_click(cx.listener(|e,_,_,cx|e.run(cx))))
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
    command: String,
}

fn pd_menus(state: (bool, bool, bool, bool, bool)) -> Vec<OwnedMenu> {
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
                item("Open…", "open", true),
                MenuItem::Separator,
                item("Save", "save", true),
                item("Save As…", "save", true),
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
                item("Find…", "find", true),
                item("Find Again", "find-next", true),
                item("Find Last Error", "", false),
            ],
        ),
        menu(
            "Window",
            vec![
                item("Close Subwindows", "root", parent),
                item("Pd Window", "console", true),
                item("JavaScript Console", "javascript", true),
                item("Floating VU monitor", "monitor", true),
                item("Sidebar", "sidebar", true),
                item("Parent Window", "parent", parent),
            ],
        ),
        menu(
            "Media",
            vec![
                item("DSP On", "start", true),
                item("DSP Off", "stop", true),
                MenuItem::Separator,
                item("Audio Settings…", "", false),
                item("MIDI Settings…", "", false),
            ],
        ),
        menu(
            "Tools",
            vec![item("Record Interactions", "record-interactions", true), item("Stop Recording", "stop-recording", true), item("Copy Interaction Log", "copy-interactions", true), item("Clear Interaction Log", "clear-interactions", true), item("Load Meter", "", false), item("Message…", "", false)],
        ),
        menu(
            "Help",
            vec![
                item("HTML Manual…", "manual", true),
                item("List of Objects…", "objects", true),
                item("puredata.info", "website", true),
            ],
        ),
    ]
}

pub struct Workspace {
    focus:FocusHandle,
    rendered_help_catalog_open:bool,
    monitor:Entity<crate::monitor::VuMonitor>,
    monitor_visible:bool,
    menu_visible:bool,
    menu_extensions:Vec<OwnedMenu>,
    editor: Entity<Editor>,
    menu_bar: Entity<gpui_kit::component::menu::AppMenuBar>,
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
    collapsed: bool,
    console: Entity<Console>,
    script:Entity<JavaScriptConsole>,
    examples: Vec<crate::library::Example>,
    #[cfg(all(feature = "shell", not(target_family = "wasm")))]
    _shell: Option<(Rc<gpui_shell::ShellRuntime>, Entity<gpui_shell::ShellRoot>)>,
}
impl Workspace {
    pub(crate) fn refresh_help_metadata(&mut self,cx:&mut Context<Self>){self.help_catalog.update(cx,|catalog,cx|catalog.refresh_metadata(cx));}
    pub(crate) fn set_onload_source(&mut self,source:String,cx:&mut Context<Self>){self.editor.update(cx,|editor,_|editor.onload_source=Some(source));}
    pub(crate) fn javascript_command(&mut self,argument:&str,cx:&mut Context<Self>)->Result<String,String>{
        #[derive(serde::Deserialize,Default)]
        #[serde(deny_unknown_fields)]
        struct Request{source:Option<String>,#[serde(default)]run:bool}
        let request:Request=if argument.is_empty(){Request::default()}else{serde_json::from_str(argument).map_err(|e|e.to_string())?};
        if request.source.as_ref().is_some_and(|s|s.len()>1024*1024){return Err("JavaScript exceeds 1 MiB".into());}
        self.script.update(cx,|panel,cx|{
            if let Some(source)=request.source{panel.pending_source=Some(source);}
            let source=panel.pending_source.clone().unwrap_or_else(||panel.input.read(cx).value().to_string());
            if request.run{panel.run_source(source.clone(),cx);}
            cx.notify();Ok(serde_json::json!({"source":source,"run_requested":request.run}).to_string())
        })
    }
    pub(crate) fn shell_chrome(&self)->String{serde_json::json!({"menu_visible":self.menu_visible,"sidebar_visible":!self.collapsed,"sidebar_width":if self.collapsed{0}else{220}}).to_string()}
    pub(crate) fn configure_canvas_view(&mut self,view:&str,cx:&mut Context<Self>)->Result<(),String>{self.editor.update(cx,|editor,cx|editor.command("canvas-view",view,cx)).map(|_|())}
    pub fn menu_bar(&self)->Entity<gpui_kit::component::menu::AppMenuBar>{self.menu_bar.clone()}
    /// Initial layout supplied by a standalone shell application.
    pub(crate) fn configure_shell_chrome(&mut self,menu_visible:bool,sidebar_visible:bool,cx:&mut Context<Self>){
        self.menu_visible=menu_visible;self.collapsed=!sidebar_visible;cx.notify();
    }
    /// Let an embedding application hoist the menu without duplicating Pd menus.
    pub fn configure_menu(&mut self,visible:bool,extensions:Vec<OwnedMenu>,cx:&mut Context<Self>){
        self.menu_visible=visible;self.menu_extensions=extensions;
        let mut menus=pd_menus(self.menu_state);menus.extend(self.menu_extensions.clone());
        gpui_kit::component::GlobalState::global_mut(cx).set_app_menus(menus);
        self.menu_bar.update(cx,|bar,cx|bar.reload(cx));cx.notify();
    }
    pub fn menu_action(&mut self,action:&PdMenuAction,window:&mut Window,cx:&mut Context<Self>){
        if matches!(action.command.as_str(),"console"|"javascript"){let panel=if action.command=="javascript"{self.script.entity_id()}else{self.console.entity_id()}.into();self.dock.update(cx,|dock,cx|{if !dock.is_dock_open(DockPlacement::Bottom){dock.toggle_dock(DockPlacement::Bottom,window,cx);}dock.select_panel(panel,window,cx);});cx.notify();return;}
        if action.command=="quit"{
            #[cfg(not(target_family="wasm"))]
            cx.quit();
            #[cfg(target_family="wasm")]
            window.remove_window();
            return;
        }
        if action.command=="sidebar"{self.collapsed=!self.collapsed;cx.notify();return;}
        if action.command=="monitor"{self.monitor_visible=!self.monitor_visible;cx.notify();return;}
        self.editor.update(cx,|editor,cx|editor.menu_action(&action.command,window,cx));
    }
    /// Forward an explicit host action, for example opening a bundled example.
    pub fn host_command(&self,command:&str,argument:&str,cx:&App)->Result<(),String>{
        self.editor.read(cx).host_bridge.dispatch(command,argument)
    }
    pub fn editor_command(&self,command:&str,argument:&str,cx:&mut App)->Result<String,String>{
        self.editor.update(cx,|editor,cx|editor.command(command,argument,cx))
    }
    pub(crate) fn leave_help(&mut self,cx:&mut Context<Self>){self.finish_help_audition("replaced",cx);self.help_playback.back(web_time::Instant::now());self.help_pending=None;cx.notify();}
    fn help_back(&mut self,cx:&mut Context<Self>){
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
            let _=self.editor.read(cx).host_bridge.dispatch("help-playlist-route",&serde_json::json!({"help":if example.is_none(){item.map(|i|&i.id)}else{None},"example":example.map(|e|e.path.rsplit('/').next().unwrap_or(&e.path)),"duration":self.help_playback.seconds,"paused":!self.help_playback.playing,"filters":self.help_catalog.read(cx).route_filters()}).to_string());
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
                .child(Button::new("help-player-duration").label(format!("{seconds}s ▾")).small().dropdown_menu(move|mut menu,_,_|{
                    for value in [1u64,2,3,4,5,15,30,60,120,300]{let target=target.clone();menu=menu.item(PopupMenuItem::new(format!("{value} seconds")).checked(seconds==value).on_click(move|_,_,cx|{let _=target.update(cx,|w,cx|{let _=w.help_duration(value,cx);});}));}menu
                }))
                .child(div().text_xs().child(if p.loading{"Loading…".into()}else if p.completed{"Finished".into()}else{format!("{}:{:02} remaining",remaining/60,remaining%60)})))
            .child(div().text_sm().child(format!("{} / {} · {}",p.index+1,p.items.len(),title)))
             .when_some(self.last_help_result.as_ref(),|bar,result|bar.child(div().text_xs().text_color(rgb(if result["saved"]==true{0x0369a1}else{0xb91c1c})).child(format!("{}: {} · {} messages · {} errors{}",result["id"].as_str().unwrap_or("Audition"),result["sound_behavior"].as_str().unwrap_or("unknown"),result["console_message_count"],result["console_error_count"],if result["saved"]==true{" · saved"}else{" · not saved"}))))
            .when_some(p.error.clone(),|bar,error|bar.child(div().text_xs().text_color(rgb(0xb91c1c)).child(error))).into_any_element()
    }
    pub fn new(editor: Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_examples(editor,crate::library::examples(),window,cx)
    }
    pub fn with_examples(editor: Entity<Editor>, examples:Vec<crate::library::Example>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_examples_and_tools(editor,examples,true,window,cx)
    }
    pub(crate) fn with_examples_and_tools(editor: Entity<Editor>, mut examples:Vec<crate::library::Example>, shell_tools:bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut ids=examples.iter().map(|example|example.id.clone()).collect::<std::collections::BTreeSet<_>>();
        examples.extend(crate::library::help_examples().into_iter().filter(|example|ids.insert(example.id.clone())));
        examples.extend(crate::library::tests().into_iter().filter(|example|ids.insert(example.id.clone())));
        crate::control::register(&editor,&examples,cx.entity().downgrade());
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
                crate::monitor::Event::Close=>workspace.monitor_visible=false,
                crate::monitor::Event::Mute=>host.mute_output(!workspace.monitor.read(cx).muted),
                crate::monitor::Event::Volume(value)=>host.volume_output(*value as f32/100.),
            }cx.notify();
        }).detach();
        cx.spawn(async move |workspace,cx|{loop{
            cx.background_executor().timer(std::time::Duration::from_millis(33)).await;
            if workspace.update(cx,|workspace,cx|{workspace.help_tick(cx);if workspace.monitor_visible{
                if let Some(data)=workspace.editor.read(cx).host_bridge.output_levels(){
                    workspace.monitor.update(cx,|monitor,cx|monitor.update_levels(crate::monitor::Levels{rms:[data[2],data[3]],peak:[data[4],data[5]]},true,data[1]>0.,(data[6]*100.).round() as u8,cx));
                }cx.notify();
            }}).is_err(){break;}
        }}).detach();
        let menu_state = editor.read(cx).menu_state();
        gpui_kit::component::GlobalState::global_mut(cx).set_app_menus(pd_menus(menu_state));
        let menu_bar = gpui_kit::component::menu::AppMenuBar::new(cx);
        let (dock, skin) = DockSkin::dock_area("pd-dock", Some(1), window, cx);
        let console = cx.new(|cx| Console {
            editor: editor.clone(),
            output:cx.new(|cx|TextareaState::new(window,cx).rows(10)),group:None,zoomed:false,
            focus: cx.focus_handle(),
        });
        let script=cx.new(|cx|{cx.observe(&editor,|panel:&mut JavaScriptConsole,editor,cx|{let generation=editor.read(cx).console_generation;if panel.console_generation!=generation{panel.console_generation=generation;panel.output.clear();panel.running=false;}if editor.read(cx).cancel_scripts{editor.update(cx,|editor,_|editor.cancel_scripts=false);panel.scheduled.borrow_mut().clear();panel.generation.set(panel.generation.get()+1);}
if let Some(source)=editor.read(cx).script_source_requested.clone(){editor.update(cx,|e,_|e.script_source_requested=None);panel.run_source(source,cx);}
let script=editor.read(cx).script_requested.clone();let creation=script.is_some();if creation{editor.update(cx,|e,_|{e.script_requested=None;});let source={crate::patch_script::read(&editor.read(cx).patch,script.as_deref().unwrap()).unwrap_or_else(||"throw new Error('Missing embedded JavaScript text buffer');".into())};panel.run_source(source,cx);}cx.notify();}).detach();JavaScriptConsole{pending_source:None,editor:editor.clone(),output_text:cx.new(|cx|TextareaState::new(window,cx).rows(5)),group:None,zoomed:false,input:cx.new(|cx|TextareaState::new(window,cx).rows(3).default_value(include_str!("console-tone.js"))),output:vec![],console_generation:editor.read(cx).console_generation,running:false,script_name:"onload".into(),focus:cx.focus_handle(),generation:Rc::new(std::cell::Cell::new(0)),scheduled:Rc::new(std::cell::RefCell::new(Vec::new()))}});
        #[cfg(all(feature = "shell", not(target_family = "wasm")))]
        let shell = shell_tools.then(||crate::scripting::init(editor.clone(), window, cx));
        #[cfg(all(feature = "shell", not(target_family = "wasm")))]
        let shell_panel = shell.as_ref().map(|shell|cx.new(|cx| ScriptPanel {
            root: shell.1.clone(),
            focus: cx.focus_handle(),
        }));
        cx.observe(&editor, |workspace, editor, cx| {
            editor.update(cx, |editor, _| editor.sync_live());
            let state = editor.read(cx).menu_state();
            if workspace.menu_state != state {
                workspace.menu_state = state;
                let mut menus=pd_menus(state);menus.extend(workspace.menu_extensions.clone());
                gpui_kit::component::GlobalState::global_mut(cx).set_app_menus(menus);
                workspace.menu_bar.update(cx, |bar, cx| bar.reload(cx));
            }
            cx.notify();
        })
        .detach();
        cx.observe(&editor, {
            let console = console.clone();
            move |_, _, cx| console.update(cx, |_, cx| cx.notify())
        })
        .detach();
        dock.update(cx, |d, cx| {
            d.set_center(
                DockLayout::tabs().panel_view(panel_handle(editor.clone()), cx),
                window,
                cx,
            );
            let bottom = DockLayout::tabs().panel_view(panel_handle(console.clone()), cx);
            let bottom = bottom.panel_view(panel_handle(script.clone()), cx);
            #[cfg(all(feature = "shell", not(target_family = "wasm")))]
            let bottom = if let Some(shell_panel)=shell_panel {bottom.panel_view(panel_handle(shell_panel), cx)}else{bottom};
            d.set_dock(DockPlacement::Bottom, bottom, window, cx);
            d.set_dock_size(DockPlacement::Bottom, px(260.), window, cx);
            d.set_dock_collapsible(DockPlacement::Bottom, true, window, cx);
            if d.is_dock_open(DockPlacement::Bottom) {
                d.toggle_dock(DockPlacement::Bottom, window, cx);
            }
        });
        Self {
            focus:cx.focus_handle(),rendered_help_catalog_open:false,
            monitor,monitor_visible:false,
            menu_visible:true,menu_extensions:Vec::new(),
            editor,
            menu_bar,
            menu_state,help_search,help_catalog,help_catalog_open:false,help_playback:Default::default(),help_pending:None,help_audition:None,last_help_result:None,
            dock,
            _skin: skin,
            collapsed: false,
            console,script,
            examples,
            #[cfg(all(feature = "shell", not(target_family = "wasm")))]
            _shell: shell,
        }
    }
}
impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Menus dispatch through the previously focused view. Switching Help
        // removes that view, so keep their action context in the workspace.
        if self.rendered_help_catalog_open!=self.help_catalog_open{
            self.focus.focus(window,cx);
            self.rendered_help_catalog_open=self.help_catalog_open;
        }
        let editor = self.editor.clone();
        let workspace=cx.entity().downgrade();
        let sections=crate::library::catalog_tree(&self.examples);
        let main_sections=sections.iter().filter(|section|section.name!="Help").collect::<Vec<_>>();
        let sidebar_title=if main_sections.len()==1&&main_sections[0].name!="Music examples"{main_sections[0].name.clone()}else{"Pure Data".into()};
        let (position,width)=self.monitor.read(cx).geometry(window.viewport_size());
        *crate::MONITOR_REGION.lock().unwrap()=self.monitor_visible.then_some([position[0],position[1],width,112.]);
        div()
            .track_focus(&self.focus)
            .relative()
            .on_mouse_move(cx.listener(|this,event:&MouseMoveEvent,window,cx|{if this.monitor.read(cx).dragging(){this.monitor.update(cx,|monitor,cx|monitor.drag_to(event.position,window.viewport_size(),cx));}}))
            .on_mouse_up(MouseButton::Left,cx.listener(|this,event:&MouseUpEvent,window,cx|{this.monitor.update(cx,|monitor,cx|{if monitor.dragging(){monitor.drag_to(event.position,window.viewport_size(),cx);}monitor.end_drag();});cx.notify();}))
            .on_mouse_up_out(MouseButton::Left,cx.listener(|this,event:&MouseUpEvent,window,cx|{this.monitor.update(cx,|monitor,cx|{if monitor.dragging(){monitor.drag_to(event.position,window.viewport_size(),cx);}monitor.end_drag();});cx.notify();}))
            .v_flex()
            .on_action(cx.listener(|e, action: &PdMenuAction, window, cx| {
                e.menu_action(action,window,cx);
            }))
            .on_action(cx.listener(|e,_:&crate::editor::ShowConsole,window,cx|{
                let panel=e.console.entity_id().into();
                e.dock.update(cx,|dock,cx|{
                    if !dock.is_dock_open(DockPlacement::Bottom){dock.toggle_dock(DockPlacement::Bottom,window,cx);}
                    dock.select_panel(panel,window,cx);
                });
            }))
            .on_action(cx.listener(|e,_:&crate::editor::ShowJavaScript,window,cx|{let panel=e.script.entity_id().into();e.dock.update(cx,|dock,cx|{if !dock.is_dock_open(DockPlacement::Bottom){dock.toggle_dock(DockPlacement::Bottom,window,cx);}dock.select_panel(panel,window,cx);});}))
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .when(self.menu_visible,|view|view.child(div().flex_shrink_0().child(self.menu_bar.clone())))
            .child(
                div()
                    .h_flex()
                    .flex_1()
                    .min_h_0()
                    .when(!self.collapsed, |d| {
                        d.child(
                            Sidebar::new("pd-sidebar")
                                .w(px(220.))
                                .header(
                                    SidebarHeader::new()
                                        .child(div().h_flex().w_full().justify_between().gap_2().child(div().text_size(px(12.)).font_bold().child(sidebar_title.clone())).child(Button::new("toggle-sidebar").label("Sidebar").small().on_click(cx.listener(|this,_,window,cx|{this.focus.focus(window,cx);this.collapsed=!this.collapsed;cx.notify();})))),
                                )
                                .children(sections.into_iter().map(|section|{
                                    let is_help=section.name=="Help";
                                    let mut group=SidebarGroup::new(if is_help||section.name==sidebar_title{String::new()}else{section.name}).child(SidebarMenu::new().children(
                                        catalog_items(&section.entries,&self.examples,&editor,self.editor.read(cx).sample_id.as_deref(),&workspace)
                                    ));
                                    if is_help{let search=self.help_search.clone();let workspace=workspace.clone();group=group.suffix(move|window,_|{let workspace=workspace.clone();div().h_flex().w_full().justify_between().gap_2().child(link::Link::new("help-catalog-link").child("Catalog").on_click(move|_,_,cx|{let _=workspace.update(cx,|workspace,cx|{workspace.help_back(cx);});})).child(combobox::Combobox::new(&search).small().w(px(138.)).placeholder("Search catalog...").search_placeholder("Search catalog...").highlight_matches(true).menu_width(px((f32::from(window.viewport_size().width)-24.).min(420.))))});}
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
                                )),
                        )
                    })
                    .child(
                        div()
                            .v_flex().flex_1()
                            .min_w_0().min_h_0()
                            .size_full()
                            .when(self.help_catalog_open,|view|view.child(self.help_catalog.clone())).when(!self.help_catalog_open,|view|view.when(self.help_playback.active,|view|view.child(self.help_toolbar(cx))).child(div().flex_1().min_h_0().child(self.dock.clone()))),
                    ),
            )
            .when(self.monitor_visible,|page|page.child(div().absolute().left(px(position[0])).top(px(position[1])).w(px(width)).child(self.monitor.clone())))
    }
}

fn catalog_items(entries:&[crate::library::CatalogEntry],examples:&[crate::library::Example],editor:&Entity<Editor>,active:Option<&str>,workspace:&WeakEntity<Workspace>)->Vec<SidebarMenuItem>{
    entries.iter().map(|entry|match entry{
        crate::library::CatalogEntry::Folder{name,key,entries}=>SidebarMenuItem::new(name.clone())
            .id(SharedString::from(format!("folder-{key}"))).text_size(px(11.))
            .click_to_toggle(true).default_open(false)
            .children(catalog_items(entries,examples,editor,active,workspace)),
        crate::library::CatalogEntry::Example(index)=>{
            let example=&examples[*index];let id=example.id.clone();let editor=editor.clone();let workspace=workspace.clone();
            SidebarMenuItem::new(example.title.clone()).text_size(px(11.))
                .id(SharedString::from(format!("example-{id}"))).active(active==Some(id.as_str()))
                .on_click(move|_,_,cx|{let _=workspace.update(cx,|workspace,cx|{workspace.leave_help(cx);workspace.help_catalog_open=false;cx.notify();});if let Err(error)=editor.read(cx).host_bridge.dispatch("example",&id){editor.update(cx,|e,cx|{e.logs.push(error);cx.notify();});}})
        }
    }).collect()
}
