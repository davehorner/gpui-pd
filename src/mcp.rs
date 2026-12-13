//! Optional localhost MCP adapter. Requests are executed by the GPUI thread.
use rmcp::{
    ServerHandler, handler::server::wrapper::Parameters, model::*, schemars, tool, tool_handler,
    tool_router,
};
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::{mpsc, oneshot};

pub(crate) struct Request {
    pub workspace: String,
    pub action: String,
    pub argument: String,
    pub reply: oneshot::Sender<Result<String, String>>,
}
static QUEUE: OnceLock<Mutex<mpsc::Receiver<Request>>> = OnceLock::new();
static ADDRESS: OnceLock<std::net::SocketAddr> = OnceLock::new();
pub(crate) fn endpoint() -> Option<std::net::SocketAddr> { ADDRESS.get().copied() }
pub(crate) fn drain(mut execute: impl FnMut(&str, &str, &str) -> Result<String, String>) {
    let Some(queue) = QUEUE.get() else { return };
    let mut queue = queue.lock().unwrap();
    drain_queue(&mut queue, &mut execute);
}
fn drain_queue(
    queue: &mut mpsc::Receiver<Request>,
    execute: &mut impl FnMut(&str, &str, &str) -> Result<String, String>,
) {
    for _ in 0..8 {
        let Ok(request) = queue.try_recv() else { break };
        // A timed-out or cancelled request must never mutate the editor later.
        if !request.reply.is_closed() {
            let result = execute(&request.workspace, &request.action, &request.argument);
            let _ = request.reply.send(result);
        }
    }
}
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct Command {
    /// Mounted shell workspace ID (for example help or tutorial). Use list_workspaces first.
    workspace: String,
    action: Action,
    /// Argument as text. For message and editor mutations, supply JSON matching the editor command API.
    #[serde(default)]
    argument: String,
}
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
enum Action {
    Javascript,
    Chrome,
    CanvasView,
    CanvasPan,
    Help,
    Controls,
    Interact,
    RecordInteractions,
    ClearInteractions,
    InteractionLog,
    Examples,
    Title,
    Source,
    Current,
    Snapshot,
    Selection,
    Meters,
    Console,
    ClearConsole,
    Levels,
    Example,
    Start,
    Stop,
    Message,
    Volume,
    Mute,
    Load,
    Add,
    Connect,
    Disconnect,
    Select,
    Delete,
    Undo,
    Redo,
    Enter,
    Parent,
}
impl Action {
    fn name(&self) -> String {
        // Serialize through the same kebab-case representation used in the schema.
        match self {
            Self::CanvasView=>"canvas-view".into(),
            Self::CanvasPan=>"canvas-pan".into(),
            Self::ClearConsole => "clear-console".into(),
            Self::RecordInteractions=>"record-interactions".into(),
            Self::ClearInteractions=>"clear-interactions".into(),
            Self::InteractionLog=>"interaction-log".into(),
            _ => format!("{self:?}").to_ascii_lowercase(),
        }
    }
}
#[derive(Clone)]
struct PdServer {
    sender: mpsc::Sender<Request>,
    hub: crate::mcp_remote::Hub,
    local: bool,
}
impl PdServer {
    async fn request(&self, workspace: String, action: String, argument: String) -> CallToolResult {
        if argument.len() > 1024 * 1024 {
            return CallToolResult::error(vec![ContentBlock::text("Argument exceeds 1 MiB")]);
        }
        if action == "workspaces" {
            let mut entries = self.hub.workspaces();
            if self.local {
                let result = self.local_request(workspace, action, argument).await;
                if !result.is_error.unwrap_or(false) {
                    if let Some(text) = result.content.first().and_then(ContentBlock::as_text) {
                        if let Ok(mut local) =
                            serde_json::from_str::<Vec<serde_json::Value>>(&text.text)
                        {
                            entries.append(&mut local);
                        }
                    }
                }
            }
            return CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string(&entries).unwrap(),
            )]);
        }
        let sender = if let Some(id) = workspace.strip_prefix("remote/") {
            let Some(sender) = self.hub.sender(id) else {
                return CallToolResult::error(vec![ContentBlock::text("Browser is not connected")]);
            };
            sender
        } else if self.local {
            self.sender.clone()
        } else {
            return CallToolResult::error(vec![ContentBlock::text("Unknown workspace")]);
        };
        Self::send_request(&sender, workspace, action, argument).await
    }
    async fn local_request(
        &self,
        workspace: String,
        action: String,
        argument: String,
    ) -> CallToolResult {
        Self::send_request(&self.sender, workspace, action, argument).await
    }
    async fn send_request(
        sender: &mpsc::Sender<Request>,
        workspace: String,
        action: String,
        argument: String,
    ) -> CallToolResult {
        let (reply, receive) = oneshot::channel();
        if sender
            .try_send(Request {
                workspace,
                action,
                argument,
                reply,
            })
            .is_err()
        {
            return CallToolResult::error(vec![ContentBlock::text(
                "Editor request queue is full or closed",
            )]);
        }
        let result = tokio::time::timeout(std::time::Duration::from_secs(5), receive).await;
        match result {
            Ok(Ok(Ok(value))) => CallToolResult::success(vec![ContentBlock::text(value)]),
            Ok(Ok(Err(error))) => CallToolResult::error(vec![ContentBlock::text(error)]),
            _ => CallToolResult::error(vec![ContentBlock::text(
                "Editor unavailable or request timed out",
            )]),
        }
    }
}
#[tool_router]
impl PdServer {
    #[tool(description = "List mounted Pd shell workspaces and their readiness.")]
    async fn list_workspaces(&self) -> CallToolResult {
        self.request(String::new(), "workspaces".into(), String::new())
            .await
    }
    #[tool(
        description = "Inspect or control the running Pd editor. help takes JSON with action state/filter/catalog/open/next/previous/play/pause/back/duration; filter accepts query/library/sound/status/controls/console/interaction/platform/files, open takes id, duration takes seconds. examples lists bundled IDs; example opens an ID asynchronously. Poll title/current/console afterward. current and snapshot expose objects/connections/arrays; meters and levels expose audio feedback. volume is 0..1, mute is true/false. start/stop control DSP. message takes {receiver,selector,values}. Structural actions use the same API as the JavaScript editor."
    )]
    async fn pd_command(&self, Parameters(command): Parameters<Command>) -> CallToolResult {
        self.request(command.workspace, command.action.name(), command.argument)
            .await
    }
}
#[tool_handler]
impl ServerHandler for PdServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("gpui-pd", env!("CARGO_PKG_VERSION")))
    }
}
/// Start only when explicitly enabled with GPUI_PD_MCP_PORT (0 selects a free port).
pub(crate) fn start_from_env() -> Result<(), String> {
    let Some(port) = std::env::var_os("GPUI_PD_MCP_PORT") else {
        return Ok(());
    };
    let port: u16 = port
        .to_str()
        .ok_or("Invalid MCP port")?
        .parse()
        .map_err(|_| "GPUI_PD_MCP_PORT must be 0..65535")?;
    start(port, std::env::var("GPUI_PD_MCP_BRIDGE_TOKEN").ok(), true).map(|_| ())
}
pub(crate) fn start(
    port: u16,
    token: Option<String>,
    local: bool,
) -> Result<std::net::SocketAddr, String> {
    let hub = crate::mcp_remote::Hub::new(token)?;
    let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port))
        .map_err(|e| e.to_string())?;
    let address = listener.local_addr().map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let (sender, receiver) = mpsc::channel(64);
    QUEUE
        .set(Mutex::new(receiver))
        .map_err(|_| "MCP already started")?;
    std::thread::Builder::new()
        .name("pd-mcp".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("MCP runtime");
            runtime.block_on(async move {
                use rmcp::transport::streamable_http_server::{
                    StreamableHttpServerConfig, StreamableHttpService,
                    session::local::LocalSessionManager,
                };
                let config = StreamableHttpServerConfig::default().enforce_origin_validation();
                let server_hub = hub.clone();
                let service = StreamableHttpService::new(
                    move || {
                        Ok(PdServer {
                            sender: sender.clone(),
                            hub: server_hub.clone(),
                            local,
                        })
                    },
                    Arc::new(LocalSessionManager::default()),
                    config,
                );
                let app = axum::Router::new()
                    .route(
                        "/bridge/{id}",
                        axum::routing::get(crate::mcp_remote::upgrade),
                    )
                    .with_state(hub)
                    .nest_service("/mcp", service);
                eprintln!("gpui-pd MCP: http://{address}/mcp");
                if let Err(error) =
                    axum::serve(tokio::net::TcpListener::from_std(listener).unwrap(), app).await
                {
                    eprintln!("MCP stopped: {error}");
                }
            });
        })
        .map_err(|e| e.to_string())?;
    let _=ADDRESS.set(address);
    if let Some(path)=std::env::var_os("GPUI_PD_MCP_INFO_FILE") {
        let info=serde_json::json!({"url":format!("http://{address}/mcp"),"pid":std::process::id(),"version":env!("CARGO_PKG_VERSION")});
        if let Err(error)=std::fs::write(path,format!("{info}\n")){eprintln!("Could not write MCP endpoint info: {error}");}
    }
    Ok(address)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tool_schema_and_router_match_commands() {
        let (sender, _) = mpsc::channel(1);
        let _server = PdServer {
            sender,
            hub: crate::mcp_remote::Hub::new(None).unwrap(),
            local: true,
        };
        let router = PdServer::tool_router();
        assert!(router.has_route("pd_command"));
        assert!(router.has_route("list_workspaces"));
        assert!(
            serde_json::from_str::<Command>(r#"{"workspace":"help","action":"shell-exec"}"#)
                .is_err()
        );
        let command: Command =
            serde_json::from_str(r#"{"workspace":"help","action":"clear-console"}"#).unwrap();
        assert_eq!(command.action.name(), "clear-console");
        for (action,name) in [("canvas-view","canvas-view"),("chrome","chrome")]{let command:Command=serde_json::from_value(serde_json::json!({"workspace":"editor","action":action})).unwrap();assert_eq!(command.action.name(),name);}
    }
}

#[cfg(test)]
mod queue_tests {
    use super::*;
    #[test]
    fn abandoned_requests_are_skipped_and_ticks_are_bounded() {
        let (sender, mut queue) = mpsc::channel(64);
        let mut replies = Vec::new();
        for index in 0..64 {
            let (reply, receive) = oneshot::channel();
            sender
                .try_send(Request {
                    workspace: "test".into(),
                    action: "volume".into(),
                    argument: index.to_string(),
                    reply,
                })
                .unwrap();
            if index != 0 {
                replies.push(receive);
            }
        }
        let (reply, _receive) = oneshot::channel();
        assert!(
            sender
                .try_send(Request {
                    workspace: "test".into(),
                    action: "stop".into(),
                    argument: String::new(),
                    reply
                })
                .is_err()
        );
        let mut executed = Vec::new();
        drain_queue(&mut queue, &mut |_, _, argument| {
            executed.push(argument.to_owned());
            Ok("ok".into())
        });
        assert_eq!(executed, (1..8).map(|v| v.to_string()).collect::<Vec<_>>());
        assert_eq!(queue.len(), 56);
        assert_eq!(replies[0].try_recv().unwrap().unwrap(), "ok");
    }
}
