//! Application-thread control registry shared by native and WASM hosts.
use gpui_kit::*;
use std::{cell::RefCell, collections::BTreeMap};
#[derive(Clone)]
struct Endpoint {
    window:AnyWindowHandle,
    workspace:WeakEntity<crate::Workspace>,
    editor: WeakEntity<crate::Editor>,
    examples: Vec<crate::library::Example>,
    assist:std::rc::Rc<RefCell<crate::assist::Session>>,
}
thread_local! { static ENDPOINTS: RefCell<BTreeMap<String,Endpoint>>=RefCell::new(BTreeMap::new()); }
pub(crate) fn activate_editor(editor:&Entity<crate::Editor>){ENDPOINTS.with(|entries|{for entry in entries.borrow_mut().values_mut(){entry.editor=editor.downgrade();}});crate::set_active_editor(editor);}
pub(crate) fn pane_command(key:u64,command:&str,argument:&str,cx:&mut App)->Result<String,String>{let workspace=ENDPOINTS.with(|entries|entries.borrow().get("editor").and_then(|e|e.workspace.upgrade())).ok_or("Workspace closed")?;let editor=workspace.update(cx,|w,cx|w.pane_event_target(key,command,argument,cx))?;if let Some(editor)=editor{editor.update(cx,|e,cx|e.command(command,argument,cx))}else{Ok(String::new())}}
pub(crate) fn register(editor: &Entity<crate::Editor>, examples: &[crate::library::Example], workspace:WeakEntity<crate::Workspace>,window:AnyWindowHandle) {
    ENDPOINTS.with(|entries| {
        entries.borrow_mut().insert(
            "editor".into(),
            Endpoint {
                window,
                workspace,
                editor: editor.downgrade(),
                examples: examples.to_vec(),
                assist:Default::default(),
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
    if action=="document-command"{
        let request:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;
        let document=request["document"].as_u64().ok_or("Document pane key required")?;
        let action=request["action"].as_str().ok_or("Document action required")?;
        if !matches!(action,"audio-route"|"current"|"source"|"controls"|"console"|"levels"|"canvas-view"|"agent-pointer"|"agent-reference"|"agent-wire"|"wire-geometry"|"add"|"edit-object"|"connect"|"disconnect"|"select"|"selection"|"delete"|"interact"|"enter"|"parent"|"undo"|"redo"|"title"|"capture-view"|"screenshot"|"narrate"|"speech"|"narration-comment"|"thinking-comment"|"progress-comment"|"tour-comment"|"assist-target"){return Err("This action is workspace-wide; use the workspace command".into());}
        return execute(&format!("{id}/pane/{document}"),action,request["argument"].as_str().unwrap_or(""),cx);
    }
    let (base,pane)=if let Some((base,key))=id.rsplit_once("/pane/"){(base,Some(key.parse::<u64>().map_err(|_|"Invalid document pane key")?))}else{(id,None)};
    let mut endpoint = ENDPOINTS
        .with(|entries| entries.borrow().get(base).cloned())
        .ok_or("Unknown workspace")?;
    if let Some(key)=pane{
        let workspace=endpoint.workspace.upgrade().ok_or("Workspace closed")?;
        endpoint.editor=workspace.update(cx,|w,cx|w.assistant_document_target(key,cx))?.downgrade();
    }
    if let Some(key)=pane{if action=="agent-pointer"&&!argument.is_empty()&&argument!="state"{endpoint.workspace.upgrade().ok_or("Workspace closed")?.read(cx).assistant_pointer_slot(key,cx)?;}}
    if action=="audio-route"{
        let workspace=endpoint.workspace.upgrade().ok_or("Workspace closed")?;let document=pane.unwrap_or_else(||workspace.read(cx).split_active());
        let mut request:serde_json::Value=if argument.is_empty(){serde_json::json!({"action":"routing"})}else{serde_json::from_str(argument).map_err(|e|e.to_string())?};
        if !request.is_object()||request["document"].as_u64().is_some_and(|key|key!=document)||request["from"].as_u64().is_some_and(|key|key!=document){return Err("Audio routes may only change this document's output".into());}
        if !matches!(request["action"].as_str().unwrap_or("connect"),"connect"|"disconnect"|"routing"){return Err("Use connect, disconnect or routing".into());}
        if request.get("action").is_none(){request["action"]="connect".into();}request["document"]=document.into();
        return endpoint.window.update(cx,|_,window,cx|workspace.update(cx,|w,cx|w.session_command(&request.to_string(),window,cx))).map_err(|e|e.to_string())?;
    }
    let editor = endpoint.editor.upgrade().ok_or("Editor has closed")?;
    if action=="assist" {return assist_command(id,&endpoint,argument,cx)}
    let spoken=if action=="narrate"{Some(argument.to_owned())}else if action=="speech"{serde_json::from_str::<serde_json::Value>(argument).ok().filter(|v|v["action"]=="speak").and_then(|v|v["text"].as_str().map(str::to_owned))}else{None};
    if let Some(text)=spoken.filter(|s|!s.trim().is_empty()){execute(id,"narration-comment",&text,cx)?;}
    let result=match action {
        "new"|"load"=>{if let Some(workspace)=endpoint.workspace.upgrade(){workspace.update(cx,|w,cx|w.leave_help(cx));}editor.update(cx,|e,cx|e.command(if action=="load"{"document-open"}else{"new"},argument,cx))},
        "documents"=>{if !argument.is_empty(){let request:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;if matches!(request["action"].as_str(),Some("open"|"select"|"close")){if let Some(workspace)=endpoint.workspace.upgrade(){workspace.update(cx,|w,cx|w.leave_help(cx));}}}editor.update(cx,|e,cx|e.command("documents",argument,cx))},
        "speech"=>{let result=crate::speech::command_for(&editor.read(cx).speech_channel(),argument);if let Some(w)=endpoint.workspace.upgrade(){w.update(cx,|_,cx|cx.notify());}result},
        "narrate"=>crate::speech::command_for(&editor.read(cx).speech_channel(),&serde_json::json!({"action":"speak","text":argument}).to_string()),
        "assistant-stop"=>{execute(id,"progress-comment","",cx)?;execute(id,"thinking-comment","false",cx)?;execute(id,"narration-comment","",cx)?;endpoint.assist.borrow_mut().stop();endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.stop_assistant(cx));Ok("stopped".into())},
        "user-pointer"=>endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.user_pointer_command(argument,cx)),
        "progress-comment"|"thinking-comment" if pane.is_none()=>endpoint.workspace.upgrade().ok_or("Workspace closed")?.update(cx,|w,cx|w.assistant_annotation(action,argument,cx)),
        "agent-pointer" if pane.is_some()=>{
            let argument=if argument.is_empty()||argument=="state"{argument.to_owned()}else{let mut value:serde_json::Value=serde_json::from_str(argument).map_err(|e|e.to_string())?;if value["space"].as_str().is_some_and(|s|s!="canvas"){return Err("A document pointer uses canvas space; workspace navigation belongs to the coordinator".into());}value.as_object_mut().ok_or("Expected pointer options")?.remove("space");value.to_string()};
            let result=editor.update(cx,|e,cx|e.command(action,&argument,cx))?;let mut value:serde_json::Value=serde_json::from_str(&result).map_err(|e|e.to_string())?;value["document"]=pane.unwrap().into();value["space"]="canvas".into();Ok(value.to_string())
        },
        "agent-pointer"=>endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.agent_pointer_command(argument,cx)),
        "menu"=>{let workspace=endpoint.workspace.upgrade().ok_or("Workspace closed")?;endpoint.window.update(cx,|_,window,cx|workspace.update(cx,|w,cx|w.menu_command(argument,window,cx))).map_err(|e|e.to_string())?},
        "catalog"=>endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.catalog_command(argument,cx)),
        "capture-view"=>{let visible=endpoint.workspace.upgrade().ok_or("Workspace has closed")?.read(cx).document_view_visible(cx);let view=editor.update(cx,|editor,cx|editor.command("canvas-view","",cx))?;let mut view:serde_json::Value=serde_json::from_str(&view).map_err(|e|e.to_string())?;view["document_visible"]=visible.into();Ok(view.to_string())},
        "screenshot"=>{
            let options:serde_json::Value=if argument.is_empty(){serde_json::json!({})}else{serde_json::from_str(argument).map_err(|e|e.to_string())?};
            if options["target"]!="window"&&!endpoint.workspace.upgrade().ok_or("Workspace has closed")?.read(cx).document_view_visible(cx){return Err("The Pd document is hidden by the catalog; use target window or open a patch first".into());}
            #[cfg(all(feature="mcp",not(target_family="wasm")))]
            {return endpoint.window.update(cx,|_,window,cx|{let arena=window.draw(cx);arena.clear(cx);window.refresh();let view=editor.update(cx,|editor,cx|editor.command("canvas-view","",cx))?;crate::capture::capture(window,serde_json::from_str(&view).map_err(|e|e.to_string())?,argument)}).map_err(|e|e.to_string())?;}
            #[cfg(not(all(feature="mcp",not(target_family="wasm"))))]
            {Err("Use the browser screenshot host bridge, or enable native mcp screenshot support".into())}
        },
        "tour-comment" if pane.is_some()=>editor.update(cx,|e,cx|e.command(action,argument,cx)),
        "tour-comment"=>{let w=endpoint.workspace.upgrade().ok_or("Workspace closed")?;let target=w.read(cx).assistant_panel.read(cx).conversation_target();target.update(cx,|e,cx|e.command(action,argument,cx))},
        "group"=>{let workspace=endpoint.workspace.upgrade().ok_or("Workspace closed")?;endpoint.window.update(cx,|_,window,cx|workspace.update(cx,|w,cx|w.group_command(argument,window,cx))).map_err(|e|e.to_string())?},
        "arrangement"=>{let workspace=endpoint.workspace.upgrade().ok_or("Workspace closed")?;endpoint.window.update(cx,|_,window,cx|workspace.update(cx,|w,cx|w.arrangement_command(argument,window,cx))).map_err(|e|e.to_string())?},
        "session"=>{let workspace=endpoint.workspace.upgrade().ok_or("Workspace closed")?;endpoint.window.update(cx,|_,window,cx|workspace.update(cx,|w,cx|w.session_command(argument,window,cx))).map_err(|e|e.to_string())?},
        "split-view"=>{let workspace=endpoint.workspace.upgrade().ok_or("Workspace closed")?;endpoint.window.update(cx,|_,window,cx|workspace.update(cx,|w,cx|w.split_command(argument,window,cx))).map_err(|e|e.to_string())?},
        "source-line"=>endpoint.workspace.upgrade().ok_or("Workspace closed")?.update(cx,|w,cx|w.source_line_command(argument,cx)),
        "assist-caption"=>endpoint.workspace.upgrade().ok_or("Workspace closed")?.update(cx,|w,cx|w.assist_caption(argument,cx)),
        "assistant"=>endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.assistant_command(argument,cx)),
        "mcp-connection"=>endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.mcp_connection(argument,cx)),
        "javascript"=>endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.javascript_command(argument,cx)),
        "fullscreen"|"fullscreen_controls"=>{
            let value:serde_json::Value=if argument.is_empty(){serde_json::Value::Null}else{serde_json::from_str(argument).map_err(|e|e.to_string())?};
            let enabled=if argument.is_empty(){None}else{Some(value.as_bool().or_else(||value.get("enabled").and_then(|v|v.as_bool())).ok_or("fullscreen expects a boolean or {enabled:boolean,fullscreen_controls?:boolean}")?)};
            let controls=value.get("fullscreen_controls").map(|v|v.as_bool().ok_or("fullscreen_controls must be boolean")).transpose()?;
            let workspace=endpoint.workspace.upgrade().ok_or("Workspace has closed")?;
            endpoint.window.update(cx,|_,window,cx|workspace.update(cx,|w,cx|{
                if enabled.is_some(){w.window_mode.fullscreen_controls=controls.unwrap_or(action=="fullscreen_controls");w.window_mode.control_menu=None;}
                if enabled.is_some_and(|v|v!=window.is_fullscreen()){window.toggle_fullscreen();}cx.notify();
                serde_json::json!({"enabled":window.is_fullscreen(),"fullscreen_controls":w.window_mode.fullscreen_controls,"backend":"native"}).to_string()
            })).map_err(|e|e.to_string())
        },
        "fullwindow"|"chrome"=>{
            let workspace=endpoint.workspace.upgrade().ok_or("Workspace has closed")?;
            endpoint.window.update(cx,|_,window,cx|workspace.update(cx,|w,cx|if action=="fullwindow"{w.fullwindow_command(argument,window,cx)}else{w.chrome_command(argument,window,cx)})).map_err(|e|e.to_string())?
        },
        "sidebar"=>endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.sidebar_command(argument,cx)),
        "status"=>endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.status_command(argument,cx)),
        "dock"=>endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.dock_command(argument,cx)),
        "help-examples"=>{crate::library::set_help_examples(serde_json::from_str(argument).map_err(|e|e.to_string())?);Ok(String::new())}
        "help-metadata"=>{crate::help_catalog::set_host_metadata(argument)?;endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.refresh_help_metadata(cx));Ok(String::new())}
        "help"=>endpoint.workspace.upgrade().ok_or("Workspace has closed")?.update(cx,|w,cx|w.help_command(argument,cx)),
        "examples" => serde_json::to_string(&endpoint.examples).map_err(|e| e.to_string()),
        "example" | "message" => {
            if action=="example"{if let Some(workspace)=endpoint.workspace.upgrade(){workspace.update(cx,|w,cx|w.leave_help(cx));}}
            editor.read(cx).host_bridge.dispatch(action, argument)?;
            Ok("accepted".into())
        }
        _ => editor.update(cx, |editor, cx| editor.command(action, argument, cx)),
    };
    if result.is_ok(){let mut session=endpoint.assist.borrow_mut();if action=="user-pointer"&&!argument.is_empty()&&argument!="state"{session.user_activity();}if let Some(document)=pane{let speech=if action=="speech"{serde_json::from_str::<serde_json::Value>(argument).ok().zip(result.as_ref().ok().and_then(|r|serde_json::from_str::<serde_json::Value>(r).ok())).filter(|(v,_)|v["action"]=="speak").map(|(mut options,state)|{options["voice"]=state["voice"].clone();options["profile"]=state["profile"].clone();options.to_string()})}else{None};session.capture("document-command",&serde_json::json!({"document":document,"action":action,"argument":speech.as_deref().unwrap_or(argument)}).to_string());}else{let speech=if action=="speech"{serde_json::from_str::<serde_json::Value>(argument).ok().zip(result.as_ref().ok().and_then(|r|serde_json::from_str::<serde_json::Value>(r).ok())).filter(|(v,_)|v["action"]=="speak").map(|(mut options,state)|{options["voice"]=state["voice"].clone();options["profile"]=state["profile"].clone();options.to_string()})}else{None};session.capture(action,speech.as_deref().unwrap_or(argument));}}
    result
}
pub(crate) fn capture_user_pointer(editor:gpui_kit::EntityId,argument:&str){ENDPOINTS.with(|entries|{let mut seen=std::collections::BTreeSet::new();for entry in entries.borrow().values(){if entry.editor.entity_id()==editor&&seen.insert(std::rc::Rc::as_ptr(&entry.assist) as usize){let mut session=entry.assist.borrow_mut();session.user_activity();session.capture("user-pointer",argument);}}});}
pub(crate) fn capture_input(editor:gpui_kit::EntityId,kind:&str){ENDPOINTS.with(|entries|{let mut seen=std::collections::BTreeSet::new();for entry in entries.borrow().values(){if entry.editor.entity_id()==editor&&seen.insert(std::rc::Rc::as_ptr(&entry.assist) as usize){entry.assist.borrow_mut().input_activity(kind);}}});}
pub(crate) fn assist_status()->serde_json::Value {ENDPOINTS.with(|e|e.borrow().get("editor").map(|e|e.assist.borrow().status()).unwrap_or_else(||serde_json::json!({})))}
pub(crate) fn assist_stop(){ENDPOINTS.with(|e|{if let Some(e)=e.borrow().get("editor"){e.assist.borrow_mut().stop();}})}
fn assist_command(id:&str,endpoint:&Endpoint,argument:&str,cx:&mut App)->Result<String,String>{
    let value:serde_json::Value=if argument.is_empty(){serde_json::json!({})}else{serde_json::from_str(argument).map_err(|e|e.to_string())?};
    let action=value["action"].as_str().unwrap_or("status");
    match action {
        "configure"=>{let assets=crate::assist_assets::parse(&value["assists"])?;endpoint.workspace.upgrade().ok_or("Workspace closed")?.update(cx,|w,cx|{w.assist_assets=assets;cx.notify();});},
        "asset"=>{
            let asset_id=value["id"].as_str().ok_or("Assist id is required")?;
            let asset=endpoint.workspace.upgrade().ok_or("Workspace closed")?.read(cx).assist_assets.iter().find(|a|a.id==asset_id).cloned().ok_or("Unknown configured assist")?;
            let play=value["play"].as_bool().unwrap_or(false);
            #[cfg(not(target_family="wasm"))]
            {
                let bytes=endpoint.editor.upgrade().ok_or("Editor closed")?.read(cx).host_bridge.assist_asset_bytes(&asset.file).ok_or("Bundled assist asset is unavailable")?;
                let recording:serde_json::Value=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
                assist_command(id,endpoint,&serde_json::json!({"action":"load","recording":recording}).to_string(),cx)?;
                if play{return assist_command(id,endpoint,"{\"action\":\"play\"}",cx)}
            }
            #[cfg(target_family="wasm")]
            endpoint.editor.upgrade().ok_or("Editor closed")?.read(cx).host_bridge.dispatch("assist-asset",&serde_json::json!({"file":asset.file,"play":play}).to_string())?;
        },
        "status"=>{},
        "model-wait"=>{let waiting=value["waiting"].as_bool().ok_or("waiting must be true or false")?;endpoint.assist.borrow_mut().model_wait(waiting);execute(id,"thinking-comment",&waiting.to_string(),cx)?;},
        "save"|"open"=>{
            let data=if action=="save" {assist_command(id,endpoint,"{\"action\":\"export\"}",cx)?}else{String::new()};
            #[cfg(target_family="wasm")]
            endpoint.editor.upgrade().ok_or("Editor closed")?.read(cx).host_bridge.dispatch(if action=="save"{"assist-save"}else{"assist-open"},&data)?;
            #[cfg(not(target_family="wasm"))]
            endpoint.workspace.upgrade().ok_or("Workspace closed")?.update(cx,|w,cx|w.assist_file(action=="save",data,cx));
        },
        "record"=>{
            let state:serde_json::Value=serde_json::from_str(&execute(id,"assist-state","",cx)?).map_err(|e|e.to_string())?;
            let mut s=endpoint.assist.borrow_mut();
            if s.playing_since.is_some()||s.animating{return Err("Stop replay before recording".into())}
            let generation=s.generation.wrapping_add(1);let model_waiting=s.model_waiting;let now=web_time::Instant::now();
            *s=crate::assist::Session{generation,recording:Some(crate::assist::Recording{format:"gpui-pd-assist".into(),version:1,prompt:value["prompt"].as_str().map(str::to_owned),title:value["title"].as_str().unwrap_or("Assist").into(),initial_patch:state["patch"].clone(),initial_speech:Some(crate::speech::state()["enabled"]==true),initial_next_id:state["next_id"].as_u64().unwrap_or(1) as u32,initial_path:serde_json::from_value(state["path"].clone()).map_err(|e|e.to_string())?,timing:Default::default(),activity:vec![],media_edit:None,duration_ms:0,events:vec![]}),include_model_wait:value["include_model_wait"].as_bool().unwrap_or(false),model_waiting,model_wait_since:if model_waiting{Some(now)}else{None},recording_since:Some(now),..Default::default()};
        },
        "stop"=>{let _=execute(id,"user-pointer","",cx);endpoint.assist.borrow_mut().stop();let _=execute(id,"assistant-stop","",cx);},
        "pause"=>{endpoint.assist.borrow_mut().stop();endpoint.workspace.upgrade().ok_or("Workspace closed")?.update(cx,|w,cx|w.pause_assist(cx));},
        "export"=>{let mut s=endpoint.assist.borrow_mut();s.refresh_recording();return serde_json::to_string(s.recording.as_ref().ok_or("No assist recorded")?).map_err(|e|e.to_string());},
        "load"=>{
            let recording:crate::assist::Recording=serde_json::from_value(value["recording"].clone()).map_err(|e|e.to_string())?;recording.validate()?;
            endpoint.assist.borrow_mut().stop();let _=execute(id,"assistant-stop","",cx);
            let generation=endpoint.assist.borrow().generation.wrapping_add(1);
            *endpoint.assist.borrow_mut()=crate::assist::Session{generation,recording:Some(recording),..Default::default()};
        },
        "perform"=>{
            let initial_patch=if value["initial_patch"].is_null(){serde_json::from_str(&execute(id,"snapshot","",cx)?).map_err(|e|e.to_string())?}else{value["initial_patch"].clone()};
            let events:Vec<crate::assist::Event>=serde_json::from_value(value["events"].clone()).map_err(|e|e.to_string())?;
            let duration_ms=value["duration_ms"].as_u64().unwrap_or_else(||events.last().map(|e|e.at_ms).unwrap_or(0));
            let recording=crate::assist::Recording{format:"gpui-pd-assist".into(),version:1,prompt:value["prompt"].as_str().map(str::to_owned),title:value["title"].as_str().unwrap_or("Performance").into(),initial_patch,initial_speech:Some(value["initial_speech"].as_bool().unwrap_or(crate::speech::state()["enabled"]==true)),initial_next_id:value["initial_next_id"].as_u64().unwrap_or(0) as u32,initial_path:serde_json::from_value(value["initial_path"].as_array().cloned().unwrap_or_default().into()).map_err(|e|e.to_string())?,timing:Default::default(),activity:vec![],media_edit:None,duration_ms,events};recording.validate()?;
            assist_command(id,endpoint,&serde_json::json!({"action":"load","recording":recording}).to_string(),cx)?;
            return assist_command(id,endpoint,"{\"action\":\"play\"}",cx)
        },
        "seek"=>{
            let position=value["position_ms"].as_u64().ok_or("position_ms is required")?;
            let (patch,events)={let s=endpoint.assist.borrow();if s.recording_since.is_some(){return Err("Stop recording before seeking".into())}let r=s.recording.as_ref().ok_or("No assist loaded")?;if position>r.duration_ms{return Err("Seek exceeds duration".into())} (restore_state(r)?,r.events.iter().take_while(|e|e.at_ms<=position).cloned().collect::<Vec<_>>())};
            endpoint.assist.borrow_mut().stop();execute(id,"assistant-stop","",cx)?;
            execute(id,"assist-restore",&patch,cx)?;
            endpoint.assist.borrow_mut().applying=true;
            let result=(||{for event in &events{if !matches!(event.action.as_str(),"speech"|"narrate"){execute(id,&event.action,&event.argument,cx)?;}}Ok::<_,String>(())})();
            let mut s=endpoint.assist.borrow_mut();s.applying=false;s.position=position;s.next=events.len();result?;
        },
        "play"=>{
            {let s=endpoint.assist.borrow();if s.recording_since.is_some(){return Err("Stop recording before replay".into())}if s.playing_since.is_some()||s.animating{return Ok(s.status().to_string())}}
            let restart={let s=endpoint.assist.borrow();s.next==0||s.recording.as_ref().is_some_and(|r|s.position>=r.duration_ms)};
            if restart {
                let patch={let s=endpoint.assist.borrow();let r=s.recording.as_ref().ok_or("Load or record an assist first")?;r.validate()?;restore_state(r)?};
                execute(id,"assist-restore",&patch,cx)?;
                let enabled={let session=endpoint.assist.borrow();let recording=session.recording.as_ref().unwrap();recording.speech_enabled()};
                let has_narration=endpoint.assist.borrow().recording.as_ref().unwrap().has_narration();
                if has_narration{execute(id,"speech",&serde_json::json!({"enabled":enabled}).to_string(),cx)?;}
                let mut s=endpoint.assist.borrow_mut();s.position=0;s.next=0;
            }
            endpoint.assist.borrow_mut().playing_since=Some(web_time::Instant::now());
        },
        _=>return Err("Expected status, record, stop, pause, export, load, play, seek or perform".into()),
    }
    Ok(endpoint.assist.borrow().status().to_string())
}
pub(crate) fn assist_tick(cx:&mut App){
    let endpoints:Vec<_>=ENDPOINTS.with(|e|e.borrow().iter().map(|(id,e)|(id.clone(),e.clone())).collect());
    let mut seen=std::collections::BTreeSet::new();
    for (id,endpoint) in endpoints {
        if !seen.insert(std::rc::Rc::as_ptr(&endpoint.assist) as usize){continue}
        if crate::speech::state()["speaking"]!=true{
            if endpoint.editor.upgrade().is_some_and(|e|e.read(cx).tour_narration_finished()) {let _=execute(&id,"narration-comment","",cx);}
        }
        if endpoint.assist.borrow().recording_since.is_some()||endpoint.assist.borrow().playing_since.is_some(){if let Some(w)=endpoint.workspace.upgrade(){w.update(cx,|_,cx|cx.notify());}}
        if endpoint.assist.borrow().recording_since.is_some(){
            let waiting=endpoint.assist.borrow().model_waiting;endpoint.assist.borrow_mut().activity_state(serde_json::json!({"speaking":crate::speech::state()["speaking"],"model_waiting":waiting}));
            if let Ok(caption)=execute(&id,"assist-caption","",cx){let mut s=endpoint.assist.borrow_mut();if s.last_caption!=caption{s.capture("assist-caption",&caption);s.last_caption=caption;}}
        }
        if endpoint.assist.borrow().animating{continue}
        let events=endpoint.assist.borrow_mut().due();
        for event in events {
            let planned=if matches!(event.action.as_str(),"add"|"edit-object"|"delete"|"interact"|"connect"|"disconnect"|"enter"){
                execute(&id,"assist-target",&serde_json::to_string(&event).unwrap(),cx).and_then(|s|serde_json::from_str::<serde_json::Value>(&s).map_err(|e|e.to_string()))
            }else{Ok(serde_json::Value::Null)};
            let result=match planned {
                Ok(target) if !target.is_null()=>{animate_assist(&id,&endpoint,event,target,cx);Ok(())},
                Ok(_)=>{endpoint.assist.borrow_mut().applying=true;let result=execute(&id,&event.action,&event.argument,cx);endpoint.assist.borrow_mut().applying=false;result.map(|_|())},
                Err(error)=>Err(error),
            };
            if let Err(error)=result{let mut s=endpoint.assist.borrow_mut();s.stop();s.error=Some(error);break}
        }
    }
}

fn restore_state(r:&crate::assist::Recording)->Result<String,String>{
    fn max_id(p:&crate::model::Patch)->u32 {p.ids.iter().copied().chain(p.children.values().map(max_id)).max().unwrap_or(0)}
    let patch:crate::model::Patch=serde_json::from_value(r.initial_patch.clone()).map_err(|e|e.to_string())?;
    let minimum=max_id(&patch).checked_add(1).ok_or("Patch object ID overflow")?;
    Ok(serde_json::json!({"patch":patch,"path":r.initial_path,"next_id":r.initial_next_id.max(minimum)}).to_string())
}

fn animate_assist(id:&str,endpoint:&Endpoint,event:crate::assist::Event,target:serde_json::Value,cx:&mut App){
    let state=execute(id,"agent-pointer","state",cx).ok().and_then(|s|serde_json::from_str::<serde_json::Value>(&s).ok()).unwrap_or_default();
    let point=|v:&serde_json::Value|[v[0].as_f64().unwrap_or(0.),v[1].as_f64().unwrap_or(0.)];
    let finish=point(if target["wire"].is_null(){&target["point"]}else{&target["to"]});
    let start=[state["pointer"]["x"].as_f64().unwrap_or(finish[0]-40.),state["pointer"]["y"].as_f64().unwrap_or(finish[1]-24.)];
    if state["visible"]==true&&state["pointer"]["pressed"]==true&&(start[0]-finish[0]).abs()<5.&&(start[1]-finish[1]).abs()<5.{
        endpoint.assist.borrow_mut().applying=true;
        let result=execute(id,&event.action,&event.argument,cx);
        let mut s=endpoint.assist.borrow_mut();s.applying=false;if let Err(error)=result{s.stop();s.error=Some(error);}return
    }
    let generation={let mut s=endpoint.assist.borrow_mut();s.position=s.elapsed();s.playing_since=None;s.animating=true;s.generation};
    let session=endpoint.assist.clone();let id=id.to_owned();
    let Some(workspace)=endpoint.workspace.upgrade()else{return};
    workspace.update(cx,|_,cx|{cx.spawn(async move|_,cx|{
        let run=async {
            let wire=!target["wire"].is_null();
            let legs=if wire{vec![(point(&target["from"]),false,400u64),(finish,true,650u64)]}else{vec![(finish,false,400u64)]};
            let mut previous=start;
            for (leg,(destination,pressed,duration)) in legs.into_iter().enumerate(){
                if wire&&leg==1{cx.update(|cx|execute(&id,"agent-wire",&target["wire"].to_string(),cx))?;}
                let frames=duration/25;
                for frame in 1..=frames{
                    if session.borrow().generation!=generation{return Err("cancelled".to_string())}
                    let t=frame as f64/frames as f64;let t=t*t*(3.-2.*t);
                    let p=[previous[0]+(destination[0]-previous[0])*t,previous[1]+(destination[1]-previous[1])*t];
                    cx.update(|cx|execute(&id,"agent-pointer",&serde_json::json!({"x":p[0],"y":p[1],"pressed":pressed}).to_string(),cx))?;
                    cx.background_executor().timer(std::time::Duration::from_millis(25)).await;
                }
                previous=destination;
            }
            if session.borrow().generation!=generation{return Err("cancelled".to_string())}
            let reference=if target["objects"].is_array(){serde_json::json!({"objects":target["objects"]})}else if target["ids"].is_array(){serde_json::json!({"ids":target["ids"]})}else{serde_json::json!({"x":finish[0],"y":finish[1]})};
            cx.update(|cx|execute(&id,"agent-reference",&reference.to_string(),cx))?;
            cx.update(|cx|execute(&id,"agent-pointer",&serde_json::json!({"x":finish[0],"y":finish[1],"pressed":true}).to_string(),cx))?;
            // Wait for the pointer and automatic pan to be visible before committing.
            for _ in 0..80 {
                if session.borrow().generation!=generation{return Err("cancelled".to_string())}
                let state=cx.update(|cx|execute(&id,"agent-pointer","state",cx))?;
                if serde_json::from_str::<serde_json::Value>(&state).map_err(|e|e.to_string())?["visible"]==true{break}
                cx.background_executor().timer(std::time::Duration::from_millis(25)).await;
            }
            cx.background_executor().timer(std::time::Duration::from_millis(150)).await;
            if session.borrow().generation!=generation{return Err("cancelled".to_string())}
            let state=cx.update(|cx|execute(&id,"agent-pointer","state",cx))?;
            if serde_json::from_str::<serde_json::Value>(&state).map_err(|e|e.to_string())?["visible"]!=true{return Err("Assist target is hidden; reveal the document before replaying".into())}
            session.borrow_mut().applying=true;
            let result=cx.update(|cx|execute(&id,&event.action,&event.argument,cx));
            session.borrow_mut().applying=false;result?;
            cx.update(|cx|{let _=execute(&id,"agent-wire","clear",cx);execute(&id,"agent-pointer",&serde_json::json!({"x":finish[0],"y":finish[1],"pressed":false}).to_string(),cx)})?;
            Ok::<_,String>(())
        }.await;
        let mut s=session.borrow_mut();
        if s.generation==generation {s.animating=false;match run{Ok(())=>s.playing_since=Some(web_time::Instant::now()),Err(error)=>{s.stop();s.error=Some(error);}}}
    }).detach();});
}
