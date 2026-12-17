//! Native Pd workspace adapter for JavaScript applications run by GPUI Shell.
//! Scripts supply library bytes through their own capability-checked file APIs.
use gpui_kit::{prelude::*, *};
use gpui_shell::{
    ArgumentDescriptor, ArgumentSchema, ComponentArgument, ComponentDescriptor,
    ComponentMaterializer, ComponentPayload, ConstructorDescriptor, HostError, HostModule,
    HostValue, MaterializeRequest,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

struct Session {
    manifest: String,
    bytes: Vec<u8>,
    workspace: Option<Entity<crate::Workspace>>,
    pending: Vec<(String, String)>,
    titlebar: Option<Entity<PdShellTitleBar>>,
}
thread_local! {static SESSIONS:RefCell<HashMap<String,Session>>=RefCell::new(HashMap::new());}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
}
fn validate_library(manifest: &str, bytes: &[u8]) -> Result<Vec<crate::library::Example>, String> {
    if bytes.len() > 32 * 1024 * 1024 {
        return Err("Pd library exceeds 32 MiB".into());
    }
    let value: serde_json::Value = serde_json::from_str(manifest).map_err(|e| e.to_string())?;
    for file in value["files"].as_array().ok_or("Missing library files")? {
        let path = file["path"]
            .as_str()
            .and_then(|s| s.strip_prefix("/pd/"))
            .ok_or("Invalid library path")?;
        if path.is_empty()
            || path.contains('\\')
            || path.contains(':')
            || path
                .split('/')
                .any(|p| p.is_empty() || p == "." || p == "..")
        {
            return Err("Unsafe library path".into());
        }
        let offset = file["offset"].as_u64().ok_or("Invalid library offset")?;
        let length = file["length"].as_u64().ok_or("Invalid library length")?;
        if offset
            .checked_add(length)
            .is_none_or(|end| end > bytes.len() as u64)
        {
            return Err("Invalid library bounds".into());
        }
    }
    serde_json::from_value(value["examples"].clone()).map_err(|e| e.to_string())
}

struct PdMaterializer;
struct PdShellTitleBar { id:String, title:String }
impl Render for PdShellTitleBar {
    fn render(&mut self,_:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
        let fullwindow=SESSIONS.with(|sessions|sessions.borrow().get(&self.id).and_then(|s|s.workspace.clone())).is_some_and(|w|w.read(cx).window_mode.enabled);
        if fullwindow {Empty.into_any_element()}else{gpui_kit::component::TitleBar::new().child(
            div().id("pd-titlebar-drag").flex_1().h_full().flex().flex_row().items_center()
                .text_size(px(13.)).child(self.title.clone())
                // GPUI's Windows start_window_move is a no-op. Handle this
                // region directly rather than relying on caption hit-test
                // propagation through the title bar's selection handlers.
                .when(cfg!(target_os="windows"),|bar|bar.on_mouse_down(MouseButton::Left,|event,window,cx|{
                    window.prevent_default();cx.stop_propagation();
                    if event.click_count>=2{crate::window_mode::WindowMode::toggle_maximize(window);}
                    else{crate::window_mode::WindowMode::move_window(window);}
                }))
        ).into_any_element()}
    }
}
struct PdTitleBarMaterializer;
impl ComponentMaterializer for PdTitleBarMaterializer {
    fn materialize(&self,mut request:MaterializeRequest<'_>)->gpui_shell::anyhow::Result<AnyElement>{
        let (id,title)=request.payload().downcast_ref::<(String,String)>().ok_or_else(||gpui_shell::anyhow::anyhow!("Invalid PdTitleBar"))?.clone();
        let bar=request.with_window_app(|_,cx|{
            let existing=SESSIONS.with(|s|s.borrow().get(&id).and_then(|s|s.titlebar.clone()));
            if let Some(bar)=existing{return Ok(bar);}
            let bar=cx.new(|_|PdShellTitleBar{id:id.clone(),title});
            SESSIONS.with(|s|{let mut s=s.borrow_mut();let session=s.get_mut(&id).ok_or_else(||gpui_shell::anyhow::anyhow!("Mount the Pd library before rendering PdTitleBar"))?;session.titlebar=Some(bar.clone());Ok::<_,gpui_shell::anyhow::Error>(())})?;
            Ok(bar)
        })?;
        request.finish(div().flex_shrink_0().child(bar))
    }
}
impl ComponentMaterializer for PdMaterializer {
    fn materialize(
        &self,
        mut request: MaterializeRequest<'_>,
    ) -> gpui_shell::anyhow::Result<AnyElement> {
        let id = request
            .payload()
            .downcast_ref::<String>()
            .ok_or_else(|| gpui_shell::anyhow::anyhow!("Invalid PdWorkspace ID"))?
            .clone();
        let workspace = request.with_window_app(|window, cx| {
            let existing = SESSIONS.with(|sessions| {
                sessions
                    .borrow()
                    .get(&id)
                    .and_then(|session| session.workspace.clone())
            });
            if let Some(workspace) = existing {
                return Ok(workspace);
            }
            let (manifest, bytes) = SESSIONS
                .with(|sessions| {
                    sessions
                        .borrow()
                        .get(&id)
                        .map(|s| (s.manifest.clone(), s.bytes.clone()))
                })
                .ok_or_else(|| {
                    gpui_shell::anyhow::anyhow!(
                        "Call mountLibrary('{id}', manifest, bytes) before rendering PdWorkspace"
                    )
                })?;
            let options:serde_json::Value=serde_json::from_str(&manifest).map_err(gpui_shell::anyhow::Error::msg)?;
            if let Some(title)=options["window_title"].as_str(){window.set_window_title(title);}
            let examples =
                validate_library(&manifest, &bytes).map_err(gpui_shell::anyhow::Error::msg)?;
            let storage = std::env::temp_dir()
                .join(format!("gpui-pd-shell-{}", std::process::id()))
                .join(&id);
            let host = Rc::new(
                crate::native_host::NativeHost::new_with_help(storage,options["help_enabled"].as_bool().unwrap_or(true))
                    .map_err(gpui_shell::anyhow::Error::msg)?,
            );
            host.mount(&manifest, &bytes)
                .map_err(gpui_shell::anyhow::Error::msg)?;
            if let Some(metadata)=options["help_metadata"].as_str(){crate::help_catalog::set_host_metadata(metadata).map_err(gpui_shell::anyhow::Error::msg)?;}
            let workspace = crate::embedded_workspace_with_tools(host, examples, false, window, cx);
            workspace.update(cx,|workspace,cx|workspace.configure_shell_chrome(
                options["menu_visible"].as_bool().unwrap_or(true),
                options["sidebar_visible"].as_bool().unwrap_or(true),cx));
            let chrome=serde_json::json!({"fullwindow":options["fullwindow"].as_bool().unwrap_or(false),"fullwindow_controls":options["fullwindow_controls"].as_bool().unwrap_or(true),"fullscreen_controls":options["fullscreen_controls"].as_bool().unwrap_or(false),"document_header_visible":options["document_header_visible"].as_bool().unwrap_or(true)});
            workspace.update(cx,|workspace,cx|workspace.chrome_command(&chrome.to_string(),window,cx)).map_err(gpui_shell::anyhow::Error::msg)?;
            if let Some(view)=options["canvas_view"].as_str(){workspace.update(cx,|workspace,cx|workspace.configure_canvas_view(view,cx)).map_err(gpui_shell::anyhow::Error::msg)?;}
            if let Some(source)=options["onload_source"].as_str(){workspace.update(cx,|w,cx|w.set_onload_source(source.to_owned(),cx));}
            crate::control::alias(&id);
            if options["assists"].is_array(){crate::control::execute(&id,"assist",&serde_json::json!({"action":"configure","assists":options["assists"]}).to_string(),cx).map_err(gpui_shell::anyhow::Error::msg)?;}

            if options["help_startup"]=="random"{let workspace=workspace.downgrade();cx.defer(move|cx|{let _=workspace.update(cx,|workspace,cx|workspace.help_command("{\"action\":\"random\"}",cx));});}
            let pending = SESSIONS.with(|sessions| {
                let mut sessions = sessions.borrow_mut();
                let session = sessions.get_mut(&id).unwrap();
                session.workspace = Some(workspace.clone());
                std::mem::take(&mut session.pending)
            });
            if let Some(bar)=SESSIONS.with(|s|s.borrow().get(&id).and_then(|s|s.titlebar.clone())){
                bar.update(cx,|_,cx|{cx.observe(&workspace,|_,_,cx|cx.notify()).detach();cx.notify();});
            }
            for (command, argument) in pending {
                workspace
                    .read(cx)
                    .host_command(&command, &argument, cx)
                    .map_err(gpui_shell::anyhow::Error::msg)?;
            }
            Ok(workspace)
        })?;
        request.finish(div().size_full().child(workspace))
    }
}

/// Register the `PdWorkspace(id)` component and the `gpui-pd` JavaScript module.
pub fn register(registry: &mut gpui_shell::ComponentRegistry) -> Result<(), String> {
    registry.register(ComponentDescriptor::new("PdTitleBar",Arc::new(PdTitleBarMaterializer))
        .with_constructors(vec![ConstructorDescriptor::new("PdTitleBar",vec![ArgumentDescriptor::new("id",ArgumentSchema::String),ArgumentDescriptor::new("title",ArgumentSchema::String)],|args|match args{
            [ComponentArgument::String(id),ComponentArgument::String(title)] if valid_id(id)=>Ok(ComponentPayload::new((id.clone(),title.clone()))),
            _=>Err("PdTitleBar expects a workspace ID and title".into()),
        })]).with_documentation("Shell title bar that hides when its Pd workspace enables fullwindow."))
        .map_err(|e|e.to_string())?;
    registry.register(ComponentDescriptor::new("PdWorkspace",Arc::new(PdMaterializer))
        .with_constructors(vec![ConstructorDescriptor::new("PdWorkspace",vec![ArgumentDescriptor::new("id",ArgumentSchema::String)],|args|match args{
            [ComponentArgument::String(id)] if valid_id(id)=>Ok(ComponentPayload::new(id.clone())),
            _=>Err("PdWorkspace expects an ID containing letters, digits, underscores or hyphens".into()),
        })]).with_documentation("Embedded native Pd editor, menus, dock and audio. Mount its library through gpui-pd first."))
        .map_err(|e|e.to_string())?;
    gpui_shell::export_module(HostModule::new("gpui-pd")
        .declarations("export function mountLibrary(id: string, manifest: string, bytesJson: string): string;\nexport function dispatch(id: string, command: string, argument: string): string;\nexport function command(id: string, command: string, argument: string): string;\nexport function dispose(id: string): string;\n/** Start localhost MCP for this running editor. Requires the host mcp feature; 0 selects a free port. Returns the Streamable HTTP URL. */\nexport function startMcp(port: number): string;")
        .function("startMcp",|args|{
            let port=args.integer(0)?;
            if !(0..=65535).contains(&port){return Err(HostError::new("MCP port must be 0..65535"));}
            #[cfg(feature="mcp")]
            {let address=match crate::mcp::endpoint(){Some(address)=>address,None=>crate::mcp::start(port as u16,None,true).map_err(HostError::new)?};Ok(HostValue::from(format!("http://{address}/mcp")))}
            #[cfg(not(feature="mcp"))]
            {Err(HostError::new("Rebuild gpui-pd-shell with the mcp feature"))}
        })
        .function("mountLibrary",|args|{
            let id=args.string(0)?.to_owned();if !valid_id(&id){return Err(HostError::new("Invalid editor ID"));}
            let manifest=args.string(1)?.to_owned();let bytes:Vec<u8>=serde_json::from_str(args.string(2)?).map_err(|e|HostError::new(e.to_string()))?;
            validate_library(&manifest,&bytes).map_err(HostError::new)?;
            SESSIONS.with(|sessions|{let mut sessions=sessions.borrow_mut();
                if sessions.len()>=32&&!sessions.contains_key(&id){return Err(HostError::new("Too many Pd workspaces"));}
                if let Some(session)=sessions.get(&id){if session.manifest==manifest&&session.bytes==bytes{return Ok(HostValue::from("mounted"));}
                    if session.workspace.is_some(){return Err(HostError::new("Use a new editor ID for a different library"));}}
                sessions.insert(id,Session{manifest,bytes,workspace:None,pending:vec![],titlebar:None});Ok(HostValue::from("mounted"))})
        })
        .function("dispatch",|args|{
            let id=args.string(0)?.to_owned();let command=args.string(1)?.to_owned();let argument=args.string(2)?.to_owned();
            let workspace=SESSIONS.with(|sessions|{let mut sessions=sessions.borrow_mut();let session=sessions.get_mut(&id).ok_or_else(||HostError::new("Unknown editor ID"))?;
                let workspace=session.workspace.clone();
                if workspace.is_none(){if session.pending.len()>=64{return Err(HostError::new("Too many pending commands"));}session.pending.push((command.clone(),argument.clone()));}Ok(workspace)})?;
            if let Some(workspace)=workspace{gpui_shell::with_current_app(|cx|workspace.read(cx).host_command(&command,&argument,cx)).ok_or_else(||HostError::new("No app context"))?.map_err(HostError::new)?;}
            Ok(HostValue::from("ok"))
        })
        .function("dispose",|args|{
            let id=args.string(0)?;
            let session=SESSIONS.with(|sessions|sessions.borrow_mut().remove(id));
            if let Some(workspace)=session.and_then(|s|s.workspace){gpui_shell::with_current_app(|cx|workspace.read(cx).host_command("stop","",cx)).ok_or_else(||HostError::new("No app context"))?.map_err(HostError::new)?;}
            Ok(HostValue::from("disposed"))
        })
        .function("command",|args|{
            let id=args.string(0)?;let name=args.string(1)?;let argument=args.string(2)?;
            let workspace=SESSIONS.with(|sessions|sessions.borrow().get(id).and_then(|s|s.workspace.clone())).ok_or_else(||HostError::new("Editor is not mounted yet"))?;
            gpui_shell::with_current_app(|cx|if crate::assist::allowed(name)||matches!(name,"menu"|"session"|"split-view"|"documents"|"assist"|"sidebar"|"status"|"chrome"|"dock"|"fullwindow"|"fullscreen"|"fullscreen_controls"){crate::control::execute(&id,name,argument,cx)}else{workspace.update(cx,|workspace,cx|if name=="help"{workspace.help_command(argument,cx)}else{workspace.editor_command(name,argument,cx)})}).ok_or_else(||HostError::new("No app context"))?.map(HostValue::from).map_err(HostError::new)
        })).map_err(|e|e.to_string())
}

/// Same dev/check/types/bundle CLI as GPUI Shell, with the Pd adapter registered.
pub fn run() {
    // Called from the executable entry point before host/MCP threads start.
    #[cfg(all(feature="media-gstreamer",target_os="windows"))]
    if let Ok(executable)=std::env::current_exe(){
        let plugins=executable.parent().unwrap().join("gstreamer/plugins");
        if plugins.is_dir(){unsafe{
            use std::hash::{Hash,Hasher};
            let mut hash=std::collections::hash_map::DefaultHasher::new();
            executable.hash(&mut hash);
            std::env::set_var("GST_PLUGIN_SYSTEM_PATH_1_0",&plugins);
            std::env::set_var("GST_PLUGIN_PATH_1_0",&plugins);
            std::env::set_var("GST_PLUGIN_SYSTEM_PATH",&plugins);
            std::env::set_var("GST_PLUGIN_PATH",&plugins);
            std::env::set_var("GST_REGISTRY_FORK","no");
            std::env::set_var("GST_REGISTRY_1_0",std::env::temp_dir().join(format!("gpui-pd-gst-{:x}.bin",hash.finish())));
        }}
    }
    #[cfg(feature="mcp")]
    crate::mcp::start_from_env().expect("Start optional MCP server");
    let mut registry = gpui_shell::components::registry().expect("Shell component registry");
    register(&mut registry).expect("Register Pd shell bindings");
    gpui_shell::host::main_with_brand_and_components(
        gpui_shell::host::HostBrand::new("gpui-pd", env!("CARGO_PKG_VERSION")),
        registry.freeze().expect("Freeze shell registry"),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn shell_exports_match_the_registered_adapter() {
        let mut registry = gpui_shell::components::registry().unwrap();
        register(&mut registry).unwrap();
        registry.freeze().unwrap();
        gpui_shell::clear_exported_modules();
    }
    #[::core::prelude::v1::test]
    fn rejects_unsafe_or_out_of_bounds_library() {
        let manifest = |path: &str, offset: u64, length: u64| {
            serde_json::json!({"examples":[],"files":[{"path":path,"offset":offset,"length":length}]}).to_string()
        };
        for path in ["/pd/../x", "/pd/C:/x", "/pd/a\\b", "/else/x"] {
            assert!(validate_library(&manifest(path, 0, 0), &[]).is_err());
        }
        assert!(validate_library(&manifest("/pd/a.pd", u64::MAX, 1), &[]).is_err());
        assert!(validate_library(&manifest("/pd/a.pd", 0, 1), &[]).is_err());
        assert!(validate_library(&manifest("/pd/a.pd", 0, 1), &[0]).is_ok());
    }
}
