#![cfg(feature="ui")]
mod assist_assets;
extern crate gpui_kit as gpui;
mod editor;
mod help_search;
mod help_catalog;
mod help_playback;
mod help_audition;
mod interaction;
mod control;
mod assist;
mod patch_script;
pub mod library;
pub use pd_runtime::{live, model, vu, gop};
#[cfg(all(feature = "shell", not(target_family = "wasm")))]
mod scripting;
mod shortcuts;
mod workspace;
mod menu_bar;
pub use menu_bar::PdMenuBar;
mod document_chrome;
mod output_overlay;
mod window_mode;
mod workspace_ui;
mod mcp_panel;
mod assistant_panel;
#[cfg(target_family="wasm")]
thread_local! { static MCP_CONFIGURED: std::cell::Cell<bool> = const { std::cell::Cell::new(true) }; }
#[cfg(target_family="wasm")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn configure_mcp(enabled:bool){MCP_CONFIGURED.with(|value|value.set(enabled));}
pub(crate) fn mcp_panel_available()->bool{
    #[cfg(target_family="wasm")] { MCP_CONFIGURED.with(|value|value.get()) }
    #[cfg(not(target_family="wasm"))] { cfg!(feature="mcp") }
}

mod assistant_view;
mod assistant_scene;
mod narration_comment;
mod tour_layout;
mod assistant_document;
mod floating_assistant;
mod overlay_window;
mod window_state;
mod settings;
mod split_view;
mod session_document;
pub mod session_feed;
pub mod playback;
pub mod audience;
pub use editor::SessionDocument;
#[cfg(target_family="wasm")]
mod browser_session;
mod assistant_console;
mod assistant_catalog;
mod virtual_pointer;
mod speech;
#[cfg(target_family="wasm")]
mod device_speech_web;
#[cfg(all(not(target_family="wasm"),any(windows,target_os="android",target_os="macos")))]
mod device_speech_pcm;
#[cfg(all(feature="mcp",not(target_family="wasm")))]
mod codex_chat;
#[cfg(all(feature="mcp",not(target_family="wasm")))]
mod remote_assistant;
#[cfg(all(feature="mcp",not(target_family="wasm")))]
mod capture;
mod source_edit;
mod companions;
#[cfg(feature="ui")]mod arrangement;
#[cfg(all(feature="native-host",not(target_family="wasm")))]mod group_format;
#[cfg(all(feature="native-host",not(target_family="wasm")))]mod group_archive;
#[cfg(all(feature="native-host",not(target_family="wasm")))]mod arrangement_archive;
#[cfg(all(feature="native-host",not(target_family="wasm")))]
mod patch_folder;
mod monitor;
#[cfg(all(feature="native-host",not(target_family="wasm")))]
mod native_js;
#[cfg(all(feature="native-host",not(target_family="wasm")))]
pub mod native_host;
#[cfg(all(feature="native-host",not(feature="help-none"),not(target_family="wasm")))]
mod help_assets;
#[cfg(all(feature="shell-bindings",not(target_family="wasm")))]
pub mod shell_bindings;

pub use editor::Editor;
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::{prelude::*, *};
use std::{borrow::Cow, cell::RefCell};
pub use workspace::Workspace;
pub use workspace::PdMenuAction;

/// Services supplied by the application hosting an editor. Implementations may
/// route audio, files and scripts without giving the editor application ownership.
pub trait EditorHost {
    #[cfg(all(feature="native-host",not(target_family="wasm")))]
    fn native_playback(self:std::rc::Rc<Self>)->Option<std::rc::Rc<native_host::NativeHost>>{None}
    /// Hosts with a shared audio graph apply master gain once, after document mixing.
    fn configure_session_mix(&self,_gain:f32,_muted:bool,_master:f32,_master_muted:bool)->bool{false}
    fn session_mix_levels(&self)->Option<[f32;7]>{None}
    /// Discover or connect document audio ports in a shared native session.
    fn session_audio_routes(&self,_request:&str)->Result<Option<String>,String>{Ok(None)}
    fn delivered_assets(&self)->std::collections::BTreeMap<String,Vec<u8>>{Default::default()}
    fn prepare_playback(&self,_name:&str,_sample_id:Option<&str>){}
    fn fork_session(&self,_id:u64)->Result<std::rc::Rc<dyn EditorHost>,String>{Err("This host does not support independent Pd sessions".into())}
    fn document_context(&self)->Option<String>{None}
    fn companion_context(&self,context:Option<String>)->Option<String>{context}
    fn release_session(&self)->Result<(),String>{self.dispatch("stop","")}
    fn restore_document_context(&self,_context:&str)->Result<(),String>{Ok(())}
    fn load_settings(&self)->Result<Option<String>,String>{crate::settings::read()}
    fn save_settings(&self,text:&str)->Result<(),String>{crate::settings::write(text)}
    /// Companion image bytes, resolved by the host within the opened library.
    fn asset_bytes(&self,_name:&str)->Option<Vec<u8>>{None}
    /// Offline tour data resolved relative to the mounted application library.
    fn assist_asset_bytes(&self,name:&str)->Option<Vec<u8>>{self.asset_bytes(name)}
    fn send_message(&self, receiver: &str, selector: &str, values: &[crate::Atom]) -> Result<(), String> {
        // Compatibility for external hosts implementing only the text command interface.
        self.dispatch("message", &serde_json::json!({ "receiver":receiver, "selector":selector, "values":values }).to_string())
    }
    fn dispatch(&self, command: &str, argument: &str) -> Result<(), String>;
    fn poll(&self)->Vec<(String,String)>{vec![]}
    fn native_files(&self)->bool{false}
    fn take_help_results(&self)->Vec<serde_json::Value>{vec![]}
    fn output_levels(&self)->Option<[f32;7]>{None}
    fn mute_output(&self,_muted:bool){}
    fn volume_output(&self,_volume:f32){}
}
pub struct BrowserHost;
#[cfg(target_family="wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(module="/web/help-audition.js")]
extern "C" {#[wasm_bindgen::prelude::wasm_bindgen(js_name=takeHelpResults)] fn browser_help_results()->String;}
impl EditorHost for BrowserHost {
    #[cfg(target_family="wasm")]
    fn send_message(&self, receiver: &str, selector: &str, values: &[crate::Atom]) -> Result<(), String> {
        host_message("message", &js_message(receiver, selector, values)?).map_err(|e| format!("{e:?}"))
    }
    #[cfg(target_family="wasm")]
    fn release_session(&self)->Result<(),String>{dispatch("release-session","")}
    fn prepare_playback(&self,name:&str,sample_id:Option<&str>){let _=dispatch("playback-profile",&serde_json::json!({"name":name,"id":sample_id}).to_string());}
    #[cfg(target_family="wasm")]
    fn fork_session(&self,id:u64)->Result<std::rc::Rc<dyn EditorHost>,String>{crate::browser_session::BrowserSession::new(id)}
    #[cfg(target_family="wasm")]
    fn document_context(&self)->Option<String>{Some(browser_document_context())}
    #[cfg(target_family="wasm")]
    fn companion_context(&self,context:Option<String>)->Option<String>{crate::arrangement::browser_folder_context(context)}
    #[cfg(target_family="wasm")]
    fn restore_document_context(&self,context:&str)->Result<(),String>{restore_browser_document_context(context);Ok(())}
    #[cfg(target_family="wasm")]
    fn take_help_results(&self)->Vec<serde_json::Value>{serde_json::from_str(&browser_help_results()).unwrap_or_default()}
    fn dispatch(&self, command: &str, argument: &str) -> Result<(), String> { dispatch(command, argument) }
    #[cfg(target_family="wasm")]
    fn output_levels(&self)->Option<[f32;7]>{monitor_levels().try_into().ok()}
    #[cfg(target_family="wasm")]
    fn mute_output(&self,muted:bool){monitor_mute(muted);}
    #[cfg(target_family="wasm")]
    fn volume_output(&self,volume:f32){monitor_volume(volume);}
}

/// Mount a complete dock/sidebar workspace in an existing GPUI application.
/// The caller initializes GPUI Kit and chooses the application theme.
pub fn embedded_workspace(window: &mut Window, cx: &mut App) -> Entity<Workspace> {
    embedded_workspace_with_host(std::rc::Rc::new(BrowserHost), window, cx)
}
pub fn embedded_workspace_with_host(host: std::rc::Rc<dyn EditorHost>, window: &mut Window, cx: &mut App) -> Entity<Workspace> {
    embedded_workspace_with_examples(host,library::examples(),window,cx)
}
/// Supply application-specific examples without changing the core editor catalog.
pub fn embedded_workspace_with_examples(host: std::rc::Rc<dyn EditorHost>, examples:Vec<library::Example>, window: &mut Window, cx: &mut App) -> Entity<Workspace> {
    embedded_workspace_with_tools(host,examples,true,window,cx)
}
fn embedded_workspace_with_tools(host: std::rc::Rc<dyn EditorHost>, examples:Vec<library::Example>, shell_tools:bool, window: &mut Window, cx: &mut App) -> Entity<Workspace> {
    register_fonts(cx);
    INPUT_WINDOW.with(|current|*current.borrow_mut()=Some(window.window_handle()));
    let editor = cx.new(|cx| Editor::with_host(host, window, cx));
    EDITOR.with(|current| *current.borrow_mut() = Some(editor.clone()));
    cx.new(|cx| Workspace::with_examples_and_tools(editor, examples, shell_tools, window, cx))
}
pub fn set_active(active: bool) {
    CONTROL_ACTIVE.store(active,std::sync::atomic::Ordering::Relaxed);
    let changed=ACTIVE.with(|value|value.replace(active)!=active);
    #[cfg(target_family="wasm")]
    if changed {set_browser_active(active);}
    #[cfg(not(target_family="wasm"))]
    let _=changed;
}
pub fn retain_application(handle: ApplicationHandle) { APPLICATION.with(|app| *app.borrow_mut() = Some(handle)); }
pub(crate) fn set_active_editor(editor:&Entity<Editor>){EDITOR.with(|current|*current.borrow_mut()=Some(editor.clone()));}
#[cfg(target_family="wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(module="/web/embedded-host.js")]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=preparePdEditorHost)]
    pub fn prepare_browser_host(libraries:&str);
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=pdEditorDocumentContext)]
    fn browser_document_context()->String;
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=restorePdEditorDocumentContext)]
    fn restore_browser_document_context(context:&str);
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=preparePdEditorHost)]
    pub fn prepare_browser_host_with_library(libraries:&str,manifest:&str,assets:&[u8]);
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=setPdEditorActive)]
    fn set_browser_active(active:bool);
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=pdEditorLevels)]
    /// Running, muted, RMS L/R, peak L/R (dBFS), and normalized output volume.
    pub fn browser_output_levels()->Vec<f32>;
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=mutePdEditor)]
    pub fn mute_browser_output(muted:bool);
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=volumePdEditor)]
    pub fn volume_browser_output(volume:f32);
}
gpui_kit::assets::icon_assets!(
    AppAssets,
    [
        Close,
        Ellipsis,
        Maximize,
        Minimize,
        WindowMinimize,
        WindowMaximize,
        WindowRestore,
        WindowClose,
        PanelBottom,
        PanelBottomOpen,
        PanelLeft,
        PanelLeftOpen,
        PanelLeftClose,
        PanelRight,
        PanelRightOpen,
        PanelRightClose,
        ChevronDown,
        ChevronRight,
        ChevronLeft,
        Eye,
        EyeOff,
        Check
    ]
);

thread_local! {
    static APPLICATION: RefCell<Option<ApplicationHandle>> = const { RefCell::new(None) };
    static INPUT_WINDOW: RefCell<Option<AnyWindowHandle>> = const { RefCell::new(None) };
    static EDITOR: RefCell<Option<Entity<Editor>>> = const { RefCell::new(None) };
    static ACTIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

#[cfg(target_family = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(target_family = "wasm")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = pdHost, js_name = dispatch)]
    fn host_message(command: &str, source: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(catch, js_namespace = pdHost, js_name = dispatch)]
    fn host_dispatch(command: &str, source: &str) -> Result<(), JsValue>;
}
pub(crate) fn dispatch(command: &str, source: &str) -> Result<(), String> {
    #[cfg(target_family = "wasm")]
    {
        host_dispatch(command, source).map_err(|e| format!("{e:?}"))
    }
    #[cfg(not(target_family = "wasm"))]
    {
        let _ = (command, source);
        Err("Audio/file actions currently require the browser host".into())
    }
}

fn register_fonts(cx: &mut App) {
    cx.text_system()
        .add_fonts(vec![
            Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Regular.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Bold.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf").as_slice()),
        ])
        .expect("Bundled fonts must load");
}
fn launch(cx: &mut App) {
    gpui_kit::init(cx);
    register_fonts(cx);
    Theme::change(ThemeMode::Light, None, cx);
    Theme::update(cx, |t| {
        t.font_family = "Inter Variable".into();
        t.mono_font_family = "JetBrains Mono".into();
    });
    let initial_bounds = cx.primary_display().map(|display| {
        let available = display.visible_bounds();
        let width = (f32::from(available.size.width) * 0.9).min(1280.);
        let height = (f32::from(available.size.height) * 0.85).min(800.);
        Bounds::new(
            point(available.origin.x + (available.size.width - px(width)) / 2.,
                  available.origin.y + (available.size.height - px(height)) / 2.),
            size(px(width), px(height)),
        )
    });
    gpui_kit::open_window(
        WindowOptions {
            window_bounds: window_state::bounds("main",cx).or_else(||initial_bounds.map(WindowBounds::Windowed)),
            titlebar: Some(TitlebarOptions {
                title: Some("gpui-pd".into()),
                ..Default::default()
            }),
            ..Default::default()
        },
        cx,
        |window, cx| {
            INPUT_WINDOW.with(|current|*current.borrow_mut()=Some(window.window_handle()));
            let editor = cx.new(|cx| Editor::new(window, cx));
            EDITOR.with(|e| *e.borrow_mut() = Some(editor.clone()));
            let workspace=cx.new(|cx| Workspace::new(editor, window, cx));
            #[cfg(any(target_os="windows",target_os="macos",target_os="linux"))]
            workspace.update(cx,|workspace,cx|{
                workspace.fullwindow_command(r#"{"enabled":true,"fullwindow_controls":true}"#,window,cx)
                    .expect("Configure desktop fullwindow controls");
            });
            #[cfg(not(target_family="wasm"))]
            {let workspace=workspace.downgrade();cx.defer(move|cx|{
                // Startup opens one bundled upstream example; timed catalog playback is opt-in.
                let examples=library::examples().into_iter().filter(|e|e.path.starts_with("doc/3.audio.examples/")).collect::<Vec<_>>();
                if !examples.is_empty(){
                    let seed=web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).unwrap_or_default().as_nanos() as usize;
                    let id=examples[seed%examples.len()].id.clone();
                    let _=workspace.update(cx,|workspace,cx|workspace.host_command("example",&id,cx));
                }
            });}
            workspace
        },
    )
    .detach_and_log_err(cx);
    cx.activate(true);
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen]
pub fn run() {
    console_error_panic_hook::set_once();
    gpui_kit::platform::web_init();
    use gpui_kit::web::{CanvasFontFallback, WebBackendPreference, WebPlatform};
    let platform = std::rc::Rc::new(WebPlatform::new_with_backend_and_font_fallback(
        false,
        WebBackendPreference::Auto,
        CanvasFontFallback::EmojiAndCjk,
    ));
    let http = std::sync::Arc::new(platform.fetch_http_client());
    let app = Application::with_platform(platform)
        .with_http_client(http)
        .with_assets(AppAssets);
    APPLICATION.with(|a| *a.borrow_mut() = Some(app.run_embedded(launch)));
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen]
pub fn editor_command(command: &str, argument: &str) -> Result<String, JsValue> {
    if command == "session-playback-layout" {
        let doc:live::LiveDocument=serde_json::from_str(argument).map_err(|e| JsValue::from_str(&e.to_string()))?;
        return Ok(serde_json::to_string(&playback::layout(&doc)).unwrap());
    }
    if command == "session-feed-ready" {
        session_feed::browser_loaded(argument == "1");
        return Ok(String::new());
    }
    let mut result = Err("Editor is still starting".to_owned());
    APPLICATION.with(|app| {
        if let Some(app) = app.borrow().as_ref() {
            app.update(|cx| {
                if crate::assist::allowed(command)||matches!(command,"group"|"arrangement"|"assist"|"new"|"speech"|"narrate"|"assistant-stop"|"agent-pointer"|"catalog"|"capture-view"|"assistant"|"help"|"help-examples"|"help-metadata"|"chrome"|"fullwindow"|"fullscreen"|"fullscreen_controls"|"javascript"|"sidebar"|"status"|"dock"|"menu"|"session"|"split-view"|"documents"){result=control::execute("editor",command,argument,cx);return;}
                EDITOR.with(|e| {
                    if let Some(editor) = e.borrow().as_ref() {
                        result = editor.update(cx, |e, cx| e.command(command, argument, cx));
                    }
                })
            });
        }
    });
    result.map_err(|e| JsValue::from_str(&e))
}
#[cfg(target_family="wasm")]
#[wasm_bindgen]
pub fn editor_pane_command(key:u32,command:&str,argument:&str)->Result<String,JsValue>{let mut result=Err("Editor is still starting".to_owned());APPLICATION.with(|app|if let Some(app)=app.borrow().as_ref(){app.update(|cx|result=crate::control::pane_command(key as u64,command,argument,cx));});result.map_err(|e|JsValue::from_str(&e))}

#[cfg(target_family = "wasm")]
#[wasm_bindgen]
pub fn editor_canvas_focused() -> bool {
    if !ACTIVE.with(|value| value.get()) { return false; }
    let mut focused = false;
    APPLICATION.with(|app| {
        if let Some(app) = app.borrow().as_ref() {
            app.update(|cx| {
                if let Some(window) = cx.windows().first().copied() {
                    let _ = window.update(cx, |_, window, cx| {
                        EDITOR.with(|editor| {
                            if let Some(editor) = editor.borrow().as_ref() {
                                focused = editor.read(cx).canvas_focused(window);
                            }
                        });
                    });
                }
            });
        }
    });
    focused
}

#[cfg(not(any(target_os="android",target_os="ios")))]
pub fn run_native() {
    #[cfg(all(feature="mcp",not(target_family="wasm")))]
    mcp::start_from_env().expect("Start MCP server");
    gpui_kit::application().with_assets(AppAssets).run(|cx| {
        #[cfg(target_os = "macos")]
        cx.set_quit_mode(gpui_kit::gpui::QuitMode::LastWindowClosed);
        launch(cx);
    });
}

#[cfg(target_family="wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(module="/web/monitor-host.js")]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=readEditorLevels)] fn monitor_levels()->Vec<f32>;
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=setEditorMute)] fn monitor_mute(muted:bool);
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=setEditorVolume)] fn monitor_volume(volume:f32);
}

mod canvas_pan;
static CONTROL_REGIONS:std::sync::Mutex<Vec<[f32;4]>>=std::sync::Mutex::new(Vec::new());
static MONITOR_REGION:std::sync::Mutex<Option<[f32;4]>>=std::sync::Mutex::new(None);
static CONTROL_ACTIVE:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(true);
/// Hosts with a raw-touch bridge should retain pointer movement for these controls.
pub fn control_hit(position:[f32;2])->bool{
    if !CONTROL_ACTIVE.load(std::sync::atomic::Ordering::Relaxed){return false;}
    let hit=|b:&[f32;4]|position[0]>=b[0]&&position[1]>=b[1]&&position[0]<b[0]+b[2]&&position[1]<b[1]+b[3];
    MONITOR_REGION.lock().unwrap().as_ref().is_some_and(hit)||CONTROL_REGIONS.lock().unwrap().iter().any(hit)
}
#[cfg(target_family="wasm")]
#[wasm_bindgen]
pub fn editor_control_hit(x:f32,y:f32)->bool{control_hit([x,y])}
#[cfg(target_family="wasm")]
#[wasm_bindgen]
pub fn editor_pointer(phase:u8,x:f32,y:f32,click_count:usize){
    if phase==3{APPLICATION.with(|app|if let Some(app)=app.borrow().as_ref(){let _=app.update(|cx|EDITOR.with(|editor|if let Some(editor)=editor.borrow().as_ref(){editor.update(cx,|editor,cx|{editor.cancel_canvas_pointer();cx.notify();});}));});return;}
    APPLICATION.with(|app|if let Some(app)=app.borrow().as_ref(){let _=app.update(|cx|INPUT_WINDOW.with(|handle|if let Some(handle)=*handle.borrow(){let _=cx.update_window(handle,|_,window,cx|{
        let position=point(px(x),px(y));let event=match phase{
            0=>PlatformInput::MouseDown(MouseDownEvent{position,button:MouseButton::Left,click_count,..Default::default()}),
            1=>PlatformInput::MouseMove(MouseMoveEvent{position,pressed_button:Some(MouseButton::Left),..Default::default()}),
            _=>PlatformInput::MouseUp(MouseUpEvent{position,button:MouseButton::Left,click_count,..Default::default()}),
        };window.dispatch_event(event,cx);
    });}));});
}

#[cfg(all(feature="mcp",not(target_family="wasm")))]
mod mcp;

/// Start an optional localhost MCP endpoint for an embedded native editor.
/// Android hosts can forward this endpoint with adb; port zero selects a free port.
#[cfg(all(feature="mcp",not(target_family="wasm")))]
pub fn start_mcp(port:u16)->Result<std::net::SocketAddr,String>{mcp::start(port,None,true)}
/// Run the native relay for browser editors, without opening a desktop window.
#[cfg(all(feature="mcp",not(target_family="wasm")))]
pub fn run_mcp_relay()->Result<(),String>{
    let port=std::env::var("GPUI_PD_MCP_PORT").unwrap_or("8765".into()).parse().map_err(|_|"Invalid MCP port")?;
    let token=std::env::var("GPUI_PD_MCP_BRIDGE_TOKEN").map_err(|_|"Set GPUI_PD_MCP_BRIDGE_TOKEN (at least 32 characters)")?;
    mcp::start(port,Some(token),false)?;
    loop{std::thread::park();}
}
/// Shared control entry for JavaScript hosts of browser editors.
#[cfg(target_family="wasm")]
#[wasm_bindgen]
pub fn mcp_editor_command(workspace:&str,action:&str,argument:&str)->Result<String,JsValue>{
    let mut result=Err("Editor is still starting".to_string());
    APPLICATION.with(|app|if let Some(app)=app.borrow().as_ref(){app.update(|cx|{result=control::execute(workspace,action,argument,cx);});});
    result.map_err(|e|JsValue::from_str(&e))
}

#[cfg(all(feature="mcp",not(target_family="wasm")))]
mod mcp_remote;

/// Saved native main-window geometry for applications embedding the Pd workspace.
pub fn restored_window_bounds(cx:&App)->Option<WindowBounds>{window_state::bounds("main",cx)}

pub use pd_runtime::Atom;

#[cfg(target_family="wasm")]
fn js_message(receiver: &str, selector: &str, values: &[Atom]) -> Result<JsValue, String> {
    let message = js_sys::Object::new();
    let atoms = js_sys::Array::new();
    for atom in values {
        atoms.push(&match atom {
            Atom::Float(n) => JsValue::from_f64(*n as f64),
            Atom::Symbol(text) => JsValue::from_str(text),
        });
    }
    for (key, value) in [("receiver", receiver.into()), ("selector", selector.into()), ("values", JsValue::from(atoms))] {
        js_sys::Reflect::set(&message, &JsValue::from_str(key), &value).map_err(|e| format!("{e:?}"))?;
    }
    Ok(message.into())
}
