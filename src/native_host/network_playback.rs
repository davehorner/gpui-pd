use super::*;
use crate::playback::Playback;
type Block = [[f32; pd_runtime::native::AUDIO_CHANNELS]; 64];

impl State {
    pub(super) fn delta(&mut self) -> Option<Playback> {
        let t = &self.playback;
        let f = t.frame.as_ref()?;
        let last = f.events.last()?.seq;
        if t.lead_ms == 0 || last <= t.published {
            return None;
        }
        let first = f.events.partition_point(|e| e.seq <= t.published);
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
        self.playback.published = last;
        Some(delta)
    }

    pub(super) fn queue_control(&mut self, m: &serde_json::Value) -> bool {
        let Some(id) = m["receiver"]
            .as_str()
            .and_then(|r| r.strip_prefix("__gpui_in_"))
            .and_then(|s| s.parse().ok())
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
                && f.example.is_some()
            {
                return Ok(());
            }
            if (s.playback.remote == Some(f.generation)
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
                    s.playback.begin(doc, None);
                    s.feed = Default::default();
                }
                if s.playback.accept(&f, age) {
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
