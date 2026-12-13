//! Application-thread control registry shared by native and WASM hosts.
use gpui_kit::*;
use std::{cell::RefCell, collections::BTreeMap};
#[derive(Clone)]
struct Endpoint {
    workspace:WeakEntity<crate::Workspace>,
    editor: WeakEntity<crate::Editor>,
    examples: Vec<crate::library::Example>,
}
thread_local! { static ENDPOINTS: RefCell<BTreeMap<String,Endpoint>>=RefCell::new(BTreeMap::new()); }
pub(crate) fn register(editor: &Entity<crate::Editor>, examples: &[crate::library::Example], workspace:WeakEntity<crate::Workspace>) {
    ENDPOINTS.with(|entries| {
        entries.borrow_mut().insert(
            "editor".into(),
            Endpoint {
                workspace,
                editor: editor.downgrade(),
                examples: examples.to_vec(),
            },
        )
    });
}
#[cfg(all(feature = "shell-bindings", not(target_family = "wasm")))]
pub(crate) fn alias(id: &str) {
    ENDPOINTS.with(|entries| {
        let endpoint = entries.borrow().get("editor").cloned();
        if let Some(endpoint) = endpoint {
            entries.borrow_mut().insert(id.into(), endpoint);
        }
    });
}
pub(crate) fn execute(
    id: &str,
    action: &str,
    argument: &str,
    cx: &mut App,
) -> Result<String, String> {
    if action == "workspaces" {
        return ENDPOINTS.with(|entries|Ok(serde_json::to_string(&entries.borrow().iter().filter(|(_,entry)|entry.editor.upgrade().is_some()).map(|(id,_)|serde_json::json!({"id":id,"ready":true,"platform":std::env::consts::OS})).collect::<Vec<_>>()).unwrap()));
    }
    let endpoint = ENDPOINTS
        .with(|entries| entries.borrow().get(id).cloned())
        .ok_or("Unknown workspace")?;
    let editor = endpoint.editor.upgrade().ok_or("Editor has closed")?;
    match action {
        "javascript"=>endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.javascript_command(argument,cx)),
        "chrome"=>{
            if argument.is_empty(){return Ok(endpoint.workspace.upgrade().ok_or("Workspace has closed")?.read(cx).shell_chrome());}
            let options:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;
            endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.configure_shell_chrome(options["menu_visible"].as_bool().unwrap_or(true),options["sidebar_visible"].as_bool().unwrap_or(true),cx));
            Ok(String::new())
        }
        "help-metadata"=>{crate::help_catalog::set_host_metadata(argument)?;endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.refresh_help_metadata(cx));Ok(String::new())}
        "help"=>endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.help_command(argument,cx)),
        "examples" => serde_json::to_string(&endpoint.examples).map_err(|e| e.to_string()),
        "example" | "message" => {
            if action=="example"{if let Some(workspace)=endpoint.workspace.upgrade(){workspace.update(cx,|w,cx|w.leave_help(cx));}}
            editor.read(cx).host_bridge.dispatch(action, argument)?;
            Ok("accepted".into())
        }
        _ => editor.update(cx, |editor, cx| editor.command(action, argument, cx)),
    }
}
