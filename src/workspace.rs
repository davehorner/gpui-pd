use crate::editor::Editor;
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::{
    button::Button,
    dock::{
        BasePanel, DockArea, DockLayout, DockPlacement, DockSkin, Panel, PanelEvent, panel_handle,
    },
    sidebar::{Sidebar, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem},
    *,
};
use gpui_kit::{prelude::*, *};
use std::rc::Rc;

struct Console {
    editor: Entity<Editor>,
    focus: FocusHandle,
}
impl EventEmitter<PanelEvent> for Console {}
impl Focusable for Console {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl BasePanel for Console {
    fn panel_name(&self) -> &'static str {
        "PdConsole"
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
}
impl Panel for Console {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Pd console"
    }
}
impl Render for Console {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("console")
            .size_full()
            .min_w_0()
            .overflow_y_scroll()
            .p_3()
            .font_family("JetBrains Mono")
            .text_size(px(12.))
            .children(self.editor.read(cx).logs.iter().map(|s| {
                div()
                    .w_full()
                    .min_w_0()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(s.clone())
            }))
    }
}

struct JavaScriptConsole {
    editor:Entity<Editor>,input:Entity<TextareaState>,output:Vec<String>,running:bool,script_name:String,focus:FocusHandle,generation:Rc<std::cell::Cell<u64>>,scheduled:Rc<std::cell::RefCell<Vec<Task<()>>>>,
}
impl EventEmitter<PanelEvent> for JavaScriptConsole {}
impl Focusable for JavaScriptConsole{fn focus_handle(&self,_:&App)->FocusHandle{self.focus.clone()}}
impl BasePanel for JavaScriptConsole{fn panel_name(&self)->&'static str{"PdJavaScriptConsole"}fn closable(&self,_:&App)->bool{false}}
impl Panel for JavaScriptConsole{fn title(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement{"JavaScript"}}
impl JavaScriptConsole{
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
        {self.running=true;let editor=self.editor.clone();cx.spawn(async move|panel,cx|{if generation.get()!=run_id{return;}let host_cx=cx.clone();let result=crate::native_js::run(&source,move|command,argument|host_cx.update(|cx|editor.update(cx,|e,cx|match command{"schedule-message"=>{let mut value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;let delay=value["delay"].as_u64().filter(|v|*v<=60000).ok_or("Delay must be 0..60000 ms")?;value.as_object_mut().unwrap().remove("delay");let host=e.host_bridge.clone();let generation=generation.clone();let timer=cx.background_executor().timer(std::time::Duration::from_millis(delay));scheduled.borrow_mut().push(cx.spawn(async move|_,_|{timer.await;if generation.get()!=run_id{return;}let _=host.dispatch("message",&value.to_string());}));Ok(String::new())},"start"|"stop"=>{e.host(command,cx);Ok(String::new())},"message"=>{e.host_bridge.dispatch("message",argument)?;Ok(String::new())},_=>e.command(command,argument,cx)})).map_err(|e|e.to_string()));let _=panel.update(cx,|panel,cx|{panel.running=false;match result{Ok(lines)=>{panel.output.extend(lines);panel.output.push("JavaScript completed.".into());},Err(error)=>panel.output.push(error)}if panel.output.len()>200{panel.output.drain(..panel.output.len()-200);}cx.notify();});}).detach();}
        #[cfg(all(not(feature="native-host"),not(target_family="wasm")))]
        self.output.push("Enable native-host to run the native JavaScript console.".into());
        cx.notify();
    }
}
impl Render for JavaScriptConsole{
    fn render(&mut self,_:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
        div().v_flex().size_full().min_h_0().p_2().gap_1()
        .child(div().id("javascript-toolbar").h_flex().overflow_x_scroll().flex_shrink_0().gap_2().items_center()
            .child(Button::new("run-js").label(if self.running{"Running…"}else{"Run JavaScript"}).small().disabled(self.running).on_click(cx.listener(|e,_,_,cx|e.run(cx))))
            .child(Button::new("inspect-js").label("Inspect example").small().on_click(cx.listener(|e,_,w,cx|{e.input.update(cx,|input,cx|input.set_value(include_str!("console-inspect.js"),w,cx));})))
            .child(Button::new("tone-js").label("Demo example").small().on_click(cx.listener(|e,_,w,cx|{e.input.update(cx,|input,cx|input.set_value(include_str!("console-tone.js"),w,cx));})))
            .child(Button::new("patch-script").label("Onload script").small().on_click(cx.listener(|e,_,w,cx|{match crate::patch_script::read(&e.editor.read(cx).patch,"onload"){Some(source)=>{e.script_name="onload".into();e.input.update(cx,|input,cx|input.set_value(source,w,cx));},None=>e.output.push("This patch has no embedded script.".into())}cx.notify();})))
            .child(Button::new("onbang-script").label("Onbang script").small().on_click(cx.listener(|e,_,w,cx|{if let Some(source)=crate::patch_script::read(&e.editor.read(cx).patch,"onbang"){e.script_name="onbang".into();e.input.update(cx,|input,cx|input.set_value(source,w,cx));}else{e.output.push("No embedded onbang script.".into());}cx.notify();})))
            .child(Button::new("save-patch-script").label("Save script to patch").small().on_click(cx.listener(|e,_,_,cx|{let source=e.input.read(cx).value().to_string();let result=e.editor.update(cx,|editor,cx|editor.command("save-patch-script",&serde_json::json!({"name":e.script_name,"source":source}).to_string(),cx));e.output.push(match result{Ok(_)=>"Script saved in patch. Save .pd to keep it on disk.".into(),Err(error)=>error});cx.notify();})))
            .child(Button::new("clear-js").label("Clear output").small().on_click(cx.listener(|e,_,_,cx|{e.output.clear();cx.notify();}))))
        .child(Textarea::new(&self.input).w_full().flex_1().min_h(px(60.)))
        .child(div().id("javascript-output").h(px(52.)).flex_shrink_0().overflow_y_scroll().font_family("JetBrains Mono").text_size(px(12.)).children(self.output.iter().map(|line|div().child(line.clone())))
            .when(cfg!(target_family="wasm"),|view|view.children(self.editor.read(cx).logs.iter().rev().take(5).rev().map(|line|div().child(line.clone())))))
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
                item("Print…", "", false),
                item("Quit", "", false),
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
                item("Font", "", false),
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
            vec![item("Load Meter", "", false), item("Message…", "", false)],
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
    monitor:Entity<crate::monitor::VuMonitor>,
    monitor_visible:bool,
    menu_visible:bool,
    menu_extensions:Vec<OwnedMenu>,
    editor: Entity<Editor>,
    menu_bar: Entity<gpui_kit::component::menu::AppMenuBar>,
    menu_state: (bool, bool, bool, bool, bool),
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
    pub fn menu_bar(&self)->Entity<gpui_kit::component::menu::AppMenuBar>{self.menu_bar.clone()}
    /// Let an embedding application hoist the menu without duplicating Pd menus.
    pub fn configure_menu(&mut self,visible:bool,extensions:Vec<OwnedMenu>,cx:&mut Context<Self>){
        self.menu_visible=visible;self.menu_extensions=extensions;
        let mut menus=pd_menus(self.menu_state);menus.extend(self.menu_extensions.clone());
        gpui_kit::component::GlobalState::global_mut(cx).set_app_menus(menus);
        self.menu_bar.update(cx,|bar,cx|bar.reload(cx));cx.notify();
    }
    pub fn menu_action(&mut self,action:&PdMenuAction,window:&mut Window,cx:&mut Context<Self>){
        if matches!(action.command.as_str(),"console"|"javascript"){let panel=if action.command=="javascript"{self.script.entity_id()}else{self.console.entity_id()}.into();self.dock.update(cx,|dock,cx|{if !dock.is_dock_open(DockPlacement::Bottom){dock.toggle_dock(DockPlacement::Bottom,window,cx);}dock.select_panel(panel,window,cx);});cx.notify();return;}
        if action.command=="monitor"{self.monitor_visible=!self.monitor_visible;cx.notify();return;}
        self.editor.update(cx,|editor,cx|editor.menu_action(&action.command,window,cx));
    }
    /// Forward an explicit host action, for example opening a bundled example.
    pub fn host_command(&self,command:&str,argument:&str,cx:&App)->Result<(),String>{
        self.editor.read(cx).host_bridge.dispatch(command,argument)
    }
    pub fn new(editor: Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_examples(editor,crate::library::examples(),window,cx)
    }
    pub fn with_examples(editor: Entity<Editor>, examples:Vec<crate::library::Example>, window: &mut Window, cx: &mut Context<Self>) -> Self {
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
            if workspace.update(cx,|workspace,cx|{if workspace.monitor_visible{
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
            focus: cx.focus_handle(),
        });
        let script=cx.new(|cx|{cx.observe(&editor,|panel:&mut JavaScriptConsole,editor,cx|{if editor.read(cx).cancel_scripts{editor.update(cx,|editor,_|editor.cancel_scripts=false);panel.scheduled.borrow_mut().clear();panel.generation.set(panel.generation.get()+1);}
let script=editor.read(cx).script_requested.clone();let creation=script.is_some();if creation{editor.update(cx,|e,_|{e.script_requested=None;});let source={crate::patch_script::read(&editor.read(cx).patch,script.as_deref().unwrap()).unwrap_or_else(||"throw new Error('Missing embedded JavaScript text buffer');".into())};panel.run_source(source,cx);}cx.notify();}).detach();JavaScriptConsole{editor:editor.clone(),input:cx.new(|cx|TextareaState::new(window,cx).rows(3).default_value(include_str!("console-tone.js"))),output:vec![],running:false,script_name:"onload".into(),focus:cx.focus_handle(),generation:Rc::new(std::cell::Cell::new(0)),scheduled:Rc::new(std::cell::RefCell::new(Vec::new()))}});
        #[cfg(all(feature = "shell", not(target_family = "wasm")))]
        let shell = crate::scripting::init(editor.clone(), window, cx);
        #[cfg(all(feature = "shell", not(target_family = "wasm")))]
        let shell_panel = cx.new(|cx| ScriptPanel {
            root: shell.1.clone(),
            focus: cx.focus_handle(),
        });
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
            let bottom = bottom.panel_view(panel_handle(shell_panel), cx);
            d.set_dock(DockPlacement::Bottom, bottom, window, cx);
            d.set_dock_size(DockPlacement::Bottom, px(260.), window, cx);
            d.set_dock_collapsible(DockPlacement::Bottom, true, window, cx);
            if d.is_dock_open(DockPlacement::Bottom) {
                d.toggle_dock(DockPlacement::Bottom, window, cx);
            }
        });
        Self {
            monitor,monitor_visible:false,
            menu_visible:true,menu_extensions:Vec::new(),
            editor,
            menu_bar,
            menu_state,
            dock,
            _skin: skin,
            collapsed: false,
            console,script,
            examples,
            #[cfg(all(feature = "shell", not(target_family = "wasm")))]
            _shell: Some(shell),
        }
    }
}
impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.editor.clone();
        let (position,width)=self.monitor.read(cx).geometry(window.viewport_size());
        *crate::MONITOR_REGION.lock().unwrap()=self.monitor_visible.then_some([position[0],position[1],width,112.]);
        div()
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
                    .items_center()
                    .gap_2()
                    .p_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        Button::new("toggle-sidebar")
                            .label("Sidebar")
                            .small()
                            .on_click(cx.listener(|e, _, _, cx| {
                                e.collapsed = !e.collapsed;
                                cx.notify();
                            })),
                    )
                    .child(div().font_bold().mr_4().child("Pure Data"))
                    .children(
                        [
                            ("open", "Open…"),
                            ("save", "Save .pd"),
                            ("start", "Start DSP"),
                            ("stop", "Stop DSP"),
                        ]
                        .into_iter()
                        .map(|(id, label)| {
                            let editor = editor.clone();
                            let sample=editor.read(cx).sample_id.is_some();
                            Button::new(id)
                                .label(if sample&&id=="start"{"Play"}else if sample&&id=="stop"{"Stop"}else{label})
                                .small()
                                .on_click(move |_, _, cx| editor.update(cx, |e, cx| {
                                    if id=="start"&&e.sample_id.is_some()&&!e.has_runtime_view(){if let Err(error)=e.host_bridge.dispatch("play-example",""){e.logs.push(error);cx.notify();}}
                                    else{e.host(id,cx);}
                                }))
                        }),
                    )
                    .child(div().flex_1())
                    .child(self.editor.read(cx).audio.clone()),
            )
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
                                        .child(div().font_bold().child("Workspace")),
                                )
                                .child(SidebarGroup::new("Music examples").child(SidebarMenu::new().children(
                                    self.examples.iter().map(|e|e.category.clone()).fold(Vec::<String>::new(),|mut categories,category|{if !categories.contains(&category){categories.push(category);}categories}).into_iter().map(|category|{
                                        SidebarMenuItem::new(category.clone()).id(SharedString::from(format!("music-{category}"))).click_to_toggle(true).children(
                                            self.examples.iter().filter(|example|example.category==category).map(|example|{
                                                let id=example.id.clone();let editor=editor.clone();
                                                SidebarMenuItem::new(example.title.clone()).id(SharedString::from(format!("example-{id}"))).active(self.editor.read(cx).sample_id.as_deref()==Some(id.as_str())).on_click(move|_,_,cx|{
                                                    if let Err(error)=editor.read(cx).host_bridge.dispatch("example",&id){editor.update(cx,|e,cx|{e.logs.push(error);cx.notify();});}
                                                })
                                            }).collect::<Vec<_>>()
                                        )
                                    })
                                )))
                                .child(SidebarGroup::new("Tests").child(SidebarMenu::new().children(crate::library::tests().into_iter().map(|test|{
                                    let id=test.id;let editor=editor.clone();SidebarMenuItem::new(test.title).id(SharedString::from(format!("example-{id}"))).active(self.editor.read(cx).sample_id.as_deref()==Some(id.as_str())).on_click(move|_,_,cx|{if let Err(error)=editor.read(cx).host_bridge.dispatch("example",&id){editor.update(cx,|editor,cx|{editor.logs.push(error);cx.notify();});}})
                                }))))
                                .child(
                                    SidebarGroup::new("Put").child(
                                        SidebarMenu::new().children(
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
                                                    SidebarMenuItem::new(label).on_click(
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
                                ),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .size_full()
                            .child(self.dock.clone()),
                    ),
            )
            .when(self.monitor_visible,|page|page.child(div().absolute().left(px(position[0])).top(px(position[1])).w(px(width)).child(self.monitor.clone())))
    }
}
