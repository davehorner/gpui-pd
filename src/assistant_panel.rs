use crate::editor::Editor;
use gpui_kit::component::{
    Sizable, StyledExt,
    bubble::{Bubble, BubbleVariant},
    button::Button,
    dock::{BasePanel, Panel, PanelEvent},
    input::{Enter, Textarea, TextareaState},
    message::{Message, MessageAlignment, MessageContent, MessageHeader},
    text::TextView,
};
use gpui_kit::{prelude::*, *};
use gpui_kit::base::ElementExt;

#[derive(Clone, serde::Serialize)]
pub(crate) struct Request {
    id: u64,
    prompt: String,
    document: String,
    source: String,
    status: String,
    reply: Option<String>,
}
#[derive(Default)]
pub(crate) struct Inbox {
    next: u64,
    requests: Vec<Request>,
}
impl Inbox {
    fn send(&mut self, prompt: &str, document: String, source: String) -> Result<(), String> {
        let prompt = prompt.trim();
        if prompt.is_empty() || prompt.len() > 16384 {
            return Err("Request must contain 1–16384 bytes".into());
        }
        if self.requests.len() >= 100 {
            let Some(i) = self.requests.iter().position(|r| r.status != "waiting") else {
                return Err("There are 100 waiting requests. Cancel a request first.".into());
            };
            self.requests.remove(i);
        }
        self.next += 1;
        self.requests.push(Request {
            id: self.next,
            prompt: prompt.into(),
            document,
            source,
            status: "waiting".into(),
            reply: None,
        });
        Ok(())
    }
    fn update(&mut self, id: u64, action: &str, reply: Option<String>) -> Result<(), String> {
        let r = self
            .requests
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or("Unknown request ID")?;
        if r.status != "waiting" {
            return Err("Request is no longer waiting".into());
        }
        match action {
            "reply" => {
                let text = reply
                    .filter(|t| !t.trim().is_empty() && t.len() <= 65536)
                    .ok_or("Reply must contain 1–65536 bytes")?;
                r.reply = Some(text);
                r.status = "answered".into();
            }
            "cancel" => r.status = "cancelled".into(),
            _ => return Err("Expected reply or cancel".into()),
        };
        Ok(())
    }
}
pub(crate) struct AssistantPanel {
    pub conversation_editor:Option<Entity<Editor>>,
    pub editor: Entity<Editor>,
    pub input: Entity<TextareaState>,
    pub reading_scroll:ScrollHandle,
    pub reader:crate::assistant_document::ReadableScroll,
    pub message_rows: Vec<(String, String)>,
    pub focus: FocusHandle,
    pub inbox: Inbox,
    pub bridge: Option<String>,
    pub remote_status: String,
    pub error: Option<String>,
    pub replay_messages:Option<Vec<(String,String)>>,
    #[cfg(all(feature = "mcp", not(target_family = "wasm")))]
    pub chat: crate::codex_chat::Chat,
}
impl EventEmitter<PanelEvent> for AssistantPanel {}
impl Focusable for AssistantPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl BasePanel for AssistantPanel {
    fn panel_name(&self) -> &'static str {
        "PdAssistant"
    }
    fn visible(&self, _: &App) -> bool {
        true
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
}
impl Panel for AssistantPanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Assistant"
    }
}
impl AssistantPanel {
    pub(crate) fn conversation_target(&self)->Entity<Editor>{self.conversation_editor.clone().unwrap_or_else(||self.editor.clone())}
    pub(crate) fn transcript(&self)->Vec<(String,String)>{
        #[cfg(all(feature="mcp",not(target_family="wasm")))] {return self.chat.state.lock().unwrap().messages.iter().map(|m|(m.role.clone(),m.content.clone())).collect()}
        #[cfg(not(all(feature="mcp",not(target_family="wasm"))))] {self.inbox.requests.iter().flat_map(|r|{let mut rows=vec![("user".into(),r.prompt.clone())];if let Some(reply)=&r.reply{rows.push(("assistant".into(),reply.clone()));}rows}).collect()}
    }
    pub(crate) fn endpoint(&self) -> Option<String> {
        #[cfg(all(feature = "mcp", not(target_family = "wasm")))]
        if let Some(address) = crate::mcp::endpoint() {
            return Some(format!("http://{address}/mcp"));
        }
        self.bridge.clone()
    }
    pub(crate) fn request_counts(&self)->(usize,usize,usize){let requests=&self.inbox.requests;(requests.iter().filter(|r|r.status=="waiting").count(),requests.iter().filter(|r|r.status=="answered").count(),requests.iter().filter(|r|r.status=="cancelled").count())}
    pub fn enabled(&self) -> bool {
        crate::mcp_panel_available()
    }
    pub fn send(&mut self, prompt: &str, cx: &mut Context<Self>) -> Result<(), String> {
        if !self.enabled() {
            return Err("MCP is not enabled".into());
        }
        let editor = self.editor.read(cx);
        let result = self
            .inbox
            .send(prompt, editor.document_name.clone(), editor.save_source());
        cx.notify();
        result
    }
    pub(crate) fn is_running(&self)->bool{
        #[cfg(all(feature="mcp",not(target_family="wasm")))]
        if self.chat.state.lock().unwrap().running{return true;}
        self.inbox.requests.iter().any(|r|r.status=="waiting")
    }
    pub(crate) fn stop(&mut self, cx: &mut Context<Self>) {
        self.conversation_target().update(cx,|editor,_|editor.assistant_document.answered_question=editor.assistant_document.question_key());
        #[cfg(all(feature="mcp",not(target_family="wasm")))] self.chat.stop();
        crate::speech::stop();cx.defer(|cx|{let _=crate::control::execute("editor","session",r#"{"action":"clear-pointers"}"#,cx);});
        for request in &mut self.inbox.requests { if request.status=="waiting" { request.status="cancelled".into(); } }
        cx.notify();
    }
    pub(crate) fn show_me_around(&mut self,window:&mut Window,cx:&mut Context<Self>){
        let from=self.transcript().len();
        self.conversation_target().update(cx,|editor,cx|{editor.assistant_document.open(editor.document_name.clone(),from);cx.notify();});
        self.submit("Show me around".into(),false,window,cx);
        self.sync_canvas(cx);
    }
    pub(crate) fn show_overlay(&mut self,cx:&mut Context<Self>){
        self.conversation_target().update(cx,|editor,cx|{editor.assistant_document.open(editor.document_name.clone(),0);cx.notify();});
        self.sync_canvas(cx);
        cx.defer(|cx|{let _=crate::control::execute("editor","dock","{\"open\":false}",cx);});
    }
    pub(crate) fn sync_canvas(&self,cx:&mut Context<Self>){
        if !self.conversation_target().read(cx).assistant_document.visible{return;}
        let rows=self.replay_messages.clone().unwrap_or_else(||self.transcript());
        #[cfg(all(feature="mcp",not(target_family="wasm")))]
        let status=self.chat.state.lock().unwrap().status.clone();
        #[cfg(not(all(feature="mcp",not(target_family="wasm"))))]
        let status=self.remote_status.clone();
        let replay=self.replay_messages.is_some();
        #[cfg(all(feature="mcp",not(target_family="wasm")))]
        let running=self.chat.state.lock().unwrap().running;
        #[cfg(not(all(feature="mcp",not(target_family="wasm"))))]
        let running=self.inbox.requests.iter().any(|r|r.status=="waiting");
        let status=if replay{"Recorded conversation".into()}else{status};
        self.conversation_target().update(cx,|editor,cx|{
            if editor.assistant_document.sync(&editor.document_name,&rows,status,if replay{None}else{self.error.as_deref()}){
                cx.notify();
            }
            if let Some(key)=editor.assistant_document.take_auto_answer(editor.preferences.auto_yes,!replay&&!running&&self.error.is_none()){
                    let editor=cx.entity().downgrade();
                    cx.defer(move|cx|{
                        let eligible=editor.upgrade().is_some_and(|editor|{let e=editor.read(cx);e.preferences.auto_yes&&e.assistant_document.visible&&e.assistant_document.question_key().as_ref()==Some(&key)});
                        if eligible{let _=crate::control::execute("editor","assistant","{\"action\":\"canvas-send\",\"prompt\":\"Yes\"}",cx);}
                    });
            }
        });
    }
    fn submit(&mut self, prompt: String, clear: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.replay_messages=None;
        #[cfg(all(feature = "mcp", not(target_family = "wasm")))]
        let result = if prompt.trim().is_empty() { Err("Enter a question".into()) } else { self.chat.send(prompt) };
        #[cfg(not(all(feature = "mcp", not(target_family = "wasm"))))]
        let result = self.send(&prompt, cx);
        match result {
            Ok(()) => {
                self.error = None;
                if clear { self.input.update(cx, |input, cx| input.set_value("", window, cx)); }
            }
            Err(error) => self.error = Some(error),
        }
        cx.notify();
    }
    pub fn command(&mut self, argument: &str, cx: &mut Context<Self>) -> Result<String, String> {
        if !self.enabled() {
            self.error=Some("Connect the assistant to send a message".into());self.sync_canvas(cx);
            return Err("MCP is not enabled".into());
        }
        if !argument.is_empty() {
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Options {
                action: String,
                id: Option<u64>,
                prompt: Option<String>,
                reply: Option<String>,
            }
            let options: Options = serde_json::from_str(argument).map_err(|e| e.to_string())?;
            if options.action=="overlay"{self.show_overlay(cx);return Ok("Overlay enabled".into());}
            if options.action=="canvas-send"{
                let prompt=options.prompt.ok_or("Missing prompt")?;self.replay_messages=None;
                #[cfg(all(feature="mcp",not(target_family="wasm")))]
                let result=self.chat.send(prompt);
                #[cfg(not(all(feature="mcp",not(target_family="wasm"))))]
                let result=self.send(&prompt,cx);
                self.error=result.as_ref().err().cloned();self.sync_canvas(cx);cx.notify();
                return result.map(|_|"accepted".into());
            }
            if matches!(options.action.as_str(),"ask"|"send"){self.replay_messages=None;}
            if options.action=="poll" { return Ok(serde_json::json!({"requests":self.inbox.requests.iter().map(|r|serde_json::json!({"id":r.id,"prompt":r.prompt,"status":r.status})).collect::<Vec<_>>(),"status":self.remote_status}).to_string()); }
            if options.action=="host-status" {self.remote_status=options.reply.unwrap_or_default();cx.notify();return Ok("accepted".into());}
            if options.action=="progress" {
                let request=self.inbox.requests.iter_mut().find(|r|Some(r.id)==options.id).ok_or("Unknown request")?;
                if request.status!="waiting" {return Err("Request was cancelled or completed".into());}
                request.reply=options.reply;cx.notify();return Ok("accepted".into());
            }
            #[cfg(all(feature = "mcp", not(target_family = "wasm")))]
            if options.action == "ask" {
                self.chat.send(options.prompt.ok_or("Missing prompt")?)?;
                cx.notify();
                return Ok("accepted".into());
            }
            if options.action == "stop" {
                self.stop(cx);
                cx.defer(|cx|{let _=crate::control::execute("editor","assistant-stop","",cx);});
                return Ok("accepted".into());
            }
            match options.action.as_str() {
                "send" => self.send(options.prompt.as_deref().ok_or("Missing prompt")?, cx)?,
                "reply" | "cancel" => self.inbox.update(
                    options.id.ok_or("Missing request ID")?,
                    &options.action,
                    options.reply,
                )?,
                _ => return Err("Action must be send, reply or cancel".into()),
            };
            cx.notify();
        }
        #[cfg(all(feature = "mcp", not(target_family = "wasm")))]
        let chat = serde_json::to_value(&*self.chat.state.lock().unwrap()).unwrap();
        #[cfg(not(all(feature = "mcp", not(target_family = "wasm"))))]
        let chat = serde_json::Value::Null;
        Ok(serde_json::json!({"chat":chat,"endpoint":self.endpoint(),"delivery":if chat.is_null(){"Not connected to an assistant client. The editor remains available; connect an MCP client to handle requests."}else{"Embedded Codex session using existing sign-in; action ask sends a prompt, stop cancels"},"requests":self.inbox.requests,"speech":crate::speech::state()}).to_string())
    }
}
impl Render for AssistantPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let assist=crate::control::assist_status();
        let mut assist_label=format!("{} {:.1}s / {:.1}s",if assist["recording"]==true{"Recording"}else if assist["playing"]==true{"Playing"}else{"Assist"},assist["position_ms"].as_u64().unwrap_or(0) as f64/1000.,assist["duration_ms"].as_u64().unwrap_or(0) as f64/1000.);
        if let Some(removed)=assist["removed_model_wait_ms"].as_u64().filter(|v|*v>0){assist_label.push_str(&format!(" · {:.1}s model wait removed",removed as f64/1000.));}
        let editor = self.editor.read(cx);
        let levels = editor
            .host_bridge
            .output_levels()
            .unwrap_or([0., 0., -100., -100., -100., -100., 1.]);
        let objects = count(&editor.patch);
        let controls = crate::interaction::inventory(&editor.patch)
            .as_array()
            .map_or(0, Vec::len);
        let errors = editor
            .logs
            .iter()
            .filter(|l| l.contains("error:") || l.contains("couldn't create"))
            .count();
        let diagnostics = format!(
            "{} | {} | {} objects | {} connections | {} interactive controls | {} console lines | {} errors\nVolume {:.0}% | {} | peak L {:.1} / R {:.1} dB",
            editor.document_name,
            editor.audio,
            objects.0,
            objects.1,
            controls,
            editor.logs.len(),
            errors,
            levels[6] * 100.,
            if levels[1] > 0. { "muted" } else { "unmuted" },
            levels[4],
            levels[5]
        );
        let recent = editor
            .logs
            .iter()
            .rev()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        #[cfg(not(all(feature = "mcp", not(target_family = "wasm"))))]
        let (mut rows, chat_status) = {
            let mut rows = Vec::new();
            for request in &self.inbox.requests {
                rows.push(("user".into(), request.prompt.clone()));
                if let Some(reply) = &request.reply {
                    rows.push(("assistant".into(), reply.clone()));
                } else {
                    rows.push(("system".into(), request.status.clone()));
                }
            }
            (rows, if self.remote_status.is_empty(){"Connect an assistant client to send requests".to_owned()}else{self.remote_status.clone()})
        };
        #[cfg(all(feature = "mcp", not(target_family = "wasm")))]
        let (mut rows, chat_status) = {
            let chat = self.chat.state.lock().unwrap();
            (
                chat.messages
                    .iter()
                    .map(|m| {
                        (
                            m.role.clone(),
                            if m.content.is_empty() {
                                "Thinking...".into()
                            } else {
                                m.content.clone()
                            },
                        )
                    })
                    .collect::<Vec<_>>(),
                chat.status.clone(),
            )
        };
        if let Some(recorded)=&self.replay_messages{rows=recorded.clone();}
        if !recent.is_empty() {
            rows.push(("system".into(), format!("Recent Pd output:\n{recent}")));
        }
        if self.message_rows.is_empty()&&!rows.is_empty(){self.reader.restore_history();}else if rows.len()>self.message_rows.len(){self.reader.new_message(web_time::Instant::now());}
        self.message_rows=rows.clone();let scroll=self.reading_scroll.clone();let offset=scroll.offset();let(next,animate)=self.reader.step(f32::from(offset.y),f32::from(scroll.max_offset().y),web_time::Instant::now());
        if (next-f32::from(offset.y)).abs()>0.01{scroll.set_offset(point(offset.x,px(next)));}if animate{window.request_animation_frame();}let follow=self.reader.following;
        let messages = std::rc::Rc::new(rows);
        div().v_flex().size_full().min_h_0().p_2().gap_1().text_size(px(12.))
            .child(div().id("assist-controls").h_flex().flex_shrink_0().gap_2()
                .child(assist_button("assist-record",if assist["recording"]==true{"Stop recording"}else{"Record"},if assist["recording"]==true{"stop"}else{"record"}))
                .child(assist_button("assist-play","Play assist","play"))
                .child(assist_button("assist-save","Save assist","save"))
                .child(assist_button("assist-open","Open assist","open"))
                .child(assist_button("assist-pause","Pause","pause"))
                .child(assist_button("assist-stop","Stop assist","stop"))
                .child(assist_label))
            .child(div().id("mcp-diagnostics").h(px(34.)).flex_shrink_0().overflow_x_scroll().whitespace_nowrap().child(diagnostics))

             .child(div().relative().flex_1().min_h(px(48.)).min_w_0().overflow_hidden()
                .child(div().id("mcp-messages").track_scroll(&self.reading_scroll).size_full().overflow_y_scroll().v_flex().gap_2().pr(px(16.))
                    .on_prepaint({let scroll=scroll.clone();move|_,window,_|{if follow&&f32::from(scroll.max_offset().y)+f32::from(scroll.offset().y)>0.5{window.request_animation_frame();}}})
                    .on_scroll(cx.listener(|panel,event:&ScrollEvent,window,cx|{let delta=event.delta.pixel_delta(window.line_height());panel.reader.manual_scroll(f32::from(panel.reading_scroll.offset().y+delta.y),f32::from(panel.reading_scroll.max_offset().y));if delta.y>px(0.){panel.reader.following=false;}cx.notify();}))
                    .children((0..messages.len()).map(|i|{let(role,content)=&messages[i];let alignment=if role=="user"{MessageAlignment::End}else{MessageAlignment::Start};Message::new().id(("mcp-message",i)).alignment(alignment).header(MessageHeader::new().child(if role=="user"{"You"}else if role=="assistant"{"ChatGPT"}else{"Status"}).child(Button::new(("copy-assistant-message",i)).label("Copy").xsmall().on_click({let text=content.clone();move|_,_,cx|cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))}))).content(MessageContent::new().bubble(Bubble::new().alignment(alignment).with_variant(if role=="user"{BubbleVariant::Tinted}else if role=="assistant"{BubbleVariant::Secondary}else{BubbleVariant::Muted}).child(TextView::markdown(("mcp-message-text",i),content.clone()).selectable(true))))})))
                .child(gpui_kit::base::Scrollbar::vertical(&self.reading_scroll).mode(gpui_kit::base::ScrollbarMode::Always)))
            .child(div().h(px(18.)).flex_shrink_0().overflow_hidden().whitespace_nowrap().text_size(px(11.)).child(chat_status))
            .child(div().h(px(40.)).flex_shrink_0().w_full()
                .capture_action(cx.listener(|panel, event: &Enter, window, cx| {
                    if panel.input.read(cx).is_composing() { cx.propagate(); return; }
                    cx.stop_propagation();
                    if event.secondary {
                        panel.input.update(cx, |input, cx| input.replace("\n", window, cx));
                    } else {
                        let prompt = panel.input.read(cx).value().to_string();
                        panel.submit(prompt, true, window, cx);
                    }
                }))
                .child(Textarea::new(&self.input).h(px(40.)).w_full()))
            .child(div().id("mcp-actions").h_flex().flex_shrink_0().overflow_x_scroll().gap_2()
                .child(Button::new("assistant-overlay").label("Overlay").small().on_click(cx.listener(|panel,_,_,cx|panel.show_overlay(cx))))
                .child(Button::new("mcp-inspect").label("Show me around").small().on_click(cx.listener(|panel,_,window,cx|panel.show_me_around(window,cx))))
                .child(Button::new("mcp-lessons").label("Lessons").small().on_click(cx.listener(|panel,_,window,cx|panel.input.update(cx,|input,cx|input.set_value("Show me the lesson catalog and suggest where to start. Give me a short overview of the chapters, then open a suitable first lesson.",window,cx)))))
                .child(Button::new("mcp-audio").label("Diagnose sound").small().on_click(cx.listener(|panel,_,window,cx|panel.input.update(cx,|input,cx|input.set_value("Diagnose why this patch is silent. Check DSP, mute, volume, connections, and missing objects or files.",window,cx)))))
                .child(Button::new("mcp-read-aloud").label(if crate::speech::state()["enabled"]==true{"Read aloud: On"}else{"Read aloud: Off"}).small().on_click(cx.listener(|panel,_,_,cx|{let enabled=crate::speech::state()["enabled"]!=true;match panel.editor.update(cx,|editor,cx|editor.set_voice_preference(enabled,cx)){Ok(_)=>panel.error=None,Err(error)=>panel.error=Some(error)}cx.notify();})))
                .child(Button::new("mcp-cancel").label("Stop").small().on_click(cx.listener(|_,_,_,cx|{cx.defer(|cx|{let _=crate::control::execute("editor","assistant-stop","",cx);});}))))
            .when_some(self.error.clone().or_else(||crate::speech::state()["error"].as_str().map(str::to_owned)),|view,error|view.child(div().text_color(rgb(0xb91c1c)).child(error)))
    }
}
fn count(patch: &crate::model::Patch) -> (usize, usize) {
    patch
        .children
        .values()
        .fold((patch.nodes.len(), patch.wires.len()), |(n, w), p| {
            let (a, b) = count(p);
            (n + a, w + b)
        })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn requests_capture_context_and_cannot_be_answered_after_cancel() {
        let mut inbox = Inbox::default();
        assert!(inbox.send(" ", "a".into(), "source".into()).is_err());
        inbox.send("help", "a".into(), "source".into()).unwrap();
        assert_eq!(inbox.requests[0].source, "source");
        inbox.update(1, "cancel", None).unwrap();
        assert!(inbox.update(1, "reply", Some("late".into())).is_err());
        inbox.send("next", "b".into(), "changed".into()).unwrap();
        inbox.update(2, "reply", Some("done".into())).unwrap();
        assert_eq!(inbox.requests[1].status, "answered");
        assert!(inbox.update(2, "reply", Some("duplicate".into())).is_err());
    }
}

fn assist_button(id:&'static str,label:&'static str,action:&'static str)->impl IntoElement {
    Button::new(id).label(label).small().on_click(move|_,_,cx|{cx.defer(move|cx|{if let Err(error)=crate::control::execute("editor","assist",&serde_json::json!({"action":action}).to_string(),cx){let _=crate::control::execute("editor","status",&serde_json::json!({"text":error}).to_string(),cx);}});})
}
