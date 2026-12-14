//! Token-authorized browser sessions sharing the native MCP endpoint.
use crate::mcp::Request;
use axum::{
    extract::{
        Path, Query, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use futures_util::{SinkExt, StreamExt};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
use tokio::sync::mpsc;
#[derive(Clone)]
pub(crate) struct Hub {
    token: Option<Arc<str>>,
    sessions: Arc<Mutex<BTreeMap<String, Remote>>>,
}
struct Remote {
    generation: uuid::Uuid,
    sender: mpsc::Sender<Request>,
}
impl Hub {
    pub fn new(token: Option<String>) -> Result<Self, String> {
        if token.as_ref().is_some_and(|token| token.len() < 32) {
            return Err("Bridge token must have at least 32 characters".into());
        }
        Ok(Self {
            token: token.map(Arc::from),
            sessions: Default::default(),
        })
    }
    pub fn workspaces(&self) -> Vec<serde_json::Value> {
        self.sessions.lock().unwrap().keys().map(|id|serde_json::json!({"id":format!("remote/{id}"),"ready":true,"platform":"browser"})).collect()
    }
    pub(crate) fn sender_for(&self,id:&str,generation:Option<uuid::Uuid>)->Option<mpsc::Sender<Request>>{
        self.sessions.lock().unwrap().get(id).filter(|s|generation.is_none_or(|g|g==s.generation)).map(|s|s.sender.clone())
    }
    pub fn sender(&self, id: &str) -> Option<mpsc::Sender<Request>> {
        self.sessions
            .lock()
            .unwrap()
            .get(id)
            .map(|session| session.sender.clone())
    }
}
#[derive(serde::Deserialize)]
pub(crate) struct Auth {
    token: String,
}
pub(crate) async fn upgrade(
    State(hub): State<Hub>,
    Path(id): Path<String>,
    Query(auth): Query<Auth>,
    ws: WebSocketUpgrade,
) -> Response {
    if !valid_id(&id) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if hub.token.as_deref() != Some(auth.token.as_str()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let (sender, receiver) = mpsc::channel(64);
    let generation = uuid::Uuid::new_v4();
    {
        let mut sessions = hub.sessions.lock().unwrap();
        if sessions.contains_key(&id) {
            return StatusCode::CONFLICT.into_response();
        }
        if sessions.len() >= 32 {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        sessions.insert(id.clone(), Remote { generation, sender });
    }
    let failed_hub = hub.clone();
    let failed_id = id.clone();
    ws.on_failed_upgrade(move |_| remove_session(&failed_hub, &failed_id, generation))
        .max_message_size(4 * 1024 * 1024)
        .on_upgrade(move |socket| serve(socket, hub, id, generation, receiver))
        .into_response()
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
}
async fn serve(
    socket: WebSocket,
    hub: Hub,
    id: String,
    generation: uuid::Uuid,
    mut requests: mpsc::Receiver<Request>,
) {
    crate::remote_assistant::start(hub.clone(),id.clone(),generation);
    let (mut outgoing, mut incoming) = socket.split();
    let mut pending =
        BTreeMap::<String, tokio::sync::oneshot::Sender<Result<String, String>>>::new();
    let mut heartbeat = tokio::time::interval(std::time::Duration::from_secs(10));
    let mut seen = std::time::Instant::now();
    loop {
        pending.retain(|_, reply| !reply.is_closed());
        tokio::select! {
            _=heartbeat.tick()=>{
                if seen.elapsed()>std::time::Duration::from_secs(30){break;}
                if outgoing.send(Message::Ping(Vec::new().into())).await.is_err(){break;}
            }

            request=requests.recv()=>{
                let Some(request)=request else {break};
                if request.reply.is_closed(){continue;}
                if pending.len()>=64{let _=request.reply.send(Err("Browser request limit reached".into()));continue;}
                let request_id=uuid::Uuid::new_v4().to_string();
                let expires=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis()+4500;
                let value=serde_json::json!({"id":request_id,"action":request.action,"argument":request.argument,"expiresAt":expires});
                pending.insert(request_id,request.reply);
                if outgoing.send(Message::Text(value.to_string().into())).await.is_err(){break;}
            }
            frame=incoming.next()=>{
                seen=std::time::Instant::now();
                match frame {
                    Some(Ok(Message::Text(text)))=>{
                        let Ok(value)=serde_json::from_str::<serde_json::Value>(&text) else {break};
                        let Some(reply)=value["id"].as_str().and_then(|id|pending.remove(id)) else {continue};
                        let result=if let Some(error)=value["error"].as_str(){Err(error.to_owned())}else if let Some(result)=value["result"].as_str(){Ok(result.to_owned())}else{Err("Invalid browser response".into())};
                        let _=reply.send(result);
                    }
                    Some(Ok(Message::Ping(data)))=>{if outgoing.send(Message::Pong(data)).await.is_err(){break;}}
                    Some(Ok(Message::Pong(_)))=>{},
                    _=>break,
                }
            }
        }
    }
    for (_, reply) in pending {
        let _ = reply.send(Err("Browser disconnected".into()));
    }
    remove_session(&hub, &id, generation);
}
fn remove_session(hub: &Hub, id: &str, generation: uuid::Uuid) {
    let mut sessions = hub.sessions.lock().unwrap();
    if sessions
        .get(id)
        .is_some_and(|session| session.generation == generation)
    {
        sessions.remove(id);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_and_tokens_are_bounded() {
        assert!(valid_id("phone_1"));
        for id in ["", "../editor", "a/b"] {
            assert!(!valid_id(id));
        }
        assert!(Hub::new(Some("short".into())).is_err());
        assert!(Hub::new(None).unwrap().workspaces().is_empty());
    }
}
