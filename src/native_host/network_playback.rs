use super::*;
use crate::playback::Playback;
type Block = [[f32; pd_runtime::native::AUDIO_CHANNELS]; 64];

const CREATION: &str = "test-javascript-creation";

// The bundled onload script issues two adds and a connect. Only these
// intermediate layouts belong to the example. Other edits remain local.
fn creation_layouts() -> &'static [u32; 4] {
    static STAGES: std::sync::OnceLock<[u32; 4]> = std::sync::OnceLock::new();
    STAGES.get_or_init(|| creation_documents().map(|doc| crate::playback::layout(&doc).0))
}

fn creation_documents() -> [LiveDocument; 4] {
    let mut source = include_str!("../../patches/tests/javascript-creation.pd").to_owned();
    [
            "",
            "\n#X obj 80 360 bng 28 250 50 0 gpui-js-created-trigger empty js\\ creation 0 -12 0 12 #fcfcfc #000000 #000000;",
            "\n#X obj 80 430 js onbang;",
            "\n#X connect 6 0 7 0;",
        ].map(|step| {
            source.push_str(step);
            let mut patch = crate::model::Patch::parse(&source).expect("bundled creation test");
            patch.ensure_ids(&mut 1);
            LiveDocument::new(&patch, false, true)
        })
}

const DEMO: &str = "editor-demo";

fn demo_layout() -> u32 {
    static LAYOUT: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *LAYOUT.get_or_init(|| {
        let mut p =
            crate::model::Patch::parse(include_str!("../../patches/editor-demo.pd")).unwrap();
        p.ensure_ids(&mut 1);
        crate::playback::layout(&LiveDocument::new(&p, false, true)).0
    })
}

impl crate::playback::Transport {
    // pd.load replaces the graph synchronously, before document-name and
    // pd.start identify it. Never advertise that graph under the old test ID.
    pub(super) fn replacement_id(id: Option<String>, layout: u32) -> Option<String> {
        if id.as_deref() == Some(CREATION) && layout == demo_layout() {
            return Some(DEMO.into());
        }
        id
    }

    pub(super) fn start_document(&mut self, doc: &LiveDocument, example: Option<String>) {
        if doc.replace_document
            || self.frame.is_none()
            || self.frame.as_ref().is_some_and(|p| {
                p.example != example
                    && example.as_deref() == Some(DEMO)
                    && p.layout == demo_layout()
            })
        {
            self.begin(doc, example);
        }
    }

    fn message_control(&self, receiver: &str) -> Option<u32> {
        let frame = self.frame.as_ref()?;
        if let Some(id) = receiver
            .strip_prefix("__gpui_in_")
            .and_then(|s| s.parse().ok())
        {
            // Only the host executes the graph-generating bang. Viewers get
            // the resulting revision instead of running competing scripts.
            if frame.example.as_deref() == Some(CREATION) && self.id(6) == Some(id) {
                return None;
            }
            return Some(id);
        }
        if frame.example.as_deref() != Some(DEMO) || frame.layout != demo_layout() {
            return None;
        }
        self.id(match receiver {
            "js-demo-trigger" => 2,
            "js-demo-gate" => 3,
            "js-demo-frequency" => 4,
            _ => return None,
        })
    }

    pub(super) fn advancing_creation(&self, layout: u32) -> bool {
        let Some(current) = self
            .frame
            .as_ref()
            .filter(|p| p.example.as_deref() == Some(CREATION))
        else {
            return false;
        };
        let stages = creation_layouts();
        stages
            .iter()
            .position(|&l| l == current.layout)
            .is_some_and(|i| stages[i + 1..].contains(&layout))
    }

    pub(super) fn defer_creation(&mut self, frame: &Playback, age: f64) -> bool {
        if frame.example.as_deref() != Some(CREATION) || !self.advancing_creation(frame.layout) {
            return false;
        }
        self.remote = Some(frame.generation);
        self.deferred = Some((frame.clone(), age, std::time::Instant::now()));
        true
    }

    pub(super) fn advance_creation(&mut self, doc: &LiveDocument) -> Option<bool> {
        let deferred = self.deferred.take();
        let remote = self.remote;
        self.begin(doc, Some(CREATION.into()));
        self.remote = remote;
        let (frame, age, at) = deferred?;
        let age = age + at.elapsed().as_secs_f64() * 1000.;
        if self.accept(&frame, age) {
            return Some(frame.running);
        }
        self.defer_creation(&frame, age);
        None
    }
}

impl State {
    pub(super) fn delta(&mut self) -> Option<Playback> {
        let t = &self.playback;
        let f = t.frame.as_ref()?;
        let last = f.events.last()?.seq;
        if t.lead_ms == 0 || last <= t.published {
            return None;
        }
        let first = f.events.partition_point(|e| e.seq <= t.published);
        let slider = f.events[first..].iter().all(|e|matches!(t.audience.get(e.slot as usize),Some(Some(crate::audience::Rule::Continuous(..)))));
        if slider && t.last_slider.is_some_and(|at|at.elapsed().as_millis()<60) {
            return None;
        }
        let start = first.min(f.events.len().saturating_sub(6));
        let delta = Playback {
            generation: f.generation,
            layout: f.layout,
            example: None,
            running: self.running,
            ms: t.audible_ms(self.rate),
            baseline: Vec::new(),
            events: f.events[start..].to_vec(),
        };
        if slider { self.playback.last_slider=Some(std::time::Instant::now()); }
        self.playback.published = last;
        Some(delta)
    }

    pub(super) fn queue_control(&mut self, m: &serde_json::Value) -> bool {
        let Some(id) = m["receiver"]
            .as_str()
            .and_then(|r| self.playback.message_control(r))
        else {
            return false;
        };
        let value = match m["selector"].as_str() {
            Some("bang") => None,
            Some("float") => match m["values"][0].as_f64() {
                Some(v) if (v as f32).is_finite() => Some(v as f32),
                _ => return false,
            },
            _ => return false,
        };
        self.playback.record(self.rate, id, value)
    }

    pub(super) fn render_synced(&mut self, input: &Block) -> Block {
        // Advance the actual Pd scheduler, including delays, metros and signal state.
        // Limit silent catch-up work per callback. Ignore jitter under 25 ms.
        let target = self
            .playback
            .target
            .map(|(ms, at)| ms + at.elapsed().as_secs_f64() * 1000. + self.playback.output_ms());
        for step in 0..=8 {
            let pos = self.playback.frames as f64 * 1000. / self.rate as f64;
            if target.is_some_and(|t| pos > t + 25.) {
                return [[0.; pd_runtime::native::AUDIO_CHANNELS]; 64];
            }
            // While following live, align events with the predicted speaker
            // deadline even inside the playhead correction deadband.
            let event_pos = target.filter(|t| (*t - pos).abs() <= 25.).unwrap_or(pos);
            while self
                .playback
                .pending
                .front()
                .is_some_and(|e| e.ms as f64 <= event_pos)
            {
                let e = self.playback.pending.pop_front().unwrap();
                #[cfg(any(debug_assertions, feature = "pd-timing"))]
                if self
                    .playback
                    .frame
                    .as_ref()
                    .and_then(|f| f.example.as_deref())
                    == Some("vd-latency-probe")
                {
                    self.playback
                        .probe
                        .push((e.seq, "render", std::time::Instant::now(), e.ms));
                }
                if let Some(id) = self.playback.id(e.slot) {
                    if self.playback.feedback.len()<128 {
                        self.playback.feedback.push((id,e.value.unwrap_or(1.)));
                    }
                    self.playback.rendered=Some(e.clone());
                    let receiver = format!("__gpui_in_{id}");
                    let _ = match e.value {
                        Some(v) => self
                            .engine
                            .message(&receiver, "float", &[serde_json::json!(v)]),
                        None => self.engine.message(&receiver, "bang", &[]),
                    };
                }
            }
            let behind = target.is_some_and(|t| pos + 25. < t);
            let block = self.engine.render_audio_input(if behind {
                &[[0.; pd_runtime::native::AUDIO_CHANNELS]; 64]
            } else {
                input
            });
            self.playback.frames += 64;
            if !behind {
                return block;
            }
            if step == 8 {
                break;
            }
        }
        [[0.; pd_runtime::native::AUDIO_CHANNELS]; 64]
    }
}

impl NativeHost {
    #[cfg(any(debug_assertions, feature = "pd-timing"))]
    pub fn probe_control(&self, slot: u32, value: Option<f32>) -> Result<(), String> {
        let id = self
            .audio
            .borrow()
            .as_ref()
            .and_then(|a| a.state.lock().ok()?.playback.id(slot))
            .ok_or("Probe unavailable")?;
        let (selector, values) = if let Some(v) = value {
            ("float", vec![v])
        } else {
            ("bang", vec![])
        };
        self.dispatch("message",&serde_json::json!({"receiver":format!("__gpui_in_{id}"),"selector":selector,"values":values}).to_string())
    }
    #[cfg(any(debug_assertions, feature = "pd-timing"))]
    pub fn probe_samples(&self) -> Vec<(u64, &'static str, std::time::Instant, u64)> {
        let audio = self.audio.borrow();
        let Some(a) = audio.as_ref() else {
            return vec![];
        };
        let Ok(mut s) = a.state.try_lock() else {
            return vec![];
        };
        std::mem::take(&mut s.playback.probe)
    }

    /// A short redundant suffix lets a later update recover a missed drag
    /// packet. Never discard new bangs just because the UI was busy.
    pub fn control_delta(&self) -> Option<Playback> {
        let audio = self.audio.borrow();
        let mut state = audio.as_ref()?.state.try_lock().ok()?;
        state.delta()
    }

    pub fn control_sender(&self, send: Option<Box<dyn Fn(Playback)>>) {
        self.publish_control.replace(send);
    }

    pub fn control_receiver(&self) -> Option<impl Fn(Playback, f64) -> bool + Send + Sync + use<>> {
        let node = Arc::downgrade(&self.audio.borrow().as_ref()?.state);
        Some(move |mut frame: Playback, age: f64| {
            let Some(node) = node.upgrade() else {
                return false;
            };
            let mut state = node.lock().unwrap();
            if state.playback.remote != Some(frame.generation) || !state.running || !frame.running {
                return false;
            }
            frame.example = state
                .playback
                .frame
                .as_ref()
                .and_then(|f| f.example.clone());
            state.playback.accept(&frame, age)
        })
    }
    #[cfg(any(debug_assertions, feature="pd-timing"))]
    pub fn rendered_control(&self)->Option<crate::playback::Event>{
        self.audio.borrow().as_ref()?.state.lock().ok()?.playback.rendered.clone()
    }

    pub fn audience_input(&self, input: crate::audience::Input) -> Option<u64> {
        let audio = self.audio.borrow();
        let mut state = audio.as_ref()?.state.lock().ok()?;
        let rate = state.rate;
        if !state.running { return None; }
        let t = &mut state.playback;
        let frame = t.frame.as_ref()?;
        if t.remote.is_some() || t.lead_ms == 0 || (input.generation,input.layout) != (frame.generation,frame.layout) { return None; }
        let id = t.id(input.slot)?;
        if !(*t.audience.get(input.slot as usize)?)?.accepts(input.value) {
            return None;
        }
        if !t.record(rate,id,input.value) { return None; }
        Some(t.frame.as_ref()?.events.last()?.seq)
    }

    pub fn playback_snapshot(&self) -> Option<Playback> {
        let audio = self.audio.borrow();
        let mut state = audio.as_ref()?.state.lock().ok()?;
        let mut f = state.playback.frame.clone()?;
        f.ms = state.playback.audible_ms(state.rate);
        f.running = state.running;
        state.playback.published = f.events.last().map_or(0, |e| e.seq);
        Some(f)
    }

    pub fn playback_role(
        &self,
        host: bool,
        connected: bool,
        ready_rtt_ms: Option<f64>,
        delivery_ms: Option<f64>,
    ) {
        if !connected || host {
            self.incoming.take();
        }
        if let Some(a) = self.audio.borrow().as_ref() {
            let Ok(mut s) = a.state.try_lock() else {
                return;
            };
            let rtt = ready_rtt_ms.filter(|_| host);
            s.playback.lead_ms = crate::playback::adaptive_lead(rtt, delivery_ms);
            if !connected || host {
                s.playback.deferred = None;
                // Ownership belongs to the document, not the connection.
                // Local edits and document replacement clear it separately.
            }
            if (!connected || host) && s.playback.remote.take().is_some() {
                s.playback.target = None;
                s.playback.pending.clear();
            }
        }
    }

    fn installed_example(&self, frame: &Playback) -> bool {
        self.examples.borrow().iter().any(|e| {
            frame.example.as_ref() == Some(&e.id) && self.storage.join("pd").join(&e.path).is_file()
        })
    }

    pub fn follow_playback(&self, f: Playback, age: f64) -> Result<(), String> {
        if !f.valid() || !age.is_finite() {
            return Err("Invalid Pd playback state".into());
        }
        if self.loading.get() {
            // Coalesce remote switches during a remote load. Leave local work
            // alone and never accept a path or source from a peer.
            let mut pending = self.incoming.borrow_mut();
            if let Some((old, _, _)) = pending.as_ref() {
                if old.example == f.example || (f.running && self.installed_example(&f)) {
                    *pending = Some((f, age, std::time::Instant::now()));
                }
            }
            return Ok(());
        }
        if let Some(a) = self.audio.borrow().as_ref() {
            let mut s = a.state.lock().unwrap();
            if s.playback
                .frame
                .as_ref()
                .is_some_and(|own| own.example.is_none())
                && !s.playback.session_document
                && f.example.is_some()
            {
                return Ok(());
            }
            if s.playback.remote.is_some() && s.playback.defer_creation(&f, age) {
                return Ok(());
            }
            let generated = f.example.as_deref() == Some(CREATION)
                && s.playback.remote.is_some()
                && s.playback
                    .frame
                    .as_ref()
                    .is_some_and(|p| p.layout == f.layout);
            if ((s.playback.remote == Some(f.generation) || generated)
                && s.playback
                    .frame
                    .as_ref()
                    .is_some_and(|p| p.example == f.example))
                || f.example.is_none()
            {
                // A matching custom patch may have been playing independently
                // before joining. Start its scheduler from a clean local copy.
                if f.example.is_none()
                    && s.playback.remote != Some(f.generation)
                    && s.playback
                        .frame
                        .as_ref()
                        .is_some_and(|p| p.example.is_none() && p.layout == f.layout)
                    && let Some(doc) = self.transport.borrow().as_ref()
                    && crate::playback::layout(doc).0 == f.layout
                {
                    s.engine
                        .editor_load(doc.clone(), &self.directory.borrow())?;
                    s.engine.set_dsp(true)?;
                    let session = s.playback.session_document;
                    s.playback.begin(doc, None);
                    s.playback.session_document = session;
                    s.feed = Default::default();
                }
                if s.playback.accept(&f, age) {
                    s.playback.deferred = None;
                    s.running = f.running;
                }
                return Ok(());
            }
        }
        let Some(id) = f.example.clone() else {
            return Ok(());
        };
        // Network peers cannot supply paths, patch source or arbitrary receivers.
        if !self.installed_example(&f) || !f.running {
            return Ok(());
        }
        self.incoming
            .replace(Some((f, age, std::time::Instant::now())));
        if let Err(e) = self.dispatch("example", &id) {
            self.incoming.take();
            return Err(e);
        }
        Ok(())
    }
}

#[test]
fn bundled_creation_waits_for_the_browser_layout() {
    let [base, button, action, connected] = creation_documents();
    let mut t = crate::playback::Transport::default();
    t.begin(&base, Some(CREATION.into()));
    let mut frame = t.frame.clone().unwrap();
    frame.layout = 2123379116; // Chrome live-document after the installed script ran.
    frame.generation = 99;
    assert!(!t.accept(&frame, 0.));
    assert!(t.defer_creation(&frame, 0.), "{:?}", creation_layouts());
    assert!(!t.advancing_creation(123));
    for doc in [&button, &action] {
        assert!(t.advancing_creation(crate::playback::layout(doc).0));
        assert_eq!(t.advance_creation(doc), None);
    }
    assert_eq!(t.advance_creation(&connected), Some(true));
    assert_eq!(t.remote, Some(99));
    assert!(t.deferred.is_none());
    assert_eq!(t.frame.unwrap().example, frame.example);
}

#[test]
fn onbang_publishes_generated_example_revision_and_controls() {
    let original =
        crate::model::Patch::parse(include_str!("../../patches/tests/javascript-creation.pd"))
            .unwrap();
    let script = crate::patch_script::read(&original, "onbang").unwrap();
    let generated = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let source = generated.clone();
    crate::native_js::run(&script, move |name, arg| {
        if name == "load" {
            *source.borrow_mut() = arg.to_owned();
        }
        Ok(if name == "current" {
            r#"{"nodes":[{"text":"js onbang"}]}"#.into()
        } else {
            String::new()
        })
    })
    .unwrap();
    let mut p = crate::model::Patch::parse(&generated.borrow()).unwrap();
    p.ensure_ids(&mut 200);
    let mut doc = LiveDocument::new(&p, false, true);
    let mut t = crate::playback::Transport::default();
    let creation = creation_documents().into_iter().last().unwrap();
    t.begin(&creation, Some(CREATION.into()));
    let before = t.frame.as_ref().unwrap().generation;
    assert_eq!(
        t.message_control(&format!("__gpui_in_{}", creation.nodes[6].id)),
        None
    );
    let layout = crate::playback::layout(&doc).0;
    assert_eq!(layout, demo_layout());
    let id = crate::playback::Transport::replacement_id(Some(CREATION.into()), layout);
    t.begin(&doc, id);
    doc.replace_document = false;
    t.start_document(&doc, Some(DEMO.into()));
    let after = t.frame.as_ref().unwrap().generation;
    assert!(after > before);
    assert_eq!(t.frame.as_ref().unwrap().example.as_deref(), Some(DEMO));
    for receiver in ["js-demo-trigger", "js-demo-frequency", "js-demo-gate"] {
        let id = t.message_control(receiver).unwrap();
        assert!(
            doc.nodes
                .iter()
                .any(|n| n.id == id && n.text.split_whitespace().any(|s| s == receiver))
        );
        t.record(48000, id, Some(1.));
    }
    assert_eq!(t.frame.as_ref().unwrap().events.len(), 3);
    doc.replace_document = true;
    t.start_document(&doc, Some(DEMO.into()));
    assert!(t.frame.as_ref().unwrap().generation > after);
    assert!(t.frame.unwrap().events.is_empty());
}
