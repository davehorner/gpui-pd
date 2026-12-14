//! One lazy Codex conversation per authorized remote connection. No credentials
//! leave the desktop, and all tool requests are pinned to this socket generation.
use crate::{codex_chat::Chat, mcp::editor_request};
use serde_json::{Value,json};
use std::time::Duration;
fn command(options:Value)->Result<String,String>{editor_request("assistant",&options.to_string())}
pub(crate) fn start(hub:crate::mcp_remote::Hub,id:String,generation:uuid::Uuid){
    std::thread::spawn(move||{
        let workspace=format!("remote/{id}");
        crate::mcp::request_scope(workspace.clone(),Some(generation));
        if std::env::var("GPUI_PD_DISABLE_MODEL").as_deref()==Ok("1"){
            let _=command(json!({"action":"host-status","reply":"Offline assist playback - model disabled"}));
            return;
        }
        let chat=Chat::for_workspace(workspace,Some(generation));
        // Never replay work queued before this connection was established.
        if let Ok(text)=command(json!({"action":"poll"})) {
            if let Ok(value)=serde_json::from_str::<Value>(&text){
                for request in value["requests"].as_array().into_iter().flatten().filter(|r|r["status"]=="waiting"){
                    let _=command(json!({"action":"cancel","id":request["id"]}));
                }
            }
        }
        let _=command(json!({"action":"host-status","reply":"Desktop assistant ready - ChatGPT sign-in"}));
        let mut active:Option<u64>=None;
        let mut published=String::new();
        let mut host_status=String::new();
        while hub.sender_for(&id,Some(generation)).is_some(){
            let Ok(text)=command(json!({"action":"poll"}))else{std::thread::sleep(Duration::from_millis(250));continue};
            let Ok(inbox)=serde_json::from_str::<Value>(&text)else{break};
            let requests=inbox["requests"].as_array().cloned().unwrap_or_default();
            if let Some(request_id)=active {
                if !requests.iter().any(|r|r["id"]==request_id&&r["status"]=="waiting"){
                    chat.stop();let _=editor_request("assistant-stop","");active=None;
                }else{
                    let (running,status,reply)={
                        let state=chat.state.lock().unwrap();
                        (state.running,state.status.clone(),state.messages.iter().rev().find(|m|m.role=="assistant").map(|m|m.content.clone()).unwrap_or_default())
                    };
                    if status!=host_status{let _=command(json!({"action":"host-status","reply":status}));host_status=status.clone();}
                    if !running {
                        let reply=if reply.trim().is_empty(){status}else{reply};
                        let _=command(json!({"action":"reply","id":request_id,"reply":reply}));active=None;
                    }else if reply!=published {
                        if command(json!({"action":"progress","id":request_id,"reply":reply})).is_err(){chat.stop();}
                        published=reply;
                    }
                }
            }else if !chat.state.lock().unwrap().running {
                if let Some(request)=requests.iter().find(|r|r["status"]=="waiting"){
                    if let (Some(id),Some(prompt))=(request["id"].as_u64(),request["prompt"].as_str()){
                        match chat.send_remote(prompt.into(),id){
                            Ok(())=>{active=Some(id);published.clear();},
                            Err(error)=>{let _=command(json!({"action":"reply","id":id,"reply":error}));}
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        chat.stop();
    });
}
