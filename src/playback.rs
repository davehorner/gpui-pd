//! Compact host-authoritative transport. Positions are milliseconds of rendered DSP.
use serde::{Deserialize, Serialize};

/// Half a round trip for delivery, a quarter for jitter, plus the UI,
/// networking and DSP scheduling budget. No peer means local execution.
pub fn control_lead_ms(ready_rtt_ms: Option<f64>) -> u64 {
    match ready_rtt_ms {
        Some(rtt) if rtt.is_finite() && rtt >= 0. => {
            (30.0 + 0.75 * rtt).ceil().clamp(36., 160.) as u64
        }
        _ => 0,
    }
}

/// Include the measured delivery tail and a callback margin without
/// letting one congested link make the local instrument unresponsive.
pub fn adaptive_lead(rtt: Option<f64>, delivery: Option<f64>) -> u64 {
    let floor = control_lead_ms(rtt);
    if floor == 0 {
        return 0;
    }
    let observed = delivery.filter(|v| v.is_finite() && *v >= 0.).unwrap_or(0.);
    floor.max((observed + 12.).ceil().min(160.) as u64)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub seq: u64,
    pub ms: u64,
    pub slot: u32,
    pub value: Option<f32>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Playback {
    pub example: Option<String>,
    pub layout: u32,
    pub generation: u64,
    pub ms: u64,
    pub running: bool,
    // Older slider positions form the baseline before the recent event log.
    pub baseline: Vec<Event>,
    pub events: Vec<Event>,
}
impl Playback {
    pub fn valid(&self) -> bool {
        self.example.as_ref().is_none_or(|id| id.len() <= 128)
            && self.ms <= 604800000
            && self.events.len() <= 32
            && self.baseline.len() <= 32
            && self.baseline.iter().all(|e| e.value.is_some())
            && self
                .baseline
                .iter()
                .chain(&self.events)
                .all(|e| e.seq > 0 && e.ms <= self.ms + 1000 && e.value.is_none_or(f32::is_finite))
            && self
                .events
                .windows(2)
                .all(|w| w[0].seq < w[1].seq && w[0].ms <= w[1].ms)
    }
}

#[cfg(not(target_family = "wasm"))]
mod recorder {
    use super::*;
    use crate::live::LiveDocument;
    use std::collections::VecDeque;

    pub(super) fn output_trim(raw: Option<&str>) -> f64 {
        raw.and_then(|s| s.parse::<f64>().ok())
            .filter(|v| v.is_finite() && v.abs() <= 250.)
            .unwrap_or(0.)
    }
    #[derive(Default)]
    pub(crate) struct Transport {
        pub frame: Option<Playback>,
        pub frames: u64,
        pub output_at: Option<std::time::Instant>,
        pub target: Option<(f64, std::time::Instant)>,
        pub remote: Option<u64>,
        pub pending: VecDeque<Event>,
        pub lead_ms: u64,
        pub seen: u64,
        pub published: u64,
        #[cfg(any(debug_assertions, feature = "pd-timing"))]
        pub probe: Vec<(u64, &'static str, std::time::Instant, u64)>,
        pub slots: Vec<Option<u32>>,
    }
    impl Transport {
        pub fn begin(&mut self, doc: &LiveDocument, example: Option<String>) {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let lead_ms = self.lead_ms;
            *self = Self {
                lead_ms,
                ..Default::default()
            };
            let (hash, slots) = layout(doc);
            self.slots = slots;
            self.frame = Some(Playback {
                example,
                layout: hash,
                generation: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                ms: 0,
                running: true,
                baseline: vec![],
                events: vec![],
            });
        }
        pub fn output_ms(&self) -> f64 {
            self.output_at.map_or(0., |at| {
                at.saturating_duration_since(std::time::Instant::now())
                    .as_secs_f64()
                    * 1000.
            })
        }
        pub fn audible_ms(&self, rate: u32) -> u64 {
            let pos = self.frames * 1000 / rate as u64;
            pos.saturating_sub(self.output_ms().round() as u64)
        }
        pub fn id(&self, slot: u32) -> Option<u32> {
            self.slots.get(slot as usize).copied().flatten()
        }
        pub fn record(&mut self, rate: u32, id: u32, value: Option<f32>) -> bool {
            let Some(slot) = self.slots.iter().position(|n| *n == Some(id)) else {
                return false;
            };
            let Some(f) = self.frame.as_mut() else {
                return false;
            };
            if self.remote.is_some() {
                return false;
            }
            let now = self.frames * 1000 / rate as u64;
            let ms = (now + self.lead_ms).max(f.events.last().map_or(0, |e| e.ms));
            let e = Event {
                seq: f.events.last().map_or(1, |e| e.seq + 1),
                ms,
                slot: slot as u32,
                value,
            };
            // Coalesce drag samples within a video frame. Bangs are discrete.
            if value.is_some()
                && f.events.last().is_some_and(|p| {
                    p.seq > self.published
                        && p.slot == e.slot
                        && p.value.is_some()
                        && ms / 35 == p.ms / 35
                        && p.ms > now
                })
            {
                f.events.pop();
                self.pending.pop_back();
            }
            if f.events.len() == 32 {
                let old = f.events.remove(0);
                if old.value.is_some() {
                    f.baseline.retain(|b| b.slot != old.slot);
                    if f.baseline.len() == 32 {
                        f.baseline.remove(0);
                    }
                    f.baseline.push(old);
                }
            }
            f.events.push(e.clone());
            if self.lead_ms > 0 {
                if self.pending.len() >= 128 {
                    self.pending.pop_front();
                }
                #[cfg(any(debug_assertions, feature = "pd-timing"))]
                if f.example.as_deref() == Some("vd-latency-probe") {
                    self.probe
                        .push((e.seq, "input", std::time::Instant::now(), e.ms));
                }
                self.pending.push_back(e);
            }
            self.lead_ms > 0
        }
        pub fn accept(&mut self, f: &Playback, age: f64) -> bool {
            if !f.valid()
                || self
                    .frame
                    .as_ref()
                    .is_none_or(|own| own.layout != f.layout || own.example != f.example)
            {
                return false;
            }
            if self.remote != Some(f.generation) {
                self.seen = 0;
                self.pending.clear();
                self.remote = Some(f.generation);
            }
            for e in f.baseline.iter().chain(&f.events) {
                if e.seq > self.seen {
                    self.seen = e.seq;
                    if self.id(e.slot).is_some() {
                        if self.pending.len() >= 128 {
                            self.pending.pop_front();
                        }
                        #[cfg(any(debug_assertions, feature = "pd-timing"))]
                        if f.example.as_deref() == Some("vd-latency-probe") {
                            self.probe
                                .push((e.seq, "receive", std::time::Instant::now(), e.ms));
                        }
                        self.pending.push_back(e.clone());
                    }
                }
            }
            // Residual acoustic delay after driver compensation. Positive
            // values advance this follower. Read once, outside the audio callback.
            static TRIM: std::sync::LazyLock<f64> = std::sync::LazyLock::new(|| {
                output_trim(std::env::var("GPUI_PD_OUTPUT_TRIM_MS").ok().as_deref())
            });
            self.target = Some((
                (f.ms as f64
                    + if f.running {
                        age.clamp(0., 3000.) + *TRIM
                    } else {
                        0.
                    })
                .max(0.),
                std::time::Instant::now(),
            ));
            true
        }
    }
}
#[cfg(not(target_family = "wasm"))]
pub(crate) use recorder::Transport;

pub(crate) fn layout(doc: &crate::live::LiveDocument) -> (u32, Vec<Option<u32>>) {
    let mut slots = Vec::new();
    // Session-local Pd IDs differ between peers. Hash wiring by node position.
    let indices: std::collections::HashMap<u32, u32> = doc
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id, i as u32 + 1))
        .collect();
    let position = |id: &u32| indices.get(id).copied().unwrap_or(0);
    let mut hash = 2166136261u32;
    for wire in &doc.wires {
        for word in [
            position(&wire.from),
            wire.outlet as u32,
            position(&wire.to),
            wire.inlet as u32,
        ] {
            hash = (hash ^ word).wrapping_mul(16777619);
        }
    }
    for n in &doc.nodes {
        hash = (hash ^ position(&n.parent)).wrapping_mul(16777619);
        for b in n.creation_signature().bytes().chain([0]) {
            hash = (hash ^ b as u32).wrapping_mul(16777619);
        }
        let control = matches!(n.kind.as_str(), "floatatom" | "msg")
            || (n.kind == "obj"
                && matches!(
                    n.text.split_whitespace().next(),
                    Some("hsl" | "vsl" | "bng" | "tgl" | "nbx" | "hradio" | "vradio")
                ));
        slots.push(control.then_some(n.id));
    }

    (hash, slots)
}

#[cfg(target_family = "wasm")]
pub fn detach_browser() {
    let _ = crate::dispatch("session-detach", "");
}

#[cfg(target_family = "wasm")]
pub fn follow_browser(frame: Playback, age: f64) {
    if frame.valid() && age.is_finite() {
        let _ = crate::dispatch(
            "session-playback",
            &serde_json::json!({"frame":frame,"age":age.clamp(0.,3000.)}).to_string(),
        );
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    #[test]
    fn output_trim_rejects_invalid_or_extreme_values() {
        for raw in [None, Some("NaN"), Some("inf"), Some("999")] {
            assert_eq!(recorder::output_trim(raw), 0.);
        }
        assert_eq!(recorder::output_trim(Some("-18.5")), -18.5);
        assert_eq!(recorder::output_trim(Some("31")), 31.);
    }
    #[test]
    fn lead_tracks_round_trip_with_a_bounded_jitter_margin() {
        assert_eq!(adaptive_lead(None, Some(90.)), 0);
        assert_eq!(adaptive_lead(Some(10.), Some(65.)), 77);
        assert_eq!(adaptive_lead(Some(10.), Some(500.)), 160);
        assert_eq!(control_lead_ms(None), 0);
        assert_eq!(control_lead_ms(Some(4.)), 36);
        assert_eq!(control_lead_ms(Some(40.)), 60);
        assert_eq!(control_lead_ms(Some(100.)), 105);
        assert_eq!(control_lead_ms(Some(400.)), 160);
        assert_eq!(control_lead_ms(Some(f64::NAN)), 0);
    }
    fn transport(first: u32) -> Transport {
        let mut patch = crate::model::Patch::parse(
            "#N canvas 0 0 300 200 10;\n#X floatatom 10 10 5 0 0 0 - - - 0;\n#X obj 10 50 bng;\n",
        )
        .unwrap();
        let mut id = first;
        patch.ensure_ids(&mut id);
        let mut t = Transport::default();
        t.begin(&crate::live::LiveDocument::new(&patch, false, true), None);
        t
    }
    #[test]
    fn late_join_keeps_slider_baseline_and_only_recent_bangs() {
        let mut host = transport(1);
        host.lead_ms = control_lead_ms(Some(16.));
        let slider = host.id(0).unwrap();
        let bang = host.id(1).unwrap();
        assert!(host.record(48000, slider, Some(7.)));
        for _ in 0..50 {
            assert!(host.record(48000, bang, None));
        }
        let frame = host.frame.unwrap();
        let mut peer = transport(900);
        assert!(peer.accept(&frame, 25.));
        assert_eq!(peer.pending.len(), 33);
        assert_eq!(peer.pending.front().unwrap().value, Some(7.));
        assert_ne!(peer.id(0), Some(slider));
        peer.pending.clear();
        assert!(peer.accept(&frame, 30.));
        assert!(peer.pending.is_empty());
        let mut changed = frame.clone();
        changed.layout ^= 1;
        assert!(!peer.accept(&changed, 30.));
        changed = frame;
        changed.events[0].value = Some(f32::NAN);
        assert!(!peer.accept(&changed, 0.));
    }
}
