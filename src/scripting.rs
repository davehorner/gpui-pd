//! Native GPUI Shell host. The web build uses the explicit browser JS bridge.
use crate::editor::Editor;
use gpui_kit::*;
use gpui_shell::{HostError, HostModule, HostValue, ShellRoot, ShellRuntime};
use std::rc::Rc;

pub fn init(
    _editor: Entity<Editor>,
    window: &mut Window,
    cx: &mut App,
) -> (Rc<ShellRuntime>, Entity<ShellRoot>) {
    let components = gpui_shell::components::components().expect("Build Shell component catalog");
    gpui_shell::init_with_components(cx, &components);
    gpui_shell::export_module(
        HostModule::new("pd")
            .declarations("export function command(name: string, argument: string): string;")
            .function("command", move |args| {
                let name = args.string(0)?.to_owned();
                let argument = args.string(1)?.to_owned();
                gpui_shell::with_current_app(|cx| {
                    crate::control::execute("editor",&name,&argument,cx)
                })
                .ok_or_else(|| HostError::new("No active editor context"))?
                .map(HostValue::from)
                .map_err(HostError::new)
            }),
    )
    .expect("Register pd scripting module");
    let runtime = ShellRuntime::new_with_components(cx, components).expect("Initialize GPUI Shell");
    let root = runtime.load(
        std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/pd-shell")),
        window,
        cx,
    );
    if let Ok(watcher) = runtime.watch(&root, window, cx) {
        watcher.forget();
    }
    (runtime, root)
}
