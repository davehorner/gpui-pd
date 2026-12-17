//! Portable, offline assistance timeline. No MCP, model or JavaScript execution.
use serde::{Deserialize, Serialize};
use web_time::Instant;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Event {
    pub at_ms: u64,
    pub action: String,
    pub argument: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Timing {
    pub wall_duration_ms: u64,
    pub model_wait_ms: u64,
    pub removed_model_wait_ms: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Activity {
    pub wall_ms: u64,
    pub at_ms: u64,
    pub kind: String,
    pub data: serde_json::Value,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Recording {
    pub format: String,
    pub version: u32,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    pub initial_patch: serde_json::Value,
    #[serde(default)]
    pub initial_next_id: u32,
    #[serde(default)]
    pub initial_speech: Option<bool>,
    #[serde(default)]
    pub initial_path: Vec<usize>,
    #[serde(default)]
    pub timing: Timing,
    pub duration_ms: u64,
    pub events: Vec<Event>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub activity: Vec<Activity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_edit: Option<serde_json::Value>,
}
#[derive(Default)]
pub(crate) struct Session {
    pub recording: Option<Recording>,
    pub recording_since: Option<Instant>,
    pub include_model_wait: bool,
    pub model_waiting: bool,
    pub model_wait_since: Option<Instant>,
    pub model_wait_total: std::time::Duration,
    pub playing_since: Option<Instant>,
    pub position: u64,
    pub next: usize,
    pub applying: bool,
    pub animating: bool,
    pub generation: u64,
    pub last_caption: String,
    pub error: Option<String>,
    pub user_active_until: Option<Instant>,
    pub last_activity_state: Option<serde_json::Value>,
}
pub(crate) fn allowed(action: &str) -> bool {
    matches!(
        action,
        "document-command" | "source-line" | "assist-caption"
            | "speech"
            | "agent-pointer"
            | "user-pointer"
            | "agent-reference"
            | "agent-wire"
            | "narrate"
            | "narration-comment"
            | "thinking-comment"
            | "progress-comment"
            | "canvas-pan"
            | "canvas-view"
            | "canvas-gesture"
            | "menu"
            | "chrome"
            | "sidebar"
            | "dock"
            | "status"
            | "interact"
            | "message"
            | "volume"
            | "mute"
            | "start"
            | "stop"
            | "add"
            | "edit-object"
            | "connect"
            | "disconnect"
            | "select"
            | "delete"
            | "nudge"
            | "enter"
            | "parent"
            | "undo"
            | "redo"
    )
}
impl Recording {
    pub fn has_narration(&self)->bool{self.events.iter().any(|e|matches!(e.action.as_str(),"narrate"|"speech"))}
    pub fn speech_enabled(&self) -> bool {
        self.initial_speech.unwrap_or_else(|| {
            self.events.iter().any(|e| {
                e.action == "narrate"
                    || e.action == "speech"
                        && serde_json::from_str::<serde_json::Value>(&e.argument)
                            .ok()
                            .is_some_and(|v| v["action"] == "speak")
            })
        })
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.prompt.as_ref().is_some_and(|s|s.len()>1_048_576){return Err("Assist prompt exceeds 1 MiB".into());}
        if self.format != "gpui-pd-assist" || self.version != 1 {
            return Err("Unsupported assist format/version".into());
        }
        if self.events.len() > 100_000 || self.duration_ms > 86_400_000 {
            return Err("Assist exceeds recording limits".into());
        }
        let patch = serde_json::from_value::<crate::model::Patch>(self.initial_patch.clone())
            .map_err(|e| format!("Invalid initial patch: {e}"))?;
        let mut canvas = &patch;
        for index in &self.initial_path {
            canvas = canvas
                .children
                .get(index)
                .ok_or("Invalid initial subpatch path")?;
        }
        let mut last = 0;
        let mut wall = 0;
        if self.activity.len() > 100_000 { return Err("Too many activity samples".into()); }
        for sample in &self.activity {
            if sample.wall_ms < wall || sample.wall_ms > 86_400_000 || sample.at_ms > self.duration_ms
                || sample.data.to_string().len() > 1_048_576 { return Err("Invalid activity sample".into()); }
            wall = sample.wall_ms;
        }
        for e in &self.events {
            if !allowed(&e.action)
                || e.at_ms < last
                || e.at_ms > self.duration_ms
                || e.argument.len() > 1_048_576
            {
                return Err("Invalid or unsupported assist event".into());
            }
            last = e.at_ms;
        }
        Ok(())
    }
}
impl Session {
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"recording":self.recording_since.is_some(),"playing":self.playing_since.is_some()||self.animating,"animating":self.animating,"position_ms":self.elapsed(),"duration_ms":self.recording.as_ref().map(|r|r.duration_ms).unwrap_or(0),"model_waiting":self.model_waiting,"removed_model_wait_ms":self.removed_model_wait_ms(),"events":self.recording.as_ref().map(|r|r.events.len()).unwrap_or(0),"error":self.error})
    }
    pub fn elapsed(&self) -> u64 {
        self.elapsed_at(Instant::now())
    }
    fn elapsed_at(&self, now: Instant) -> u64 {
        if let Some(start) = self.playing_since {
            return self.position + now.saturating_duration_since(start).as_millis() as u64;
        }
        if let Some(start) = self.recording_since {
            let wall = now.saturating_duration_since(start);
            let omitted = if self.include_model_wait {
                std::time::Duration::ZERO
            } else {
                self.wait_at(now)
            };
            return self.position + wall.saturating_sub(omitted).as_millis() as u64;
        }
        self.position
    }
    fn wait_at(&self, now: Instant) -> std::time::Duration {
        self.model_wait_total
            + self
                .model_wait_since
                .map(|start| now.saturating_duration_since(start))
                .unwrap_or_default()
            + if self.model_waiting && self.model_wait_since.is_none() {
                self.user_active_until.map(|until|now.saturating_duration_since(until)).unwrap_or_default()
            } else { std::time::Duration::ZERO }
    }
    pub fn model_wait(&mut self, waiting: bool) {
        self.model_wait_at(waiting, Instant::now());
    }
    fn model_wait_at(&mut self, waiting: bool, now: Instant) {
        if self.model_waiting == waiting {
            return;
        }
        let total = self.wait_at(now);
        self.model_waiting = waiting;
        if self.recording_since.is_none() {
            return;
        }
        if waiting {
            self.model_wait_since = if self.user_active_until.is_some_and(|until|until>now){None}else{Some(now)};
        } else {
            self.model_wait_total = total;
            self.model_wait_since = None;
        }
        self.activity_at("model-wait",serde_json::json!({"waiting":waiting}),now);
    }
    fn activity_at(&mut self, kind:&str, data:serde_json::Value, now:Instant) {
        let Some(start)=self.recording_since else{return};
        let at_ms=self.elapsed_at(now);
        if let Some(r)=&mut self.recording {
            if r.activity.len()<100_000 {r.activity.push(Activity{wall_ms:now.saturating_duration_since(start).as_millis() as u64,at_ms,kind:kind.into(),data});}
        }
    }
    pub fn activity_state(&mut self, data:serde_json::Value) {
        if self.last_activity_state.as_ref()!=Some(&data) {
            self.activity_at("state",data.clone(),Instant::now());self.last_activity_state=Some(data);
        }
    }
    pub fn input_activity(&mut self,kind:&str) {self.user_activity();self.activity_at("input",serde_json::json!({"kind":kind}),Instant::now());}
    pub fn user_activity(&mut self) {
        if self.recording_since.is_none(){return;}
        self.user_activity_at(Instant::now());
    }
    fn user_activity_at(&mut self, now:Instant) {
        if self.model_waiting {self.model_wait_total=self.wait_at(now);self.model_wait_since=None;}
        self.user_active_until=Some(now+std::time::Duration::from_millis(300));
    }
    pub fn refresh_recording(&mut self) {
        self.refresh_recording_at(Instant::now());
    }
    fn refresh_recording_at(&mut self, now: Instant) {
        let Some(start) = self.recording_since else {
            return;
        };
        let duration = self.elapsed_at(now);
        let wall = now.saturating_duration_since(start).as_millis() as u64;
        let waited = self.wait_at(now).as_millis() as u64;
        if let Some(r) = &mut self.recording {
            r.duration_ms = duration;
            r.timing = Timing {
                wall_duration_ms: wall,
                model_wait_ms: waited,
                removed_model_wait_ms: if self.include_model_wait { 0 } else { waited },
            };
        }
    }
    pub fn removed_model_wait_ms(&self) -> u64 {
        if self.recording_since.is_some() {
            if self.include_model_wait {
                0
            } else {
                self.wait_at(Instant::now()).as_millis() as u64
            }
        } else {
            self.recording
                .as_ref()
                .map(|r| r.timing.removed_model_wait_ms)
                .unwrap_or(0)
        }
    }
    pub fn capture(&mut self, action: &str, argument: &str) {
        if self.applying || self.recording_since.is_none() || !allowed(action) {
            return;
        }
        if matches!(
            action,
            "assist-caption"
                | "speech"
                | "canvas-view"
                | "agent-reference"
                | "menu"
            | "chrome"
            | "sidebar"
                | "dock"
                | "status"
        ) && argument.is_empty()
            || argument == "state"
        {
            return;
        }
        let at_ms = self.elapsed();
        let index=self.recording.as_ref().map(|r|r.events.len()).unwrap_or(0);
        self.activity_at("event",serde_json::json!({"index":index,"action":action,"argument":argument}),Instant::now());
        if let Some(r) = &mut self.recording {
            if r.events.len() >= 100_000 || at_ms > 86_400_000 || argument.len() > 1_048_576 {
                self.recording_since = None;
                self.error = Some("Recording limit reached".into());
                return;
            }
            r.events.push(Event {
                at_ms,
                action: action.into(),
                argument: argument.into(),
            });
            r.duration_ms = at_ms;
        }
    }
    pub fn stop(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if self.animating {
            self.next = self.next.saturating_sub(1);
            self.animating = false;
        }
        let elapsed = self.elapsed();
        self.refresh_recording();
        if let Some(start) = self.model_wait_since.take() {
            self.model_wait_total += Instant::now().saturating_duration_since(start);
        }
        self.position = elapsed;
        self.recording_since = None;
        self.playing_since = None;
    }
    pub fn due(&mut self) -> Vec<Event> {
        if self.playing_since.is_none() {
            return vec![];
        }
        let now = self.elapsed();
        let Some(r) = &self.recording else {
            return vec![];
        };
        let mut events = vec![];
        while self.next < r.events.len() && r.events[self.next].at_ms <= now && events.len() < 128 {
            let event = r.events[self.next].clone();
            self.next += 1;
            let mutation = matches!(
                event.action.as_str(),
                "add" | "edit-object" | "delete" | "interact" | "connect" | "disconnect" | "enter"
            );
            events.push(event);
            if mutation {
                break;
            }
        }
        if events.is_empty() && now >= r.duration_ms && self.next >= r.events.len() {
            self.position = r.duration_ms;
            self.playing_since = None;
        }
        events
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caption_only_replay_does_not_request_a_voice_setting(){
        let mut r=recording();r.events=vec![Event{at_ms:0,action:"assist-caption".into(),argument:"[]".into()}];
        assert!(!r.has_narration());r.events[0].action="narrate".into();assert!(r.has_narration());
    }
    fn recording() -> Recording {
        Recording {
            format: "gpui-pd-assist".into(),
            version: 1,
            title: "Test".into(),
            prompt: None,
            initial_next_id: 1,
            initial_speech: Some(false),
            initial_path: vec![],
            initial_patch: serde_json::to_value(
                crate::model::Patch::parse("#N canvas 0 0 400 300 12;").unwrap(),
            )
            .unwrap(),
            timing: Default::default(),
            activity: vec![],
            media_edit: None,
            duration_ms: 20,
            events: vec![Event {
                at_ms: 0,
                action: "narrate".into(),
                argument: "Hello".into(),
            }],
        }
    }
    fn clock_session(start: Instant) -> Session {
        Session {
            recording: Some(recording()),
            recording_since: Some(start),
            ..Default::default()
        }
    }
    fn seconds(start: Instant, seconds: u64) -> Instant {
        start + std::time::Duration::from_secs(seconds)
    }
    #[test]
    fn removes_only_explicit_model_wait_and_preserves_host_activity() {
        let start = Instant::now();
        let mut s = clock_session(start);
        s.model_wait_at(true, seconds(start, 1));
        assert_eq!(s.elapsed_at(seconds(start, 9)), 1000);
        s.model_wait_at(false, seconds(start, 11));
        assert_eq!(s.elapsed_at(seconds(start, 16)), 6000); // five seconds of speech/movement
        s.model_wait_at(true, seconds(start, 16));
        s.model_wait_at(false, seconds(start, 36));
        s.refresh_recording_at(seconds(start, 40));
        let r = s.recording.as_ref().unwrap();
        assert_eq!(r.duration_ms, 10000);
        assert_eq!(r.timing.wall_duration_ms, 40000);
        assert_eq!(r.timing.model_wait_ms, 30000);
        assert_eq!(r.timing.removed_model_wait_ms, 30000);
    }
    #[test]
    fn human_movement_preserves_time_even_while_model_thinks() {
        let start=Instant::now();let mut s=clock_session(start);
        s.model_wait_at(true,seconds(start,1));
        s.user_activity_at(seconds(start,5));
        assert_eq!(s.elapsed_at(seconds(start,5)),1000);
        assert_eq!(s.elapsed_at(seconds(start,6)),1300);
        s.user_activity_at(seconds(start,7));
        assert_eq!(s.elapsed_at(seconds(start,8)),1600);
        s.model_wait_at(false,seconds(start,9));
        assert_eq!(s.elapsed_at(seconds(start,10)),2600);
        assert_eq!(s.recording.as_ref().unwrap().activity[0].wall_ms,1000);
    }
    #[test]
    fn real_time_option_preserves_wait_and_reports_it() {
        let start = Instant::now();
        let mut s = clock_session(start);
        s.include_model_wait = true;
        s.model_wait_at(true, seconds(start, 1));
        s.model_wait_at(false, seconds(start, 11));
        s.refresh_recording_at(seconds(start, 12));
        let r = s.recording.as_ref().unwrap();
        assert_eq!(r.duration_ms, 12000);
        assert_eq!(r.timing.model_wait_ms, 10000);
        assert_eq!(r.timing.removed_model_wait_ms, 0);
    }
    #[test]
    fn duplicate_wait_signals_and_export_during_wait_do_not_extend_timeline() {
        let start = Instant::now();
        let mut s = clock_session(start);
        s.model_wait_at(true, seconds(start, 1));
        s.model_wait_at(true, seconds(start, 10));
        s.refresh_recording_at(seconds(start, 18));
        let r = s.recording.as_ref().unwrap();
        assert_eq!(r.duration_ms, 1000);
        assert_eq!(r.timing.removed_model_wait_ms, 17000);
        s.model_wait_at(false, seconds(start, 18));
        s.model_wait_at(false, seconds(start, 20));
        assert_eq!(s.elapsed_at(seconds(start, 21)), 4000);
    }
    #[test]
    fn old_recordings_load_without_timing_metadata() {
        let mut value = serde_json::to_value(recording()).unwrap();
        value.as_object_mut().unwrap().remove("timing");
        let r: Recording = serde_json::from_value(value).unwrap();
        assert_eq!(r.timing.removed_model_wait_ms, 0);
        assert!(r.validate().is_ok());
    }
    #[test]
    fn pause_cancels_motion_and_retries_uncommitted_event() {
        let mut s = Session {
            recording: Some(recording()),
            animating: true,
            next: 1,
            generation: 5,
            ..Default::default()
        };
        s.stop();
        assert_eq!(s.generation, 6);
        assert!(!s.animating);
        assert_eq!(s.next, 0);
    }
    #[test]
    fn invalid_subpatch_is_rejected() {
        let mut r = recording();
        r.initial_path = vec![99];
        assert!(r.validate().is_err());
    }
    #[test]
    fn pointer_frames_catch_up_in_one_tick() {
        let mut r = recording();
        r.events = (0..20)
            .map(|_| Event {
                at_ms: 0,
                action: "agent-pointer".into(),
                argument: "{}".into(),
            })
            .collect();
        let mut s = Session {
            recording: Some(r),
            playing_since: Some(Instant::now()),
            ..Default::default()
        };
        assert_eq!(s.due().len(), 20);
    }
    #[test]
    fn legacy_narrated_recording_enables_voice_on_fresh_desktop() {
        let mut r = recording();
        r.initial_speech = None;
        assert!(r.speech_enabled());
        r.events = vec![Event {
            at_ms: 0,
            action: "speech".into(),
            argument: r#"{"action":"speak","text":"Hello"}"#.into(),
        }];
        assert!(r.speech_enabled());
        r.initial_speech = Some(false);
        assert!(!r.speech_enabled());
    }
    #[test]
    fn full_prompt_survives_export_and_old_files_remain_valid() {
        let mut r=recording();r.prompt=Some("A full prompt beyond the short title: explain triggers and subpatches.".into());
        let json=serde_json::to_string(&r).unwrap();let loaded:Recording=serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.prompt,r.prompt);assert!(loaded.validate().is_ok());
        let mut old=serde_json::to_value(r).unwrap();old.as_object_mut().unwrap().remove("prompt");
        assert!(serde_json::from_value::<Recording>(old).unwrap().prompt.is_none());
    }
    #[test]
    fn rejects_code_execution() {
        let mut r = recording();
        r.events[0].action = "javascript".into();
        assert!(r.validate().is_err());
    }
    #[test]
    fn rejects_out_of_order() {
        let mut r = recording();
        r.events.push(Event {
            at_ms: 10,
            ..r.events[0].clone()
        });
        r.events.push(Event {
            at_ms: 5,
            ..r.events[0].clone()
        });
        assert!(r.validate().is_err());
    }
    #[test]
    fn roundtrip_and_does_not_record_replay() {
        let r = recording();
        assert!(r.validate().is_ok());
        let mut s = Session {
            recording: Some(serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap()),
            recording_since: Some(Instant::now()),
            applying: true,
            ..Default::default()
        };
        s.capture("start", "");
        assert_eq!(s.recording.as_ref().unwrap().events.len(), 1);
        s.recording_since = None;
        s.playing_since = Some(Instant::now());
        assert_eq!(s.due().len(), 1);
        assert!(s.due().is_empty());
    }
}
