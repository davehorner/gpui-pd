use crate::model::{Node, Patch, Wire};
use gpui_kit::component::{
    button::Button,
    dock::{BasePanel, Panel, PanelEvent},
    input::{Input, InputState},
    *,
};
use gpui_kit::{prelude::*, *};
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};
actions!(pd_editor, [ShowConsole,ShowJavaScript]);

struct RuntimeFrame{owner:u32,name:String,patch:Patch,undo:Vec<History>,redo:Vec<History>}

enum Drag {
    RuntimeArray{id:u32,frame:(f32,f32,f32,f32),range:[f32;2],last:usize},
    Gop {id:u32,node:Node,start:Point<Pixels>,value:f32},
    Marquee {
        start: (f32, f32),
        current: (f32, f32),
        base: BTreeSet<usize>,
    },
    Object {
        positions: Vec<(usize, f32, f32)>,
        start: Point<Pixels>,
        moved: bool,
    },
    Control {
        index: usize,
        start: Point<Pixels>,
        value: f32,
    },
    Array {
        path: Vec<usize>,
        index: usize,
        frame: (f32, f32, f32, f32),
        last: usize,
    },
}
struct History {
    patch: Patch,
    arrays: bool,
}
pub struct Editor {
    pub(crate) cancel_scripts:bool,
    pub(crate) script_requested:Option<String>,
    pub(crate) host_bridge: Rc<dyn crate::EditorHost>,
    pub patch: Patch,
    pub document_name: String,
    pub sample_info: Option<String>,
    pub sample_id: Option<String>,
    path: Vec<usize>,
    focus: FocusHandle,
    selected: Option<usize>,
    selection: BTreeSet<usize>,
    clipboard: Option<String>,
    paste_serial: u32,
    zoom: f32,
    find_input: Entity<InputState>,
    show_find: bool,
    last_find: Option<u32>,
    pointer: (f32, f32),
    selected_wire: Option<usize>,
    pending_wire: Option<(usize, usize)>,
    drag: Option<Drag>,
    edit_mode: bool,
    pub(crate) dirty: bool,
    pending_structure: bool,
    next_id: u32,
    engine_started: bool,
    restore_arrays: bool,
    replace_document: bool,
    undo: Vec<History>,
    redo: Vec<History>,
    object_input: Entity<InputState>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    values: BTreeMap<String, f32>,
    bang_flashes:BTreeMap<String,web_time::Instant>,
    gops:BTreeMap<u32,crate::gop::View>,
    #[cfg(target_os="android")]last_tap:Option<(std::time::Instant,(f32,f32))>,
    runtime_frames:Vec<RuntimeFrame>,
    runtime_arrays:BTreeMap<u32,Vec<f32>>,
    runtime_nodes:BTreeMap<u32,crate::gop::Control>,
    pub logs: Vec<String>,
    pub audio: String,
}
impl Editor {
    pub fn menu_state(&self) -> (bool, bool, bool, bool, bool) {
        (
            self.runtime_frames.last().map(|v|!v.undo.is_empty()).unwrap_or(!self.undo.is_empty()),
            self.runtime_frames.last().map(|v|!v.redo.is_empty()).unwrap_or(!self.redo.is_empty()),
            !self.selection.is_empty(),
            self.edit_mode,
            !self.path.is_empty()||!self.runtime_frames.is_empty(),
        )
    }
    fn parent_view(&mut self){self.sync_live();if self.runtime_frames.pop().is_none(){self.path.pop();}if let Some(view)=self.runtime_frames.last(){let _=self.host_bridge.dispatch("view-refresh",&view.owner.to_string());}self.reset_selection();self.drag=None;}
    pub fn menu_action(&mut self, command: &str, window: &mut Window, cx: &mut Context<Self>) {


        if let Some(key) = command.strip_prefix("put:") {
            self.edit_mode = true;
            if key == "symbol" {
                self.add("symbolatom", "10 0 0 0 - - - 0", window, cx);
            } else if let Some((kind, text)) =
                crate::shortcuts::put(key, key.len() == 1 && key.chars().all(char::is_alphabetic))
            {
                self.add(kind, text, window, cx);
            }
        } else {
            match command {
                "new" => {
                    let _ = self.command("load", "#N canvas 0 0 900 650 12;", cx);
                }
                "open" | "save" | "start" | "stop" => self.host(command, cx),
                "edit-mode" => {
                    self.edit_mode = !self.edit_mode;
                    self.drag = None;
                    self.pending_wire = None;
                }
                "zoom-in" => self.zoom = (self.zoom + 0.25).min(3.),
                "zoom-out" => self.zoom = (self.zoom - 0.25).max(0.5),
                "zoom-reset" => self.zoom = 1.,
                "clear-console" => self.logs.clear(),
                "find" => {
                    self.show_find = true;
                    self.find_input.read(cx).focus_handle(cx).focus(window, cx);
                }
                "find-next" => self.find_next(window, cx),
                "console" => window.dispatch_action(Box::new(ShowConsole), cx),
                "javascript" => window.dispatch_action(Box::new(ShowJavaScript),cx),
                "properties" => self.properties(window, cx),
                "root" => {
                    self.runtime_frames.clear();self.path.clear();
                    self.reset_selection();
                }
                "manual" => cx.open_url("https://msp.ucsd.edu/Pd_documentation/index.htm"),
                "objects" => cx.open_url("https://msp.ucsd.edu/Pd_documentation/x5.htm"),
                "website" => cx.open_url("https://puredata.info/"),
                "paste" => self.paste_clipboard(cx),
                "copy" | "cut" => {
                    if let Ok(source) = self.command(command, "", cx) {
                        if !source.is_empty() {
                            cx.write_to_clipboard(ClipboardItem::new_string(source));
                        }
                    }
                }
                _ => {
                    if let Err(error) = self.command(command, "", cx) {
                        self.logs.push(error);
                    }
                }
            }
        }
        self.sync_live();
        cx.notify();
    }
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        #[cfg(all(feature="native-host",not(target_family="wasm")))]
        return Self::with_host(Rc::new(crate::native_host::NativeHost::new(std::env::temp_dir().join(format!("gpui-pd-editor-{}",std::process::id()))).expect("Native Pd editor storage")),window,cx);
        #[cfg(not(all(feature="native-host",not(target_family="wasm"))))]
        Self::with_host(Rc::new(crate::BrowserHost), window, cx)
    }
    pub fn with_host(host_bridge: Rc<dyn crate::EditorHost>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |editor,cx|{
            if editor.update(cx, |editor,cx| editor.host("start",cx)).is_err(){return;}
            loop{
            cx.background_executor().timer(std::time::Duration::from_millis(33)).await;
            if editor.update(cx,|editor,cx|{
                let now=web_time::Instant::now();let expired=editor.bang_flashes.iter().filter(|(_,until)|now>=**until).map(|(id,_)|id.clone()).collect::<Vec<_>>();for id in expired{editor.bang_flashes.remove(&id);editor.values.insert(id,0.);cx.notify();}
                for (command,argument) in editor.host_bridge.poll(){if let Err(error)=editor.command(&command,&argument,cx){editor.logs.push(error);}}
            }).is_err(){break;}
            }
        }).detach();
        let mut patch = Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
        let mut next_id = 1;
        patch.ensure_ids(&mut next_id);
        Self {
            cancel_scripts:false,script_requested:None,
            host_bridge,
            patch,
            document_name: "editor-demo.pd".into(),
            sample_info: None,
            sample_id: None,
            path: vec![],
            focus: cx.focus_handle(),
            selected: None,
            selection: BTreeSet::new(),
            clipboard: None,
            paste_serial: 0,
            zoom: 1.,
            find_input: cx.new(|cx| InputState::new(window, cx).placeholder("Find object text")),
            show_find: false,
            last_find: None,
            pointer: (300., 130.),
            selected_wire: None,
            pending_wire: None,
            drag: None,
            edit_mode: false,
            dirty: false,
            pending_structure: false,
            next_id,
            engine_started: false,
            restore_arrays: false,
            replace_document: false,
            undo: vec![],
            redo: vec![],
            object_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("Object text / numeric value")),
            bounds: Rc::new(Cell::new(Bounds::default())),
            values: BTreeMap::new(),bang_flashes:BTreeMap::new(),
            #[cfg(target_os="android")]last_tap:None,
            gops:BTreeMap::new(),runtime_frames:vec![],runtime_arrays:BTreeMap::new(),runtime_nodes:BTreeMap::new(),
            logs: vec![
                "Pure Data — upstream engine".into(),
                "Double-click a subpatch to enter. Ctrl+E switches between edit and run.".into(),
            ],
            audio: "DSP off".into(),
        }
    }
    fn edit_root(&self)->&Patch{self.runtime_frames.last().map(|v|&v.patch).unwrap_or(&self.patch)}
    fn edit_path(&self)->Vec<usize>{if self.has_runtime_view(){vec![]}else{self.path.clone()}}
    fn array_checkpoint(&mut self){if let Some(view)=self.runtime_frames.last_mut(){if let Some(entry)=view.undo.last_mut(){entry.arrays=true;}}else if let Some(entry)=self.undo.last_mut(){entry.arrays=true;}}
    pub(crate) fn has_runtime_view(&self)->bool{!self.runtime_frames.is_empty()}
    pub(crate) fn save_source(&self)->String{self.runtime_frames.last().map(|v|&v.patch).unwrap_or(&self.patch).source()}
    pub(crate) fn save_name(&self)->String{self.runtime_frames.last().map(|v|v.name.rsplit('/').next().unwrap_or("abstraction.pd").to_owned()).unwrap_or_else(||self.document_name.clone())}
    fn current(&self) -> &Patch {
        self.runtime_frames.last().map(|view|&view.patch).unwrap_or_else(||self.patch.at(&self.path))
    }
    fn current_mut(&mut self) -> &mut Patch {
        if let Some(view)=self.runtime_frames.last_mut(){&mut view.patch}else{self.patch.at_mut(&self.path)}
    }
    fn checkpoint(&mut self) {
        if let Some(view)=self.runtime_frames.last_mut(){view.patch.ensure_ids(&mut self.next_id);view.undo.push(History{patch:view.patch.clone(),arrays:false});if view.undo.len()>100{view.undo.remove(0);}view.redo.clear();self.pending_structure=true;self.dirty=true;return;}
        self.patch.ensure_ids(&mut self.next_id);
        self.pending_structure = true;
        self.undo.push(History {
            patch: self.patch.clone(),
            arrays: false,
        });
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }
    fn reset_selection(&mut self) {
        self.selected = None;
        self.selection.clear();
        self.selected_wire = None;
        self.pending_wire = None;
        self.drag = None;
    }
    #[cfg(target_family = "wasm")]
    pub fn canvas_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }
    fn delete_selected(&mut self) {
        if !self.selection.is_empty() {
            self.checkpoint();
            let selected = self.selection.clone();
            self.current_mut().delete_selection(&selected);
            self.reset_selection();
        } else if let Some(i) = self.selected_wire.take() {
            self.checkpoint();
            self.current_mut().wires.remove(i);
            self.pending_wire = None;
        }
    }
    fn nudge(&mut self, dx: f32, dy: f32) {
        if self.selection.is_empty() {
            return;
        }
        self.checkpoint();
        let selected = self.selection.clone();
        self.current_mut().move_selection(&selected, dx, dy);
    }
    fn commit_text(&mut self, cx: &mut Context<Self>) {
        if self.selection.len() != 1 {
            return;
        }
        if let Some(i) = self.selected {
            let text = self.object_input.read(cx).value().to_string();
            if self.edit_mode {
                if !text.contains([';', '\n', '\r']) {
                    self.checkpoint();
                    if let Err(error) = self.current_mut().set_object_text(i, &text) {
                        self.logs.push(error);
                    }
                }
            } else if self.current().nodes[i].kind == "symbolatom" {
                self.send(i, "symbol", serde_json::json!([text]));
            } else if let Ok(value) = text.parse::<f32>() {
                if value.is_finite() {
                    self.set_control(i, value);
                }
            }
        }
        self.sync_live();
        cx.notify();
    }
    fn paste_clipboard(&mut self, cx: &mut Context<Self>) {
        let task = cx.read_from_clipboard_async();
        cx.spawn(async move |editor, cx| match task.await {
            Ok(Some(item)) => {
                if let Some(text) = item.text() {
                    let _ = editor.update(cx, |e, cx| {
                        if let Err(error) = e.command("paste", &text, cx) {
                            e.logs.push(error);
                            cx.notify();
                        }
                    });
                }
            }
            Ok(None) => {}
            Err(error) => {
                let _ = editor.update(cx, |e, cx| {
                    e.logs
                        .push(format!("Clipboard: {error:?}. Use Ctrl+V to paste."));
                    cx.notify();
                });
            }
        })
        .detach();
    }
    fn find_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        fn visit(p: &Patch, query: &str, found: &mut Vec<u32>) {
            for (i, n) in p.nodes.iter().enumerate() {
                if n.text.to_lowercase().contains(query) {
                    found.push(p.ids[i]);
                }
                if let Some(child) = p.children.get(&i) {
                    visit(child, query, found);
                }
            }
        }
        let query = self.find_input.read(cx).value().to_lowercase();
        if query.is_empty() {
            return;
        }
        let mut found = vec![];
        visit(&self.patch, &query, &mut found);
        let next = self
            .last_find
            .and_then(|id| found.iter().position(|&n| n == id))
            .map(|i| (i + 1) % found.len().max(1))
            .unwrap_or(0);
        if let Some(&id) = found.get(next) {
            if let Some((path, index)) = self.patch.find_id(id) {
                self.path = path;
                self.reset_selection();
                self.selection.insert(index);
                self.selected = Some(index);
                self.last_find = Some(id);
                self.focus.focus(window, cx);
            }
        } else {
            self.logs.push(format!("No object contains {query:?}"));
        }
        cx.notify();
    }
    fn key_down(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {

        let k = &ev.keystroke;
        let key = k.key.to_lowercase();
        let modifier = k.modifiers.control || k.modifiers.platform;
        let mut handled = true;
        if modifier {
            let put = crate::shortcuts::put(&key, k.modifiers.shift);
            if let Some((kind, text)) = put {
                self.edit_mode = true;
                self.add(kind, text, window, cx);
                if matches!(key.as_str(), "1" | "2" | "5") {
                    self.object_input
                        .read(cx)
                        .focus_handle(cx)
                        .focus(window, cx);
                }
            } else {
                match (key.as_str(), k.modifiers.shift) {
                    ("e", _) => {
                        self.edit_mode = !self.edit_mode;
                        self.drag = None;
                        self.pending_wire = None;
                    }
                    ("z", shift) => {
                        let _ = self.command(if shift { "redo" } else { "undo" }, "", cx);
                    }
                    ("a", false) if self.edit_mode => {
                        let _ = self.command("select-all", "", cx);
                    }
                    ("d", false) if self.edit_mode => {
                        let _ = self.command("duplicate", "", cx);
                    }
                    ("k", false) if self.edit_mode => {
                        let _ = self.command("connect-selection", "", cx);
                    }
                    ("t", false) if self.edit_mode => {
                        let _ = self.command("triggerize", "", cx);
                    }
                    ("r", true) if self.edit_mode => {
                        let _ = self.command("tidy", "", cx);
                    }
                    ("c" | "x" | "v", false) if self.edit_mode => {
                        #[cfg(not(target_family = "wasm"))]
                        {
                            if key == "v" {
                                self.paste_clipboard(cx);
                            } else if let Ok(source) =
                                self.command(if key == "x" { "cut" } else { "copy" }, "", cx)
                            {
                                if !source.is_empty() {
                                    cx.write_to_clipboard(ClipboardItem::new_string(source));
                                }
                            }
                        }
                        // Browser clipboard events provide synchronous clipboardData.
                        #[cfg(target_family = "wasm")]
                        {
                            handled = false;
                        }
                    }
                    ("+" | "=" | "plus" | "equal" | "add", _) => {
                        self.zoom = (self.zoom + 0.25).min(3.)
                    }
                    ("-" | "minus" | "subtract", _) => self.zoom = (self.zoom - 0.25).max(0.5),
                    ("0", _) => self.zoom = 1.,
                    ("n", false) => {
                        let _ = self.command("load", "#N canvas 0 0 900 650 12;", cx);
                    }
                    ("s", _) => self.host("save", cx),
                    ("o", _) => self.host("open", cx),
                    ("/" | "slash", _) => self.host("start", cx),
                    ("." | "period", _) => self.host("stop", cx),
                    ("l", true) => self.logs.clear(),
                    ("r", false) => window.dispatch_action(Box::new(ShowConsole), cx),
                    ("f", false) => {
                        self.show_find = true;
                        self.find_input.read(cx).focus_handle(cx).focus(window, cx);
                    }
                    ("g", false) => self.find_next(window, cx),
                    _ => handled = false,
                }
            }
        } else if self.edit_mode && matches!(key.as_str(), "backspace" | "delete") {
            self.delete_selected();
        } else if key == "escape" {
            self.reset_selection();
        } else if self.edit_mode && matches!(key.as_str(), "up" | "down" | "left" | "right") {
            let amount = if k.modifiers.shift { 10. } else { 1. };
            let (dx, dy) = match key.as_str() {
                "up" => (0., -amount),
                "down" => (0., amount),
                "left" => (-amount, 0.),
                _ => (amount, 0.),
            };
            self.nudge(dx, dy);
        } else {
            handled = false;
        }
        if handled {
            self.sync_live();
            if self.edit_mode && self.focus.is_focused(window) && self.selection.len() == 1 {
                if let Some(i) = self.selected {
                    let text = self.current().nodes[i].text.clone();
                    self.object_input
                        .update(cx, |input, cx| input.set_value(text, window, cx));
                }
            }
            cx.stop_propagation();
            cx.notify();
        }
    }
    pub fn add(&mut self, kind: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {

        self.checkpoint();
        let (put_x, put_y) = self.pointer;
        let index = self.current().nodes.len();
        if kind == "subpatch" {
            self.current_mut()
                .children
                .insert(index, Patch::empty(text));
            self.current_mut().nodes.push(Node {
                kind: "restore".into(),
                x: put_x,
                y: put_y,
                text: format!("pd {text}"),
            });
        } else if kind == "graph" {
            let mut graph = Patch::empty("waveform");
            graph.nodes.push(Node {
                kind: "array".into(),
                x: 25.,
                y: 35.,
                text: format!("{text} 128 float 3"),
            });
            graph.data.insert(0, vec![0.; 128]);
            graph
                .extra
                .push("#X coords 0 1 127 -1 260 140 1 0 0".into());
            self.current_mut().children.insert(index, graph);
            self.current_mut().nodes.push(Node {
                kind: "restore".into(),
                x: put_x,
                y: put_y,
                text: "graph".into(),
            });
        } else {
            self.current_mut().nodes.push(Node {
                kind: kind.into(),
                text: text.into(),
                x: put_x,
                y: put_y,
            });
        }
        self.selected = Some(index);
        self.selection = BTreeSet::from([index]);
        self.object_input.update(cx, |i, cx| {
            i.set_value(self.current().nodes[index].text.clone(), window, cx)
        });
        cx.notify();
    }
    pub fn command(
        &mut self,
        command: &str,
        argument: &str,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        match command {
            "title" => return Ok(self.save_name()),
            "document-name" => self.document_name = argument.into(),
            "sample-info" => {
                let info: serde_json::Value =
                    serde_json::from_str(argument).map_err(|e| e.to_string())?;
                self.sample_id = info["id"].as_str().map(str::to_owned);
                self.sample_info = info["description"].as_str().map(str::to_owned);
                self.document_name = info["name"].as_str().unwrap_or("example.pd").into();
                self.edit_mode = false;
                self.reset_selection();
                self.drag = None;
            }
            "live-document" => {
                if let Some(view)=self.runtime_frames.last_mut(){view.patch.ensure_ids(&mut self.next_id);return serde_json::to_string(&crate::live::LiveDocument::scoped(&view.patch,view.owner,false)).map_err(|e|e.to_string());}
                self.patch.ensure_ids(&mut self.next_id);
                return serde_json::to_string(&crate::live::LiveDocument::new(
                    &self.patch,
                    false,
                    false,
                ))
                .map_err(|e| e.to_string());
            }
            "engine-loaded" => {
                self.engine_started = true;
                self.pending_structure = false;
                self.replace_document = false;
                self.restore_arrays = false;
            }
            "connect-selection" | "triggerize" | "tidy" => {
                let mut next = self.current().clone();
                match command {
                    "connect-selection" => {
                        next.connect_selection(&self.selection, self.selected_wire)
                    }
                    "triggerize" => next.trigger_selection(&self.selection, self.selected_wire),
                    _ => next.tidy_selection(&self.selection),
                }
                if &next != self.current() {
                    self.checkpoint();
                    *self.current_mut() = next;
                    self.selected_wire = None;
                }
            }
            "editing" => return Ok(self.edit_mode.to_string()),
            "selection" => {
                return serde_json::to_string(&self.selection).map_err(|e| e.to_string());
            }
            "select" => {
                let selected: BTreeSet<usize> =
                    serde_json::from_str(argument).map_err(|e| e.to_string())?;
                if selected.iter().any(|&i| i >= self.current().nodes.len()) {
                    return Err("Missing object".into());
                }
                self.selection = selected;
                self.selected = self.selection.last().copied();
                self.selected_wire = None;
            }
            "select-all" => {
                self.selection = (0..self.current().nodes.len()).collect();
                self.selected = self.selection.last().copied();
                self.selected_wire = None;
            }
            "copy" | "cut" => {
                if self.selection.is_empty() {
                    return Ok(String::new());
                }
                let source = self.current().selection(&self.selection).source();
                self.clipboard = Some(source.clone());
                self.paste_serial = 0;
                if command == "cut" {
                    self.delete_selected();
                    self.sync_live();
                    cx.notify();
                }
                return Ok(source);
            }
            "paste" => {
                let source = if argument.is_empty() {
                    self.clipboard.clone().ok_or("Clipboard is empty")?
                } else {
                    argument.into()
                };
                let source = if source.trim_start().starts_with("#N canvas ") {
                    source
                } else {
                    format!("#N canvas 0 0 900 650 12;\n{source}")
                };
                let fragment = Patch::parse(&source)?;
                if fragment.nodes.is_empty() {
                    return Ok(String::new());
                }
                self.checkpoint();
                self.paste_serial = if self.clipboard.as_deref() == Some(source.as_str()) {
                    self.paste_serial + 1
                } else {
                    1
                };
                self.clipboard = Some(source);
                let offset = self.paste_serial as f32 * 10.;
                self.selection = self.current_mut().paste_selection(fragment, offset, offset);
                self.selected = self.selection.last().copied();
                self.selected_wire = None;
            }
            "duplicate" => {
                if !self.selection.is_empty() {
                    let fragment = self.current().selection(&self.selection);
                    self.checkpoint();
                    self.selection = self.current_mut().paste_selection(fragment, 10., 10.);
                    self.selected = self.selection.last().copied();
                    self.selected_wire = None;
                }
            }
            "delete" => self.delete_selected(),
            "nudge" => {
                let (dx, dy): (f32, f32) =
                    serde_json::from_str(argument).map_err(|e| e.to_string())?;
                if !dx.is_finite() || !dy.is_finite() {
                    return Err("Invalid movement".into());
                }
                self.nudge(dx, dy);
            }
            "run-patch-script" => {self.script_requested=Some(argument.into());},
            "patch-script" => return crate::patch_script::read(&self.patch,&crate::patch_script::script_name(&self.patch).unwrap_or_default()).ok_or("This patch has no embedded script".into()),
            "save-patch-script" => {self.checkpoint();{let name=crate::patch_script::script_name(&self.patch).unwrap_or_default();let value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;let name=value["name"].as_str().unwrap_or(&name);let source=value["source"].as_str().ok_or("Missing script source")?;crate::patch_script::write(&mut self.patch,name,source)}?;self.patch.ensure_ids(&mut self.next_id);self.sync_live();},
            "source" => return Ok(self.runtime_frames.last().map(|v|&v.patch).unwrap_or(&self.patch).source()),
            "runtime-source" => return Ok(self.patch.runtime_source()),
            "snapshot" => return serde_json::to_string(self.edit_root()).map_err(|e| e.to_string()),
            "current" => return serde_json::to_string(self.current()).map_err(|e| e.to_string()),
            "load" => {
                self.runtime_frames.clear();self.runtime_arrays.clear();self.runtime_nodes.clear();self.gops.clear();
                let p = Patch::parse(argument)?;
                self.checkpoint();
                self.patch = p;
                self.document_name = "patch.pd".into();
                self.sample_info = None;
                self.sample_id = None;
                self.patch.ensure_ids(&mut self.next_id);
                self.replace_document = true;
                self.path.clear();
                self.reset_selection();
                self.values.clear();
                self.dirty = false;
            }
            "native-play-example" => {
                self.patch.ensure_ids(&mut self.next_id);
                self.host_bridge.dispatch("example-document",&serde_json::to_string(&crate::live::LiveDocument::new(&self.patch,false,true)).unwrap())?;
            }
            "native-saved" => {self.document_name=argument.into();self.dirty=false;self.logs.push(format!("Saved {argument}"));}
            "enter" => {
                let index: usize = argument.parse().map_err(|_| "Expected subpatch index")?;
                if !self.current().children.contains_key(&index) {
                    return Err("Object is not a subpatch".into());
                }
                self.path.push(index);
                self.reset_selection();
            }
            "navigate" => {
                let id: u32 = argument.parse().map_err(|_| "Expected canvas ID")?;
                let path = if id == 0 {
                    vec![]
                } else {
                    let (mut path, index) =
                        self.patch.find_id(id).ok_or("Canvas no longer exists")?;
                    if !self.patch.at(&path).children.contains_key(&index) {
                        return Err("Object is not a subpatch".into());
                    }
                    path.push(index);
                    path
                };
                self.path = path;
                self.reset_selection();
            }
            "parent" => {
                self.parent_view();
                self.reset_selection();
            }
            "event" => {
                self.logs.push(argument.into());
                if argument.starts_with("DSP ") {
                    self.audio = argument.into();
                }
                if argument == "DSP on" {
                    self.engine_started = true;
                }
                if self.logs.len() > 200 {
                    self.logs.remove(0);
                }
            }
            "meter-feedback" => {
                let values: Vec<(String, f32)> =
                    serde_json::from_str(argument).map_err(|e| e.to_string())?;
                for (key, value) in values {
                    if value.is_finite() {
                        self.feedback_value(key,value);
                    }
                }
            }
            "meters-reset" => {
                let doc = crate::live::LiveDocument::new(&self.patch, false, false);
                for node in doc.nodes.iter().filter(|node| node.flags & 4 != 0) {
                    self.values.insert(node.id.to_string(), -101.);
                    self.values.insert(format!("{}_peak", node.id), -101.);
                }
            }
            "meters" => {
                let doc = crate::live::LiveDocument::new(&self.patch, false, false);
                let meters = doc.nodes.iter().filter(|node| node.flags & 4 != 0).map(|node| serde_json::json!({
                    "id": node.id, "rms": self.values.get(&node.id.to_string()).copied().unwrap_or(-101.),
                    "peak": self.values.get(&format!("{}_peak", node.id)).copied().unwrap_or(-101.)
                })).collect::<Vec<_>>();
                return serde_json::to_string(&meters).map_err(|e| e.to_string());
            }
            "feedback" => {
                let (key, value): (String, f32) =
                    serde_json::from_str(argument).map_err(|e| e.to_string())?;
                if value.is_finite() {
                    self.feedback_value(key,value);
                }
            }
            "view-feedback" | "view-update" => {
                let view=crate::gop::RuntimeView::parse(argument)?;
                for control in &view.nodes{if control.flags&2!=0{let parsed=Patch::parse(&format!("#N canvas 0 0 100 100 12;{}",control.source))?;if let Some(data)=parsed.data.values().next(){self.runtime_arrays.insert(control.id,data.clone());}}}
                self.runtime_nodes.extend(view.nodes.iter().cloned().map(|n|(n.id,n)));
                let patch=view.patch();self.gops.extend(view.gops.iter().cloned().map(|v|(v.owner,v)));
                let document=crate::live::LiveDocument::scoped(&patch,view.owner,false);self.host_bridge.dispatch("view-adopt",&serde_json::to_string(&document).unwrap())?;
                if command=="view-update"{if let Some(frame)=self.runtime_frames.last_mut().filter(|f|f.owner==view.owner){frame.patch=patch;}self.gops.extend(view.gops.into_iter().map(|v|(v.owner,v)));cx.notify();return Ok(String::new());}
                self.runtime_frames.push(RuntimeFrame{owner:view.owner,name:format!("{}/{}",view.directory,view.name),patch,undo:vec![],redo:vec![]});self.edit_mode=false;self.drag=None;self.reset_selection();
            }
            "gop-feedback" => {
                self.gops=crate::gop::View::parse(argument)?.into_iter().map(|v|(v.owner,v)).collect();
            }
            "array-feedback" => {
                let (key, data): (String, Vec<f32>) =
                    serde_json::from_str(argument).map_err(|e| e.to_string())?;
                let id = key.parse::<u32>().map_err(|_| "Invalid array ID")?;
                if data.len()<=1_000_000&&data.iter().all(|v|v.is_finite())&&!matches!(self.drag,Some(Drag::RuntimeArray{..})){self.runtime_arrays.insert(id,data.clone());}
                if !self.pending_structure&&!matches!(self.drag,Some(Drag::RuntimeArray{..})){for view in &mut self.runtime_frames{if let Some((path,index))=view.patch.find_id(id){view.patch.at_mut(&path).data.insert(index,data.clone());}}}
                let Some((path, index)) = self.patch.find_id(id) else {
                    return Ok(String::new());
                };
                if self.patch.valid_path(&path)
                    && data.len() <= 1_000_000
                    && data.iter().all(|v| v.is_finite())
                    && !matches!(self.drag, Some(Drag::Array { .. }))
                    && !self.pending_structure
                {
                    let p = self.patch.at_mut(&path);
                    if p.nodes.get(index).is_some_and(|n| n.kind == "array") {
                        p.data.insert(index, data);
                    }
                }
            }
            "undo" | "redo" => {
                if let Some(view)=self.runtime_frames.last_mut(){let entry=if command=="undo"{view.undo.pop()}else{view.redo.pop()};if let Some(entry)=entry{let previous=History{patch:std::mem::replace(&mut view.patch,entry.patch),arrays:entry.arrays};if command=="undo"{view.redo.push(previous);}else{view.undo.push(previous);}self.pending_structure=true;self.restore_arrays=entry.arrays;self.dirty=true;self.reset_selection();}self.sync_live();cx.notify();return Ok(String::new());}
                let next = if command == "undo" {
                    self.undo.pop()
                } else {
                    self.redo.pop()
                };
                if let Some(entry) = next {
                    let previous = History {
                        patch: self.patch.clone(),
                        arrays: entry.arrays,
                    };
                    if command == "undo" {
                        self.redo.push(previous)
                    } else {
                        self.undo.push(previous)
                    }
                    self.patch = entry.patch;
                    if !self.patch.valid_path(&self.path) {
                        self.path.clear();
                    }
                    self.reset_selection();
                    self.dirty = true;
                    self.pending_structure = true;
                    self.restore_arrays = entry.arrays;
                }
            }
            "add" => {
                let n: Node = serde_json::from_str(argument).map_err(|e| e.to_string())?;
                if !["obj", "msg", "text", "floatatom", "symbolatom"].contains(&n.kind.as_str())
                    || !n.x.is_finite()
                    || !n.y.is_finite()
                    || n.text.contains([';', '\n', '\r'])
                {
                    return Err("Invalid object".into());
                }
                self.checkpoint();
                self.current_mut().nodes.push(n);
                let index = self.current().nodes.len() - 1;
                let text = self.current().nodes[index].text.clone();
                self.current_mut().set_object_text(index, &text)?;
                self.sync_live();
                cx.notify();
                return Ok((self.current().nodes.len() - 1).to_string());
            }
            "connect" => {
                let w: Wire = serde_json::from_str(argument).map_err(|e| e.to_string())?;
                let p = self.current();
                if w.from >= p.nodes.len()
                    || w.to >= p.nodes.len()
                    || w.outlet >= p.ports(w.from).1
                    || w.inlet >= p.ports(w.to).0
                {
                    return Err("Invalid object or port".into());
                }
                if !p.wires.contains(&w) {
                    self.checkpoint();
                    self.current_mut().wires.push(w);
                }
            }
            "disconnect" => {
                let index: usize = argument.parse().map_err(|_| "Expected connection index")?;
                if index >= self.current().wires.len() {
                    return Err("Missing connection".into());
                }
                self.checkpoint();
                self.current_mut().wires.remove(index);
            }
            _ => return Err(format!("Unknown editor command: {command}")),
        }
        self.sync_live();
        cx.notify();
        Ok(String::new())
    }
    pub fn host(&mut self, command: &str, cx: &mut Context<Self>) {
        if command=="stop"{self.cancel_scripts=true;cx.notify();}
        self.sync_live();
        if command=="start"&&!self.runtime_frames.is_empty(){if let Err(error)=self.host_bridge.dispatch("resume",""){self.logs.push(error);}cx.notify();return;}
        #[cfg(all(feature="native-host",not(any(target_family="wasm",target_os="android"))))]
        if self.host_bridge.native_files()&&matches!(command,"open"|"save"){
            self.native_file(command,cx);return;
        }
        self.patch.ensure_ids(&mut self.next_id);
        let source = if command == "start" {
            serde_json::to_string(&crate::live::LiveDocument::new(&self.patch, false, false))
                .unwrap()
        } else {
            self.runtime_frames.last().map(|v|&v.patch).unwrap_or(&self.patch).source()
        };
        if let Err(e) = self.host_bridge.dispatch(command, &source) {
            self.logs.push(e);
        } else if command == "start" {
            self.pending_structure = false;
            self.replace_document = false;
            self.restore_arrays = false;
        }
        cx.notify();
    }
    pub fn sync_live(&mut self) {
        if let Some(view)=self.runtime_frames.last_mut(){view.patch.ensure_ids(&mut self.next_id);if self.engine_started&&self.pending_structure{let doc=crate::live::LiveDocument::scoped(&view.patch,view.owner,self.restore_arrays);match self.host_bridge.dispatch("sync",&serde_json::to_string(&doc).unwrap()){Ok(())=>{self.pending_structure=false;self.restore_arrays=false;},Err(error)=>self.logs.push(error)}}return;}
        self.patch.ensure_ids(&mut self.next_id);
        if !self.engine_started || !self.pending_structure {
            return;
        }
        let document =
            crate::live::LiveDocument::new(&self.patch, self.restore_arrays, self.replace_document);
        match self.host_bridge.dispatch("sync", &serde_json::to_string(&document).unwrap()) {
            Ok(()) => {
                self.pending_structure = false;
                self.restore_arrays = false;
                self.replace_document = false;
            }
            Err(error) => self.logs.push(error),
        }
    }
    fn send(&mut self, index: usize, selector: &str, values: serde_json::Value) {
        self.sync_live();
        let data = serde_json::json!({"receiver":format!("__gpui_in_{}",self.current().ids[index]),"selector":selector,"values":values});
        if let Err(e) = self.host_bridge.dispatch("message", &data.to_string()) {
            self.logs.push(e);
        }
    }
    fn feedback_value(&mut self,key:String,value:f32){
        let bang=self.current().ids.iter().position(|id|id.to_string()==key).and_then(|i|self.current().nodes[i].widget()).is_some_and(|w|w.name=="bng")||self.gop_controls().iter().any(|(id,n)|id.to_string()==key&&n.widget().is_some_and(|w|w.name=="bng"));
        if bang&&value!=0.{self.bang_flashes.insert(key.clone(),web_time::Instant::now()+std::time::Duration::from_millis(120));}
        self.values.insert(key,value);
    }
    fn value(&self, index: usize) -> f32 {
        self.values
            .get(&self.current().ids[index].to_string())
            .copied()
            .unwrap_or_else(|| {
                self.current().nodes[index]
                    .widget()
                    .map(|w| w.initial)
                    .unwrap_or(0.)
            })
    }
    fn set_control(&mut self, index: usize, value: f32) {
        self.values
            .insert(self.current().ids[index].to_string(), value);
        // Pd saves the last GUI value in the object's creation arguments.
        let node = &mut self.current_mut().nodes[index];
        if let Some(widget) = node.widget() {
            let slot = match widget.name.as_str() {
                "tgl" => Some(13),
                "hsl" | "vsl" | "nbx" => Some(17),
                "hradio" | "vradio" => Some(15),
                _ => None,
            };
            if let Some(slot) = slot {
                let mut atoms = crate::model::atoms(&node.text);
                if atoms.len() > slot {
                    let stored = if widget.name == "hsl" || widget.name == "vsl" {
                        widget.fraction(value).clamp(0., 1.)
                            * 100.
                            * (if widget.name == "hsl" {
                                widget.width
                            } else {
                                widget.height
                            } - 1.)
                    } else {
                        value
                    };
                    atoms[slot] = stored.to_string();
                    node.text = atoms.join(" ");
                }
            }
        }
        self.send(index, "float", serde_json::json!([value]));
    }
    fn properties(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected else { return };
        let (path, index) = self.graph(index).unwrap_or((self.edit_path(), index));
        let node = self.edit_root().at(&path).nodes[index].clone();
        let atoms = crate::model::atoms(&node.text);
        let name = atoms.first().map(String::as_str).unwrap_or("");
        let specs: Vec<(&str, usize, bool)> = if node.kind == "array" {
            vec![("Name", 0, false), ("Size", 1, true)]
        } else {
            match name {
                "hsl" | "vsl" | "nbx" => vec![
                    (if name == "nbx" { "Digits" } else { "Width" }, 1, true),
                    ("Height", 2, true),
                    ("Minimum", 3, true),
                    ("Maximum", 4, true),
                    ("Logarithmic (0/1)", 5, true),
                    ("Send symbol", 7, false),
                    ("Receive symbol", 8, false),
                    ("Label", 9, false),
                    ("Background", 14, false),
                    ("Foreground", 15, false),
                ],
                "tgl" => vec![
                    ("Size", 1, true),
                    ("Send symbol", 3, false),
                    ("Receive symbol", 4, false),
                    ("Label", 5, false),
                    ("Nonzero value", 14, true),
                    ("Background", 10, false),
                    ("Foreground", 11, false),
                ],
                "bng" => vec![
                    ("Size", 1, true),
                    ("Hold time (ms)", 2, true),
                    ("Send symbol", 5, false),
                    ("Receive symbol", 6, false),
                    ("Label", 7, false),
                    ("Background", 12, false),
                    ("Foreground", 13, false),
                ],
                "hradio" | "vradio" => vec![
                    ("Cell size", 1, true),
                    ("Cells", 4, true),
                    ("Send symbol", 5, false),
                    ("Receive symbol", 6, false),
                    ("Label", 7, false),
                    ("Background", 12, false),
                    ("Foreground", 13, false),
                ],
                "cnv" => vec![
                    ("Width", 2, true),
                    ("Height", 3, true),
                    ("Send symbol", 4, false),
                    ("Receive symbol", 5, false),
                    ("Label", 6, false),
                    ("Background", 11, false),
                ],
                "vu" => vec![
                    ("Width", 1, true),
                    ("Height", 2, true),
                    ("Receive symbol", 3, false),
                    ("Label", 4, false),
                    ("Background", 9, false),
                ],
                _ => {
                    self.logs
                        .push("Select a GUI widget or array to edit its properties.".into());
                    cx.notify();
                    return;
                }
            }
        };
        let fields = specs
            .into_iter()
            .filter(|(_, slot, _)| *slot < atoms.len())
            .map(|(label, slot, numeric)| {
                let input =
                    cx.new(|cx| InputState::new(window, cx).default_value(atoms[slot].clone()));
                (label.to_owned(), slot, numeric, input)
            })
            .collect::<Vec<_>>();
        let editor = cx.entity();
        let title = if node.kind == "array" {
            "Array properties"
        } else {
            "GUI properties"
        };
        let is_array = node.kind == "array";
        window.open_dialog(cx, move |dialog, _, _| {
            let fields = fields.clone();
            let path = path.clone();
            let editor = editor.clone();
            let atoms = atoms.clone();
            dialog
                .title(title)
                .w(px(430.))
                .child(
                    div()
                        .id("property-fields")
                        .v_flex()
                        .gap_2()
                        .max_h(px(390.))
                        .overflow_y_scroll()
                        .children(fields.iter().map(|(label, _, _, input)| {
                            div()
                                .h_flex()
                                .gap_2()
                                .items_center()
                                .child(div().w(px(150.)).child(label.clone()))
                                .child(Input::new(input).flex_1())
                        })),
                )
                .footer(
                    div()
                        .h_flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("cancel-properties")
                                .label("Cancel")
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(Button::new("apply-properties").label("Apply").on_click(
                            move |_, window, cx| {
                                let mut updated = atoms.clone();
                                for (label, slot, numeric, input) in &fields {
                                    let value = input.read(cx).value().to_string();
                                    if value.chars().any(|c| c.is_whitespace() || c == ';')
                                        || (*numeric
                                            && value
                                                .parse::<f32>()
                                                .ok()
                                                .is_none_or(|v| !v.is_finite()))
                                    {
                                        window.push_notification(format!("Invalid {label}"), cx);
                                        return;
                                    }
                                    updated[*slot] = if value.is_empty() {
                                        "empty".into()
                                    } else {
                                        value
                                    };
                                }
                                if is_array
                                    && updated[1]
                                        .parse::<usize>()
                                        .ok()
                                        .is_none_or(|n| n == 0 || n > 1_000_000)
                                {
                                    window.push_notification(
                                        "Array size must be between 1 and 1,000,000",
                                        cx,
                                    );
                                    return;
                                }
                                editor.update(cx, |e, cx| {
                                    if e.edit_root().valid_path(&path) {
                                        e.checkpoint();
                                        if is_array {
                                            e.array_checkpoint();
                                        }
                                        let p = if let Some(view)=e.runtime_frames.last_mut(){view.patch.at_mut(&path)}else{e.patch.at_mut(&path)};
                                        if index < p.nodes.len() {
                                            p.nodes[index].text = updated.join(" ");
                                            if is_array {
                                                p.data
                                                    .entry(index)
                                                    .or_default()
                                                    .resize(updated[1].parse().unwrap(), 0.);
                                            }
                                        }
                                        if e.path == path && e.selected == Some(index) {
                                            e.object_input.update(cx, |input, cx| {
                                                input.set_value(updated.join(" "), window, cx)
                                            });
                                        }
                                        e.values.clear();
                                        e.sync_live();cx.notify();
                                    }
                                });
                                window.close_dialog(cx);
                            },
                        )),
                )
        });
    }
    fn local(&self, p: Point<Pixels>) -> (f32, f32) {
        let d = p - self.bounds.get().origin;
        (f32::from(d.x) / self.zoom, f32::from(d.y) / self.zoom)
    }
    fn graph(&self, index: usize) -> Option<(Vec<usize>, usize)> {
        if self.current().nodes[index].kind == "array" {
            return Some((self.edit_path(), index));
        }
        let child = self.current().children.get(&index)?;
        child.graph_size()?;
        let array = child.nodes.iter().position(|n| n.kind == "array")?;
        let mut path = self.edit_path();
        path.push(index);
        Some((path, array))
    }
    fn draw_sample(
        &mut self,
        path: &[usize],
        index: usize,
        frame: (f32, f32, f32, f32),
        x: f32,
        y: f32,
        last: Option<usize>,
    ) -> usize {
        let p = if let Some(view)=self.runtime_frames.last_mut(){view.patch.at_mut(path)}else{self.patch.at_mut(path)};
        let data = p.data.get_mut(&index).expect("Array has data");
        if data.is_empty() {
            return 0;
        }
        let at =
            (((x - frame.0) / frame.2).clamp(0., 1.) * (data.len() - 1) as f32).round() as usize;
        let (high, low) = array_range(p.extra.as_slice());
        let value = high + (low - high) * ((y - frame.1) / frame.3).clamp(0., 1.);
        let from = last.unwrap_or(at);
        let old = data[from];
        let distance = at.abs_diff(from);
        for step in 0..=distance {
            let i = if at >= from { from + step } else { from - step };
            let v = if distance == 0 {
                value
            } else {
                old + (value - old) * step as f32 / distance as f32
            };
            data[i] = v;
            let message = serde_json::json!({"receiver":format!("__gpui_array_{}",p.ids[index]),"selector":"list","values":[i,v]});
            let _ = self.host_bridge.dispatch("message", &message.to_string());
        }
        self.dirty = true;
        at
    }
    fn gop_controls(&self)->Vec<(u32,Node)> {
        let p=self.current();let mut result=Vec::new();
        for (i,id) in p.ids.iter().enumerate(){if let Some(view)=self.gops.get(id).filter(|view|view.graph){
            for control in &view.controls {if let Some(mut node)=control.node.clone(){node.x+=p.nodes[i].x;node.y+=p.nodes[i].y;result.push((control.id,node));}}
        }}result
    }
    fn send_gop(&mut self,id:u32,selector:&str,values:serde_json::Value){
        let argument=serde_json::json!({"receiver":format!("__gpui_in_{id}"),"selector":selector,"values":values});
        if let Err(error)=self.host_bridge.dispatch("message",&argument.to_string()){self.logs.push(error);}
    }
    fn runtime_array_frames(&self)->Vec<(u32,(f32,f32,f32,f32),[f32;2])>{
        let mut result=vec![];let patch=self.current();
        for(i,id)in patch.ids.iter().enumerate(){if let Some(view)=self.gops.get(id).filter(|v|v.graph){for control in &view.controls{if control.flags&2!=0{result.push((control.id,(patch.nodes[i].x+control.x,patch.nodes[i].y+control.y,control.width.max(1.),control.height.max(1.)),control.range));}}}}
        if !self.runtime_frames.is_empty(){for(i,node)in patch.nodes.iter().enumerate().filter(|(_,n)|n.kind=="array"){let control=self.runtime_nodes.get(&patch.ids[i]);result.push((patch.ids[i],(node.x,node.y,control.map(|c|c.width).filter(|v|*v>0.).unwrap_or(260.),control.map(|c|c.height).filter(|v|*v>0.).unwrap_or(140.)),control.map(|c|c.range).unwrap_or([1.,-1.])));}}
        result
    }
    fn draw_runtime_array(&mut self,id:u32,frame:(f32,f32,f32,f32),range:[f32;2],x:f32,y:f32,last:Option<usize>)->usize{
        if self.edit_root().find_id(id).is_some(){self.dirty=true;}
        let Some(data)=self.runtime_arrays.get_mut(&id).filter(|d|!d.is_empty())else{return 0;};
        let at=(((x-frame.0)/frame.2).clamp(0.,1.)*(data.len()-1)as f32).round()as usize;
        let value=range[0]+(range[1]-range[0])*((y-frame.1)/frame.3).clamp(0.,1.);let from=last.unwrap_or(at).min(data.len()-1);let old=data[from];let distance=at.abs_diff(from);
        for step in 0..=distance{let index=if at>=from{from+step}else{from-step};let value=if distance==0{value}else{old+(value-old)*step as f32/distance as f32};data[index]=value;let message=serde_json::json!({"receiver":format!("__gpui_array_{id}"),"selector":"list","values":[index,value]});let _=self.host_bridge.dispatch("message",&message.to_string());}at
    }
    fn gop_press(&mut self,x:f32,y:f32,position:Point<Pixels>)->bool {
        for(id,frame,range)in self.runtime_array_frames().into_iter().rev(){if x>=frame.0&&y>=frame.1&&x<=frame.0+frame.2&&y<=frame.1+frame.3&&self.runtime_arrays.get(&id).is_some_and(|d|!d.is_empty()){
            if self.edit_root().find_id(id).is_some(){let pending=self.pending_structure;self.checkpoint();self.array_checkpoint();self.pending_structure=pending;}
            let last=self.draw_runtime_array(id,frame,range,x,y,None);self.drag=Some(Drag::RuntimeArray{id,frame,range,last});return true;
        }}
        for (id,node) in self.gop_controls().into_iter().rev(){
            if id==0||x<node.x||y<node.y||x>node.x+node.width()||y>node.y+node.height(){continue;}
            let widget=node.widget();let value=self.values.get(&id.to_string()).copied().unwrap_or_else(||widget.as_ref().map(|w|w.initial).unwrap_or(0.));
            let next=if let Some(w)=&widget {match w.name.as_str(){
                "bng"=>{let r=w.width/2.;if ((x-node.x-r).powi(2)+(y-node.y-r).powi(2))>r*r{continue;}self.values.insert(id.to_string(),1.);self.send_gop(id,"bang",serde_json::json!([]));return true;},
                "tgl"=>if value==0.{if w.high==0.{1.}else{w.high}}else{0.},
                "hsl"|"vsl"=>{self.drag=Some(Drag::Gop{id,node:node.clone(),start:position,value});w.slider_value(if w.name=="hsl"{(x-node.x)/w.width}else{1.-(y-node.y)/w.height})},
                "hradio"|"vradio"=>{let t=if w.name=="hradio"{(x-node.x)/w.width}else{(y-node.y)/w.height};(t*w.count as f32).floor().clamp(0.,w.high)},
                "nbx"=>{self.drag=Some(Drag::Gop{id,node:node.clone(),start:position,value});return true;},
                _=>continue,
            }}else if node.kind=="floatatom" {self.drag=Some(Drag::Gop{id,node:node.clone(),start:position,value});return true;}else{continue;};
            self.values.insert(id.to_string(),next);self.send_gop(id,"float",serde_json::json!([next]));return true;
        }false
    }
    fn open_text_buffer(&mut self,name:&str,window:&mut Window,cx:&mut Context<Self>){
        let Some(source)=crate::patch_script::read(&self.patch,name) else {self.logs.push(format!("No embedded text buffer {name}"));cx.notify();return;};
        let name=name.to_string();let owner=cx.entity();
        let input=cx.new(|cx|gpui_kit::component::input::TextareaState::new(window,cx).rows(16).default_value(source));
        let width=(f32::from(window.viewport_size().width)-32.).clamp(200.,900.);
        let height=(f32::from(window.viewport_size().height)-210.).clamp(100.,500.);
        window.open_dialog(cx,move|dialog,_,_|{
            let editor=owner.clone();let field=input.clone();let buffer=name.clone();
            let key_editor=owner.clone();let key_field=input.clone();let key_buffer=name.clone();
            dialog.title(format!("text: {name}")).w(px(width))
                .child(div().v_flex().gap_2().on_key_down(move|event:&KeyDownEvent,_,cx|{
                    if event.keystroke.key=="s"&&(event.keystroke.modifiers.control||event.keystroke.modifiers.platform){
                        let source=key_field.read(cx).value().to_string();let _=key_editor.update(cx,|editor,cx|editor.command("save-patch-script",&serde_json::json!({"name":key_buffer,"source":source}).to_string(),cx));cx.stop_propagation();
                    }
                }).child("Save text / Ctrl+S updates this buffer. Save .pd keeps it in the document.")
                .child(gpui_kit::component::input::Textarea::new(&input).w_full().h(px(height))))
                .footer(div().h_flex().gap_2()
                    .child(Button::new("save-text-buffer").label("Save text").on_click(move|_,_,cx|{let source=field.read(cx).value().to_string();let _=editor.update(cx,|editor,cx|editor.command("save-patch-script",&serde_json::json!({"name":buffer,"source":source}).to_string(),cx));}))
                    .child(Button::new("close-text-buffer").label("Close").on_click(|_,window,cx|window.close_dialog(cx))))
        });
    }
    fn mouse_down(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        let (x, y) = self.local(ev.position);
        let click_count=ev.click_count;
        #[cfg(target_os="android")]
        let click_count={let now=std::time::Instant::now();let double=self.last_tap.is_some_and(|(time,p)|now.duration_since(time).as_millis()<400&&(x-p.0).hypot(y-p.1)<12./self.zoom);self.last_tap=if double{None}else{Some((now,(x,y)))};if double{2}else{click_count}};
        self.pointer = (x, y);
        self.selected_wire = None;
        let running = !self.edit_mode || ev.modifiers.control || ev.modifiers.platform;
        if click_count==2{
            if let Some(i)=self.current().nodes.iter().enumerate().rev().find_map(|(i,node)|{
                let id=self.current().ids[i];let view=self.gops.get(&id);
                let (w,h)=view.filter(|v|v.graph).map(|v|(v.width,v.height)).unwrap_or((node.width(),node.height()));
                (x>=node.x&&y>=node.y&&x<=node.x+w&&y<=node.y+h&&(view.is_some_and(|v|v.abstraction)||!self.runtime_frames.is_empty()&&node.kind=="restore")).then_some(i)
            }){let id=self.current().ids[i];if let Err(error)=self.host_bridge.dispatch("view",&id.to_string()){self.logs.push(error);}cx.notify();return;}
        }
        if running&&self.gop_press(x,y,ev.position){cx.stop_propagation();cx.notify();return;}
        let graph_hit=self.current().ids.iter().enumerate().rev().find_map(|(i,id)|{
            let view=self.gops.get(id).filter(|view|view.graph)?;let n=&self.current().nodes[i];
            (x>=n.x&&x<=n.x+view.width&&y>=n.y&&y<=n.y+view.height).then_some(i)
        });
        let hit = self.current().hit_test(x, y, running).into_iter().chain(graph_hit).max();
        if let Some(i) = hit {
            let n = self.current().nodes[i].clone();
            if running||click_count==2 {
                let args=crate::model::atoms(&n.text);
                if args.len()==4&&args[0]=="text"&&args[1]=="define"&&args[2]=="-k" {
                    self.open_text_buffer(&args[3],window,cx);return;
                }
                if args.first().is_some_and(|name|name=="js") {if let Some(name)=args.get(1){self.open_text_buffer(name,window,cx);}return;}
                if n.text=="loadbang" {self.send(i,"loadbang",serde_json::json!([0]));cx.notify();return;}
            }
            let (w, h) = self.current().dimensions(i);
            let (ins, outs) = self.current().ports(i);
            if click_count == 2 && self.current().children.contains_key(&i) {
                self.path.push(i);
                self.reset_selection();
                cx.notify();
                return;
            }
            if !running && ev.modifiers.shift {
                if !self.selection.insert(i) {
                    self.selection.remove(&i);
                }
                self.selected = self.selection.last().copied();
                cx.notify();
                return;
            }
            if !self.selection.contains(&i) {
                self.selection = BTreeSet::from([i]);
            }
            self.selected = Some(i);
            let value = if running && n.actionable() {
                self.value(i).to_string()
            } else {
                n.text.clone()
            };
            self.object_input
                .update(cx, |v, cx| v.set_value(value, window, cx));
            if !running {
                if (y - n.y).abs() < 6. && ins > 0 {
                    if let Some((from, outlet)) = self.pending_wire.take() {
                        let inlet = nearest_port(x - n.x, w, ins);
                        let wire = Wire {
                            from,
                            outlet,
                            to: i,
                            inlet,
                        };
                        if !self.current().wires.contains(&wire) {
                            self.checkpoint();
                            self.current_mut().wires.push(wire);
                        }
                        cx.notify();
                        return;
                    }
                }
                if (y - n.y - h).abs() < 6. && outs > 0 {
                    self.pending_wire = Some((i, nearest_port(x - n.x, w, outs)));
                    cx.notify();
                    return;
                }
                self.drag = Some(Drag::Object {
                    positions: self
                        .selection
                        .iter()
                        .map(|&i| {
                            let n = &self.current().nodes[i];
                            (i, n.x, n.y)
                        })
                        .collect(),
                    start: ev.position,
                    moved: false,
                });
                if click_count == 2 {
                    self.object_input
                        .read(cx)
                        .focus_handle(cx)
                        .focus(window, cx);
                }
            } else if let Some((path, array)) = self.graph(i) {
                let pending = self.pending_structure;
                self.checkpoint();
                self.array_checkpoint();
                self.pending_structure = pending;
                let frame = (n.x, n.y, w, h);
                let last = self.draw_sample(&path, array, frame, x, y, None);
                self.drag = Some(Drag::Array {
                    path,
                    index: array,
                    frame,
                    last,
                });
            } else if let Some(widget) = n.widget() {
                match widget.name.as_str() {
                    "bng" => {
                        self.values.insert(self.current().ids[i].to_string(), 1.);
                        self.send(i, "bang", serde_json::json!([]));
                    }
                    "tgl" => self.set_control(
                        i,
                        if self.value(i) == 0. {
                            if widget.high == 0. { 1. } else { widget.high }
                        } else {
                            0.
                        },
                    ),
                    "hsl" | "vsl" => {
                        let t = if widget.name == "hsl" {
                            (x - n.x) / w
                        } else {
                            1. - (y - n.y) / h
                        };
                        self.set_control(i, widget.slider_value(t));
                        self.drag = Some(Drag::Control {
                            index: i,
                            start: ev.position,
                            value: self.value(i),
                        });
                    }
                    "hradio" | "vradio" => {
                        let t = if widget.name == "hradio" {
                            (x - n.x) / w
                        } else {
                            (y - n.y) / h
                        };
                        self.set_control(
                            i,
                            (t * widget.count as f32).floor().clamp(0., widget.high),
                        );
                    }
                    "nbx" => {
                        self.drag = Some(Drag::Control {
                            index: i,
                            start: ev.position,
                            value: self.value(i),
                        })
                    }
                    _ => {}
                }
            } else if n.kind == "msg" {
                self.send(i, "bang", serde_json::json!([]));
            } else if n.kind == "floatatom" {
                self.drag = Some(Drag::Control {
                    index: i,
                    start: ev.position,
                    value: self.value(i),
                });
            }
        } else {
            self.selected = None;
            if !ev.modifiers.shift {
                self.selection.clear();
            }
            if !running {
                for (i, w) in self.current().wires.iter().enumerate() {
                    let (a, b) = wire_points(self.current(), w);
                    if line_distance((x, y), a, b) < 5. {
                        self.selected_wire = Some(i);
                        break;
                    }
                }
                if self.selected_wire.is_none() {
                    self.drag = Some(Drag::Marquee {
                        start: (x, y),
                        current: (x, y),
                        base: self.selection.clone(),
                    });
                }
            }
        }
        cx.notify();
    }
    fn mouse_move(&mut self, ev: &MouseMoveEvent, cx: &mut Context<Self>) {
        self.pointer = self.local(ev.position);
        let Some(drag) = self.drag.take() else { return };
        let (x, y) = self.local(ev.position);
        self.drag = match drag {
            Drag::Marquee { start, base, .. } => {
                self.selection = base
                    .union(&self.current().in_rectangle(start, (x, y)))
                    .copied()
                    .collect();
                self.selected = self.selection.last().copied();
                Some(Drag::Marquee {
                    start,
                    current: (x, y),
                    base,
                })
            }
            Drag::Object {
                positions,
                start,
                mut moved,
            } => {
                let delta = ev.position - start;
                if delta.x.abs() + delta.y.abs() > px(2.) {
                    if !moved {
                        self.checkpoint();
                        moved = true;
                    }
                    let min_x = positions
                        .iter()
                        .map(|(_, x, _)| *x)
                        .fold(f32::INFINITY, f32::min);
                    let min_y = positions
                        .iter()
                        .map(|(_, _, y)| *y)
                        .fold(f32::INFINITY, f32::min);
                    let dx = (f32::from(delta.x) / self.zoom).max(-min_x);
                    let dy = (f32::from(delta.y) / self.zoom).max(-min_y);
                    for &(i, x, y) in &positions {
                        let n = &mut self.current_mut().nodes[i];
                        n.x = x + dx;
                        n.y = y + dy;
                    }
                    self.pending_structure = true;
                }
                Some(Drag::Object {
                    positions,
                    start,
                    moved,
                })
            }
            Drag::RuntimeArray{id,frame,range,last}=>{let last=self.draw_runtime_array(id,frame,range,x,y,Some(last));Some(Drag::RuntimeArray{id,frame,range,last})}
            Drag::Gop{id,node,start,value}=>{
                let next=if let Some(w)=node.widget(){if w.name=="hsl"||w.name=="vsl"{w.slider_value(if w.name=="hsl"{(x-node.x)/w.width}else{1.-(y-node.y)/w.height})}else{(value-f32::from((ev.position-start).y)).clamp(w.low.min(w.high),w.low.max(w.high))}}else{value-f32::from((ev.position-start).y)};
                self.values.insert(id.to_string(),next);self.send_gop(id,"float",serde_json::json!([next]));Some(Drag::Gop{id,node,start,value})
            }
            Drag::Control {
                index,
                start,
                value,
            } => {
                let n = self.current().nodes[index].clone();
                let v = if let Some(w) = n.widget() {
                    if w.name == "hsl" || w.name == "vsl" {
                        w.slider_value(if w.name == "hsl" {
                            (x - n.x) / w.width
                        } else {
                            1. - (y - n.y) / w.height
                        })
                    } else {
                        (value - f32::from((ev.position - start).y))
                            .clamp(w.low.min(w.high), w.low.max(w.high))
                    }
                } else {
                    value - f32::from((ev.position - start).y)
                };
                self.set_control(index, v);
                Some(Drag::Control {
                    index,
                    start,
                    value,
                })
            }
            Drag::Array {
                path,
                index,
                frame,
                last,
            } => {
                let last = self.draw_sample(&path, index, frame, x, y, Some(last));
                Some(Drag::Array {
                    path,
                    index,
                    frame,
                    last,
                })
            }
        };
        cx.notify();
    }
}
impl EventEmitter<PanelEvent> for Editor {}
impl Focusable for Editor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl BasePanel for Editor {
    fn panel_name(&self) -> &'static str {
        "PdCanvas"
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
}
impl Panel for Editor {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        format!(
            "{}{}",
            self.document_name,
            if self.dirty { " *" } else { "" }
        )
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.current().clone();
        let paint_patch = p.clone();
        let paint_values = self.values.clone();
        let mut capture_rects:Vec<(f32,f32,f32,f32)>=self.runtime_array_frames().into_iter().map(|(_,frame,_)|frame).collect();
        if self.edit_mode{for(i,node)in self.current().nodes.iter().enumerate(){let(w,h)=self.current().dimensions(i);capture_rects.push((node.x-6.,node.y-6.,w+12.,h+12.));}}
        for (_,node)in self.gop_controls().into_iter().chain(self.current().nodes.iter().cloned().map(|n|(0,n))){if node.kind=="floatatom"||node.widget().is_some_and(|w|matches!(w.name.as_str(),"hsl"|"vsl"|"nbx")){capture_rects.push((node.x,node.y,node.width(),node.height()));}}
        let paint_runtime_nodes=self.runtime_nodes.clone();
        let paint_arrays=self.runtime_arrays.clone();
        let paint_gops=self.gops.clone();
        let label_gops=self.gops.clone();
        let gop_controls=self.gop_controls();
        let bounds = self.bounds.clone();
        let selected = self.selection.clone();
        let paint_selected = selected.clone();
        let marquee = match &self.drag {
            Some(Drag::Marquee { start, current, .. }) => Some((*start, *current)),
            _ => None,
        };
        let selected_wire = self.selected_wire;
        let edit = self.edit_mode;
        let zoom = self.zoom;
        let mut breadcrumb = self.document_name.clone();
        let mut c = &self.patch;
        for i in &self.path {
            breadcrumb.push_str(" / ");
            breadcrumb.push_str(&c.nodes[*i].text);
            c = &c.children[i];
        }
        for frame in &self.runtime_frames{breadcrumb.push_str(" / ");breadcrumb.push_str(&frame.name);}
        let content_width = p
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| n.x + p.dimensions(i).0 + 80.)
            .fold(1000., f32::max);
        let content_height = p
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| n.y + p.dimensions(i).1 + 80.)
            .fold(650., f32::max);
        div().v_flex().size_full().min_w_0().min_h_0().overflow_hidden()
        .child(div().id("canvas-toolbar").h_flex().overflow_x_scroll().flex_shrink_0().items_center().gap_2().p_2().border_b_1().border_color(cx.theme().border)
            .child(Button::new("parent").label("Parent").small().disabled(self.path.is_empty()&&self.runtime_frames.is_empty()).on_click(cx.listener(|e,_,_,cx|{e.parent_view();cx.notify();})))
            .child(Button::new("edit-mode").label(if edit{"Edit mode"}else{"Run mode"}).small().on_click(cx.listener(|e,_,_,cx|{e.edit_mode=!e.edit_mode;e.pending_wire=None;e.drag=None;cx.notify();})))
            .child(div().on_key_down(cx.listener(|e,ev:&KeyDownEvent,w,cx|{if ev.keystroke.key=="enter"{e.commit_text(cx);e.focus.focus(w,cx);cx.stop_propagation();}else if ev.keystroke.key=="escape"{e.focus.focus(w,cx);cx.stop_propagation();}})).child(Input::new(&self.object_input).w(px(230.))))
            .child(Button::new("set-text").label(if edit{"Set text"}else{"Set value"}).small().disabled(self.selection.len()!=1).on_click(cx.listener(|e,_,_,cx|e.commit_text(cx))))
            .child(Button::new("properties").label("Properties").small().disabled(self.selection.len()!=1).on_click(cx.listener(|e,_,window,cx|e.properties(window,cx)))))
        .child(div().h_flex().items_center().gap_2().px_2().py_1().flex_shrink_0()
            .children([("copy","Copy"),("cut","Cut"),("paste","Paste"),("duplicate","Duplicate"),("select-all","Select all")].into_iter().map(|(id,label)|{
                Button::new(id).label(label).small().disabled(!edit||(!matches!(id,"paste"|"select-all")&&self.selection.is_empty())).on_click(cx.listener(move|e,_,window,cx|{
                    if id=="paste"{e.paste_clipboard(cx);}else if let Ok(source)=e.command(id,"",cx){if matches!(id,"copy"|"cut")&&!source.is_empty(){cx.write_to_clipboard(ClipboardItem::new_string(source));}}
                    e.focus.focus(window,cx);
                }))
            }))
            .child(div().text_xs().child(format!("{} selected | {:.0}%",self.selection.len(),zoom*100.))))
        .when(self.show_find,|d|d.child(div().h_flex().gap_2().px_2().py_1()
            .on_key_down(cx.listener(|e,ev:&KeyDownEvent,w,cx|{if ev.keystroke.key=="enter"{e.find_next(w,cx);cx.stop_propagation();}else if ev.keystroke.key=="escape"{e.show_find=false;e.focus.focus(w,cx);cx.stop_propagation();cx.notify();}}))
            .child(Input::new(&self.find_input).w(px(230.)))
            .child(Button::new("find-next").label("Find next | Ctrl+G").small().on_click(cx.listener(|e,_,w,cx|e.find_next(w,cx))))))
        .child(div().flex_shrink_0().px_2().py_1().text_xs().child(breadcrumb))
        .when_some(self.sample_info.clone(),|d,info|d.child(div().px_2().py_1().text_xs().child(info)))
        .child(div().id(SharedString::from(format!("pd-scroll-{:?}",self.path))).flex_1().min_h_0().min_w_0().bg(rgb(0xffffff)).overflow_scroll().child(div().id("pd-canvas").relative().w(px(content_width*zoom)).h(px(content_height*zoom)).min_w_full().min_h_full().flex_shrink_0().overflow_hidden().bg(rgb(0xffffff)).text_color(rgb(0x000000))
            .track_focus(&self.focus).key_context("PdCanvas")
            .on_mouse_down(MouseButton::Left,cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(|e,ev:&MouseMoveEvent,_,cx|e.mouse_move(ev,cx)))
            .on_mouse_up(MouseButton::Left,cx.listener(|e,_,_,cx|{e.drag=None;let bangs=e.current().nodes.iter().enumerate().filter(|(_,n)|n.widget().is_some_and(|w|w.name=="bng")).map(|(i,_)|i).collect::<Vec<_>>();for i in bangs{e.values.insert(e.current().ids[i].to_string(),0.);}for(id,n)in e.gop_controls(){if n.widget().is_some_and(|w|w.name=="bng"){e.values.insert(id.to_string(),0.);}}cx.notify();}))
            .on_mouse_up_out(MouseButton::Left,cx.listener(|e,_,_,cx|{e.drag=None;cx.notify();}))
            .on_key_down(cx.listener(Self::key_down))
            .child(canvas(move |b,_,_|{bounds.set(b);*crate::CONTROL_REGIONS.lock().unwrap()=capture_rects.iter().map(|r|[f32::from(b.origin.x)+r.0*zoom,f32::from(b.origin.y)+r.1*zoom,r.2*zoom,r.3*zoom]).collect();},move|b,_,window,_|{let origin=CanvasSpace{origin:b.origin,zoom};
                if let Some((a,c))=marquee {let(x,y)=(a.0.min(c.0),a.1.min(c.1));let(w,h)=((a.0-c.0).abs(),(a.1-c.1).abs());for(p,q)in [((x,y),(x+w,y)),((x+w,y),(x+w,y+h)),((x+w,y+h),(x,y+h)),((x,y+h),(x,y))]{line(window,origin,p,q,1.,0x0000ff);}}
                for(i,w)in paint_patch.wires.iter().enumerate(){let(a,c)=wire_points(&paint_patch,w);let signal=paint_patch.signal_outlet(w.from,w.outlet);line(window,origin,a,c,if signal{2.}else{1.},if selected_wire==Some(i){0x0000ff}else{0});}
                for(i,n)in paint_patch.nodes.iter().enumerate(){let(w,h)=paint_patch.dimensions(i);let value=paint_values.get(&paint_patch.ids[i].to_string()).copied().unwrap_or_else(||n.widget().map(|w|w.initial).unwrap_or(0.));
                    let color=if paint_selected.contains(&i){0x0000ff}else{0};
                    if let Some(view)=paint_gops.get(&paint_patch.ids[i]).filter(|view|view.graph){
                        rect(window,origin,n.x,n.y,view.width,view.height,0xffffff,color);
                        for control in &view.controls {if let Some(mut child)=control.node.clone(){
                            child.x+=n.x;child.y+=n.y;
                            let value=paint_values.get(&control.id.to_string()).copied().unwrap_or_else(||child.widget().map(|w|w.initial).unwrap_or(0.));
                            if control.flags&2!=0{paint_array(window,origin,paint_arrays.get(&control.id).map(Vec::as_slice).unwrap_or(&[]),(control.range[0],control.range[1]),child.x,child.y,control.width,control.height,color);}
                            else if let Some(widget)=child.widget(){paint_widget(window,origin,&child,&widget,value,paint_values.get(&format!("{}_peak",control.id)).copied().unwrap_or(-100.),color);}
                            else if child.kind=="floatatom"||child.kind=="symbolatom"{rect(window,origin,child.x,child.y,child.width(),child.height(),0xffffff,color);}
                        }}continue;
                    }

                    if let Some(child)=paint_patch.children.get(&i).filter(|p|p.graph_size().is_some()){paint_graph(window,origin,child,n.x,n.y,w,h,color);}
                    else if n.kind=="array" {let control=paint_runtime_nodes.get(&paint_patch.ids[i]);paint_array(window,origin,paint_arrays.get(&paint_patch.ids[i]).or_else(||paint_patch.data.get(&i)).map(Vec::as_slice).unwrap_or(&[]),control.map(|c|(c.range[0],c.range[1])).unwrap_or_else(||array_range(&paint_patch.extra)),n.x,n.y,control.map(|c|c.width).filter(|v|*v>0.).unwrap_or(w),control.map(|c|c.height).filter(|v|*v>0.).unwrap_or(h),color);}
                    else if let Some(widget)=n.widget(){paint_widget(window,origin,n,&widget,value,paint_values.get(&format!("{}_peak",paint_patch.ids[i])).copied().unwrap_or(-101.),color);}
                    else if n.kind!="text" {let points=if n.kind=="msg"{vec![(0.,0.),(w,0.),(w-5.,h/2.),(w,h),(0.,h),(0.,0.)]}else if n.kind=="floatatom"||n.kind=="symbolatom"{vec![(0.,0.),(w-5.,0.),(w,5.),(w,h),(0.,h),(0.,0.)]}else{vec![(0.,0.),(w,0.),(w,h),(0.,h),(0.,0.)]};for pair in points.windows(2){line(window,origin,(n.x+pair[0].0,n.y+pair[0].1),(n.x+pair[1].0,n.y+pair[1].1),1.,color);}}
                    let(ins,outs)=paint_patch.ports(i);if n.kind!="text"{for j in 0..ins{rect(window,origin,n.x+port_x(w,j,ins)-3.,n.y-1.,7.,3.,0xffffff,color);}for j in 0..outs{rect(window,origin,n.x+port_x(w,j,outs)-3.,n.y+h-2.,7.,3.,if paint_patch.signal_outlet(i,j){0}else{0xffffff},color);}}
                }
            }).absolute().size_full())
            .children(p.nodes.iter().enumerate().filter(|(_,n)|n.kind!="declare").flat_map(|(i,n)|{
                let mut labels:Vec<AnyElement>=vec![];if let Some(view)=label_gops.get(&p.ids[i]).filter(|view|view.graph){if !view.hide_text{labels.push(div().absolute().whitespace_nowrap().left(px(n.x*zoom)).top(px((n.y-16.)*zoom)).font_family("JetBrains Mono").text_size(px(12.*zoom)).text_color(rgb(0)).child(n.text.clone()).into_any_element());}return labels;}let value=self.value(i);let widget=n.widget();
                if n.kind=="text"||matches!(n.kind.as_str(),"obj"|"msg")&&widget.is_none(){for (line,text) in p.comment_lines(i).into_iter().enumerate(){labels.push(div().absolute().whitespace_nowrap().left(px((n.x+if n.kind=="text"{2.}else{4.})*zoom)).top(px((n.y+if n.kind=="text"{0.}else{2.}+line as f32*15.)*zoom)).line_height(relative(1.)).font_family("JetBrains Mono").text_size(px(12.*zoom)).text_color(rgb(if selected.contains(&i){0x0000ff}else{0})).child(text).into_any_element());}return labels;}
                let content=if let Some(w)=&widget{if w.name=="nbx"{format!("{value:.3}")}else{String::new()}}else if p.children.get(&i).and_then(Patch::graph_size).is_some(){p.children[&i].nodes.iter().find(|n|n.kind=="array").map(|n|n.text.split_whitespace().next().unwrap_or("").to_owned()).unwrap_or_default()}else if n.kind=="array"{n.text.split_whitespace().next().unwrap_or("").into()}else if n.kind=="floatatom"{format!("{value:.3}")}else if n.kind=="symbolatom"{"symbol".into()}else{n.text.clone()};
                if !content.is_empty(){let graph=n.kind=="array"||p.children.get(&i).and_then(Patch::graph_size).is_some();labels.push(div().absolute().whitespace_nowrap().left(px((n.x+4.)*zoom)).top(px((n.y+if graph{-20.}else{2.})*zoom)).font_family("JetBrains Mono").text_size(px(12.*zoom)).text_color(rgb(if selected.contains(&i){0x0000ff}else{0})).child(content).into_any_element());}
                if let Some(w)=&widget{if w.name=="vu" && w.draw_scale {
                    for &(step,text) in crate::vu::SCALE {
                        labels.push(div().absolute().whitespace_nowrap().left(px((n.x+w.width+5.)*zoom)).top(px((n.y+w.height-step as f32*w.height/40.-5.)*zoom)).font_family("JetBrains Mono").text_size(px(9.*zoom)).text_color(rgb(w.label_color)).child(text).into_any_element());
                    }
                }}
                if let Some(w)=widget{if !w.label.is_empty(){labels.push(div().absolute().whitespace_nowrap().left(px((n.x+w.label_x)*zoom)).top(px((n.y+w.label_y-w.font_size/2.)*zoom)).font_family(if w.font_style==0 { "JetBrains Mono" } else { "Inter" }).text_size(px(w.font_size*zoom)).text_color(rgb(w.label_color)).child(w.label).into_any_element());}}labels
            }))
            .children(gop_controls.into_iter().flat_map(|(id,node)|{
                let mut labels:Vec<AnyElement>=vec![];let widget=node.widget();
                let value=self.values.get(&id.to_string()).copied().unwrap_or_else(||widget.as_ref().map(|w|w.initial).unwrap_or(0.));
                if node.kind=="text"{let control=self.gops.values().flat_map(|v|v.controls.iter()).find(|c|c.id==id).or_else(||self.runtime_nodes.get(&id));let text=control.and_then(|c|Patch::parse(&format!("#N canvas 0 0 100 100 12;{}",c.source)).ok()).map(|p|p.comment_lines(0)).unwrap_or_else(||vec![node.text.clone()]);for(line,text)in text.into_iter().enumerate(){labels.push(div().absolute().whitespace_nowrap().left(px((node.x+2.)*zoom)).top(px((node.y+line as f32*15.)*zoom)).line_height(relative(1.)).font_family("JetBrains Mono").text_size(px(12.*zoom)).text_color(rgb(0)).child(text).into_any_element());}return labels;}
                let content=if node.kind=="floatatom"||widget.as_ref().is_some_and(|w|w.name=="nbx"){format!("{value:.3}")}else if node.kind=="text"{node.text.clone()}else{String::new()};
                if !content.is_empty(){labels.push(div().absolute().whitespace_nowrap().left(px((node.x+3.)*zoom)).top(px((node.y+1.)*zoom)).line_height(relative(1.)).font_family("JetBrains Mono").text_size(px(12.*zoom)).text_color(rgb(0)).child(content).into_any_element());}
                if let Some(w)=widget{if !w.label.is_empty(){labels.push(div().absolute().whitespace_nowrap().left(px((node.x+w.label_x)*zoom)).top(px((node.y+w.label_y-w.font_size/2.-1.)*zoom)).line_height(relative(1.)).font_family("JetBrains Mono").text_size(px(w.font_size*zoom)).text_color(rgb(w.label_color)).child(w.label).into_any_element());}}labels
            }))))
        .child(div().flex_shrink_0().h(px(24.)).px_2().text_xs().whitespace_nowrap().child(if self.pending_wire.is_some(){"Click a destination inlet · Escape cancels"}else if edit{"Ctrl+1 object · Ctrl+2 message · Ctrl+3 number · Ctrl+E run · double-click subpatch · Delete · Ctrl+Z"}else{"Run: click widgets / messages · drag sliders, numbers or array samples · double-click subpatch"}))
    }
}
fn port_x(width: f32, i: usize, count: usize) -> f32 {
    3. + i.min(count.saturating_sub(1)) as f32 * (width - 7.) / (count.max(2) - 1) as f32
}
fn nearest_port(x: f32, w: f32, count: usize) -> usize {
    ((x - 3.) / (w - 7.).max(1.) * (count.saturating_sub(1)) as f32)
        .round()
        .clamp(0., count.saturating_sub(1) as f32) as usize
}
fn wire_points(p: &Patch, w: &Wire) -> ((f32, f32), (f32, f32)) {
    let a = &p.nodes[w.from];
    let b = &p.nodes[w.to];
    let (aw, ah) = p.dimensions(w.from);
    let (bw, _) = p.dimensions(w.to);
    (
        (a.x + port_x(aw, w.outlet, p.ports(w.from).1), a.y + ah),
        (b.x + port_x(bw, w.inlet, p.ports(w.to).0), b.y),
    )
}
fn line_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(0.001)).clamp(0., 1.);
    ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt()
}
#[derive(Clone, Copy)]
struct CanvasSpace {
    origin: Point<Pixels>,
    zoom: f32,
}
impl std::ops::Add<Point<Pixels>> for CanvasSpace {
    type Output = Point<Pixels>;
    fn add(self, p: Point<Pixels>) -> Self::Output {
        self.origin
            + point(
                px(f32::from(p.x) * self.zoom),
                px(f32::from(p.y) * self.zoom),
            )
    }
}
fn line(
    window: &mut Window,
    origin: CanvasSpace,
    a: (f32, f32),
    b: (f32, f32),
    width: f32,
    color: u32,
) {
    let mut p = PathBuilder::stroke(px(width * origin.zoom));
    p.move_to(origin + point(px(a.0), px(a.1)));
    p.line_to(origin + point(px(b.0), px(b.1)));
    if let Ok(p) = p.build() {
        window.paint_path(p, rgb(color));
    }
}
fn rect(
    window: &mut Window,
    o: CanvasSpace,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    background: u32,
    border: u32,
) {
    window.paint_quad(fill(
        Bounds::new(
            o + point(px(x), px(y)),
            size(px(w * o.zoom), px(h * o.zoom)),
        ),
        rgb(background),
    ));
    for (a, b) in [
        ((x, y), (x + w, y)),
        ((x + w, y), (x + w, y + h)),
        ((x + w, y + h), (x, y + h)),
        ((x, y + h), (x, y)),
    ] {
        line(window, o, a, b, 1., border);
    }
}
fn array_range(extra: &[String]) -> (f32, f32) {
    extra
        .iter()
        .find(|s| s.starts_with("#X coords "))
        .map(|s| {
            let a: Vec<_> = s.split_whitespace().collect();
            (
                a.get(3).and_then(|s| s.parse().ok()).unwrap_or(1.),
                a.get(5).and_then(|s| s.parse().ok()).unwrap_or(-1.),
            )
        })
        .unwrap_or((1., -1.))
}
fn paint_array(
    window: &mut Window,
    o: CanvasSpace,
    data: &[f32],
    range: (f32, f32),
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: u32,
) {
    rect(window, o, x, y, w, h, 0xffffff, color);
    let step = (data.len() / (w as usize).max(1)).max(1);
    let mut previous = None;
    for i in (0..data.len()).step_by(step) {
        let p = (
            x + i as f32 / (data.len().saturating_sub(1)).max(1) as f32 * w,
            y + ((data[i] - range.0) / (range.1 - range.0)).clamp(0., 1.) * h,
        );
        if let Some(a) = previous {
            line(window, o, a, p, 1., 0);
        }
        previous = Some(p);
    }
}
fn paint_graph(
    window: &mut Window,
    o: CanvasSpace,
    p: &Patch,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: u32,
) {
    if let Some((i, _)) = p.nodes.iter().enumerate().find(|(_, n)| n.kind == "array") {
        paint_array(
            window,
            o,
            p.data.get(&i).map(Vec::as_slice).unwrap_or(&[]),
            array_range(&p.extra),
            x,
            y,
            w,
            h,
            color,
        );
    } else {
        rect(window, o, x, y, w, h, 0xffffff, color);
    }
}
fn paint_widget(
    window: &mut Window,
    o: CanvasSpace,
    n: &Node,
    w: &crate::model::Widget,
    value: f32,
    peak: f32,
    border: u32,
) {
    let (x, y, width, height) = (n.x, n.y, w.width, w.height);
    rect(window, o, x, y, width, height, w.background, if w.name=="cnv" && border!=0x0000ff {w.background}else{border});
    match w.name.as_str() {
        "bng" => {
            let mut p = if value != 0. {
                PathBuilder::fill()
            } else {
                PathBuilder::stroke(px(o.zoom))
            };
            for i in 0..=32 {
                let t = i as f32 / 32. * std::f32::consts::TAU;
                let a = o + point(
                    px(x + width / 2. + t.cos() * (width / 2. - 1.)),
                    px(y + height / 2. + t.sin() * (height / 2. - 1.)),
                );
                if i == 0 { p.move_to(a) } else { p.line_to(a) }
            }
            if let Ok(p) = p.build() {
                window.paint_path(p, rgb(w.foreground));
            }
        }
        "tgl" => {
            if value != 0. {
                line(
                    window,
                    o,
                    (x + 3., y + 3.),
                    (x + width - 3., y + height - 3.),
                    2.,
                    w.foreground,
                );
                line(
                    window,
                    o,
                    (x + 3., y + height - 3.),
                    (x + width - 3., y + 3.),
                    2.,
                    w.foreground,
                );
            }
        }
        "hsl" => {
            let pos = x + w.fraction(value).clamp(0., 1.) * (width - 3.);
            line(
                window,
                o,
                (pos + 1., y + 1.),
                (pos + 1., y + height - 1.),
                3.,
                w.foreground,
            );
        }
        "vsl" => {
            let pos = y + (1. - w.fraction(value).clamp(0., 1.)) * (height - 3.);
            line(
                window,
                o,
                (x + 1., pos + 1.),
                (x + width - 1., pos + 1.),
                3.,
                w.foreground,
            );
        }
        "hradio" | "vradio" => {
            for i in 0..w.count {
                let horizontal = w.name == "hradio";
                let cell = if horizontal {
                    width / w.count as f32
                } else {
                    height / w.count as f32
                };
                let cx = x + if horizontal { i as f32 * cell } else { 0. };
                let cy = y + if horizontal { 0. } else { i as f32 * cell };
                rect(window, o, cx, cy, cell, cell, w.background, border);
                if value.round() as usize == i {
                    rect(
                        window,
                        o,
                        cx + 4.,
                        cy + 4.,
                        cell - 8.,
                        cell - 8.,
                        w.foreground,
                        w.foreground,
                    );
                }
            }
        }
        "vu" => {
            let lit = crate::vu::step(value);
            let peak = crate::vu::step(peak);
            let cell = height / 40.;
            // Pd's RMS bar occupies the middle half; the peak spans its width.
            for i in 1..=40 {
                if i <= lit {
                    let c = crate::vu::color(i);
                    rect(
                        window,
                        o,
                        x + width * 0.25,
                        y + height - i as f32 * cell,
                        width * 0.5,
                        (cell - 1.).max(0.5),
                        c,
                        c,
                    );
                }
            }
            if peak > 0 {
                let c = crate::vu::color(peak);
                rect(
                    window,
                    o,
                    x + 1.,
                    y + height - peak as f32 * cell,
                    width - 2.,
                    (cell - 0.5).max(1.),
                    c,
                    c,
                );
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod canvas_tests {
    #[test]
    fn wire_ports_stay_inside_object_bounds() {
        for count in [0,1,2,16] {
            for index in 0..20 {
                let x=super::port_x(120.,index,count);
                assert!((0. ..=120.).contains(&x));
            }
        }
        assert_eq!(super::port_x(120.,15,16),116.);
    }
}
