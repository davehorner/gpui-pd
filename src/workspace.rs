use crate::editor::Editor;
#[cfg(target_family = "wasm")]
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

#[cfg(target_family = "wasm")]
struct BrowserScripts {
    host: Rc<dyn crate::EditorHost>,
    input: Entity<TextareaState>,
    focus: FocusHandle,
}
#[cfg(target_family = "wasm")]
impl EventEmitter<PanelEvent> for BrowserScripts {}
#[cfg(target_family = "wasm")]
impl Focusable for BrowserScripts {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
#[cfg(target_family = "wasm")]
impl BasePanel for BrowserScripts {
    fn panel_name(&self) -> &'static str {
        "BrowserScripts"
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
}
#[cfg(target_family = "wasm")]
impl Panel for BrowserScripts {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "JavaScript"
    }
}
#[cfg(target_family = "wasm")]
impl Render for BrowserScripts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .v_flex()
            .size_full()
            .p_2()
            .gap_2()
            .child(
                div()
                    .id("workspace-toolbar")
                    .h_flex()
                    .overflow_x_scroll()
                    .flex_shrink_0()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("run-js")
                            .label("Run JavaScript")
                            .small()
                            .on_click(cx.listener(|e, _, _, cx| {
                                let source = e.input.read(cx).value().to_string();
                                let _ = e.host.dispatch("script", &source);
                            })),
                    )
                    .child("Browser JavaScript · editor API: pd"),
            )
            .child(Textarea::new(&self.input).size_full())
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
        "JavaScript"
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
    menu_visible:bool,
    menu_extensions:Vec<OwnedMenu>,
    editor: Entity<Editor>,
    menu_bar: Entity<gpui_kit::component::menu::AppMenuBar>,
    menu_state: (bool, bool, bool, bool, bool),
    dock: Entity<DockArea>,
    _skin: Rc<DockSkin>,
    collapsed: bool,
    console: Entity<Console>,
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
        let menu_state = editor.read(cx).menu_state();
        gpui_kit::component::GlobalState::global_mut(cx).set_app_menus(pd_menus(menu_state));
        let menu_bar = gpui_kit::component::menu::AppMenuBar::new(cx);
        let (dock, skin) = DockSkin::dock_area("pd-dock", Some(1), window, cx);
        let console = cx.new(|cx| Console {
            editor: editor.clone(),
            focus: cx.focus_handle(),
        });
        #[cfg(target_family = "wasm")]
        let script = cx.new(|cx| BrowserScripts {
            host: editor.read(cx).host_bridge.clone(),
            input: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .rows(4)
                    .default_value("pd.add('osc~ 440', 400, 150);\npd.print(pd.snapshot());")
            }),
            focus: cx.focus_handle(),
        });
        #[cfg(all(feature = "shell", not(target_family = "wasm")))]
        let shell = crate::scripting::init(editor.clone(), window, cx);
        #[cfg(all(feature = "shell", not(target_family = "wasm")))]
        let script = cx.new(|cx| ScriptPanel {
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
            #[cfg(target_family = "wasm")]
            let bottom = bottom.panel_view(panel_handle(script), cx);
            #[cfg(all(feature = "shell", not(target_family = "wasm")))]
            let bottom = bottom.panel_view(panel_handle(script), cx);
            d.set_dock(DockPlacement::Bottom, bottom, window, cx);
            d.set_dock_size(DockPlacement::Bottom, px(170.), window, cx);
            d.set_dock_collapsible(DockPlacement::Bottom, true, window, cx);
        });
        Self {
            menu_visible:true,menu_extensions:Vec::new(),
            editor,
            menu_bar,
            menu_state,
            dock,
            _skin: skin,
            collapsed: false,
            console,
            examples,
            #[cfg(all(feature = "shell", not(target_family = "wasm")))]
            _shell: Some(shell),
        }
    }
}
impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.editor.clone();
        div()
            .v_flex()
            .on_action(cx.listener(|e, action: &PdMenuAction, window, cx| {
                e.editor.update(cx, |editor, cx| editor.menu_action(&action.command, window, cx));
            }))
            .on_action(cx.listener(|e,_:&crate::editor::ShowConsole,window,cx|{
                let panel=e.console.entity_id().into();
                e.dock.update(cx,|dock,cx|{
                    if !dock.is_dock_open(DockPlacement::Bottom){dock.toggle_dock(DockPlacement::Bottom,window,cx);}
                    dock.select_panel(panel,window,cx);
                });
            }))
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
                                    if id=="start"&&e.sample_id.is_some(){if let Err(error)=e.host_bridge.dispatch("play-example",""){e.logs.push(error);cx.notify();}}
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
    }
}
