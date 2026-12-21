//! UI-thread bridge between a shared canvas and the embedding session.
use crate::{live::LiveDocument, model::Patch, playback::layout};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
};
use web_time::Instant;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Input {
    pub generation: u64,
    pub layout: u32,
    pub slot: u32,
    pub value: Option<f32>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Mark {
    pub input: Input,
    pub color: u32,
    pub seq: u64,
}
impl Mark {
    pub(crate) fn fill(&self) -> u32 {
        ((self.color & 0xfefefe) >> 1) + 0x808080
    }
}

#[derive(Default)]
struct Audience {
    anchor: Option<(u64, u32)>,
    viewer: bool,
    play: bool,
    pending: VecDeque<(Input, bool)>,
    last_slider: Option<Instant>,
    drawing: std::collections::BTreeMap<(u32, u32), f32>,
    last_draw: Option<Instant>,
    marks: HashMap<u32, (Mark, Instant)>,
}
thread_local! {static STATE: RefCell<Audience> = RefCell::default();}
pub fn configure(anchor: Option<(u64, u32)>, viewer: bool, play: bool) {
    STATE.with_borrow_mut(|s| {
        if (s.anchor, s.viewer, s.play) != (anchor, viewer, play) {
            *s = Audience {
                anchor,
                viewer,
                play,
                ..Default::default()
            };
        }
    });
}
pub fn take() -> Option<Input> {
    STATE.with_borrow_mut(|s| {
        if s.pending.front()?.1 {
            // Leave room for clock probes. A queued bang flushes its preceding value.
            if s.pending.len() == 1 && s.last_slider.is_some_and(|t| t.elapsed().as_millis() < 65) {
                return None;
            }
            s.last_slider = Some(Instant::now());
        }
        s.pending.pop_front().map(|(input, _)| input)
    })
}
pub fn mark(m: Mark) {
    STATE.with_borrow_mut(|s| {
        if s.play
            && s.anchor == Some((m.input.generation, m.input.layout))
            && s.marks
                .get(&m.input.slot)
                .is_none_or(|(old, _)| old.seq < m.seq)
        {
            s.marks.insert(m.input.slot, (m, Instant::now()));
        }
    });
}
pub(crate) fn capture(patch: &Patch, id: u32, selector: &str, values: &[crate::Atom]) -> bool {
    STATE.with_borrow_mut(|s| {
        if !s.viewer {
            return false;
        }
        let Some((generation, hash)) = s.anchor else {
            return false;
        };
        let doc = LiveDocument::new(patch, false, false);
        let (local, slots) = layout(&doc);
        if local != hash {
            return false;
        }
        let Some(slot) = slots.iter().position(|n| *n == Some(id)) else {
            return false;
        };
        let Some(rule) = bounds(&doc.nodes[slot]) else {
            return doc.nodes[slot].kind == "msg"
                || doc.nodes[slot].text.contains("gpui-js-created-trigger");
        };
        let continuous = matches!(rule, Rule::Continuous(..));
        let value = match selector {
            "bang" => None,
            "float" => match values.first() { Some(crate::Atom::Float(v)) => Some(*v), _ => None },
            _ => return false,
        };
        if s.play && rule.accepts(value) {
            let input = Input {
                generation,
                layout: hash,
                slot: slot as u32,
                value,
            };
            if continuous {
                // Independent drags can interleave. Never cross a discrete action.
                if let Some(i) = s
                    .pending
                    .iter()
                    .enumerate()
                    .rev()
                    .take_while(|(_, (_, drag))| *drag)
                    .find_map(|(i, (old, _))| (old.slot == input.slot).then_some(i))
                {
                    s.pending.remove(i);
                }
            }
            if s.pending.len() < 32 {
                s.pending.push_back((input, continuous));
            }
        }
        true
    })
}
pub(crate) fn highlights(patch: &Patch) -> HashMap<u32, Mark> {
    STATE.with_borrow(|s| {
        let mut map = HashMap::new();
        if !s
            .marks
            .values()
            .any(|(_, at)| at.elapsed().as_millis() < 800)
        {
            return map;
        }
        let doc = LiveDocument::new(patch, false, false);
        let (hash, _) = layout(&doc);
        for (m, at) in s.marks.values() {
            if hash == m.input.layout && at.elapsed().as_millis() < 800 {
                if let Some(n) = doc.nodes.get(m.input.slot as usize) {
                    map.insert(n.id, *m);
                }
            }
        }
        map
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Rule {
    Bang,
    Toggle(f32),
    Radio(usize),
    Continuous(f32, f32),
}
impl Rule {
    pub fn accepts(self, value: Option<f32>) -> bool {
        match (self, value) {
            (Self::Bang, None) => true,
            (Self::Toggle(on), Some(v)) => v == 0. || v == on,
            (Self::Radio(count), Some(v)) => v >= 0. && v < count as f32 && v.fract() == 0.,
            (Self::Continuous(lo, hi), Some(v)) => v.is_finite() && (lo..=hi).contains(&v),
            _ => false,
        }
    }
}
pub(crate) fn bounds(n: &crate::live::LiveNode) -> Option<Rule> {
    let range = |lo: f32, hi: f32| {
        (lo.is_finite() && hi.is_finite()).then_some(Rule::Continuous(lo.min(hi), lo.max(hi)))
    };
    // A message box is clicked by delivering a bang to the installed object.
    // Addressed messages can target Pd itself and remain host-only.
    if n.kind == "msg" {
        return (!n.text.contains(';')).then_some(Rule::Bang);
    }
    if n.kind == "floatatom" {
        let args = crate::model::atoms(&n.text);
        let bound = |i: usize| args.get(i).map_or(Some(0.), |a| a.parse::<f32>().ok());
        let (lo, hi) = (bound(1)?, bound(2)?);
        return if lo == 0. && hi == 0. {
            range(f32::MIN, f32::MAX)
        } else {
            range(lo, hi)
        };
    }
    if n.kind != "obj" {
        return None;
    }
    // Use the same defaults, orientation and range parsing as the editor.
    let widget = crate::model::Node {
        kind: n.kind.clone(),
        text: n.text.clone(),
        x: n.x,
        y: n.y,
    }
    .widget()?;
    match widget.name.as_str() {
        "bng" if !n.text.contains("gpui-js-created-trigger") => Some(Rule::Bang),
        "tgl" => Some(Rule::Toggle(
            if widget.high.is_finite() && widget.high != 0. {
                widget.high
            } else {
                1.
            },
        )),
        "hradio" | "vradio" => Some(Rule::Radio(widget.count)),
        "hsl" | "vsl" | "nbx" | "knob" => range(widget.low, widget.high),
        _ => None,
    }
}

#[cfg(test)]
#[test]
fn viewer_gestures_are_scoped_and_coalesced() {
    let mut patch = Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
    patch.ensure_ids(&mut 90);
    let doc = LiveDocument::new(&patch, false, false);
    let (hash, slots) = layout(&doc);
    let slider = slots[4].unwrap();
    let bang = slots[2].unwrap();
    assert_eq!(bounds(&doc.nodes[4]), Some(Rule::Continuous(110., 880.)));
    assert_eq!(bounds(&doc.nodes[2]), Some(Rule::Bang));
    let gate = bounds(&doc.nodes[3]).unwrap();
    assert!(gate.accepts(Some(0.)) && gate.accepts(Some(1.)));
    assert!(!gate.accepts(None) && !gate.accepts(Some(0.5)));
    configure(Some((8, hash)), true, true);
    for v in [0, 1] {
        assert!(capture(
            &patch,
            slots[3].unwrap(),
            "float",
            &[crate::Atom::Float(v as f32)]
        ));
    }
    assert_eq!(take().unwrap().value, Some(0.));
    assert_eq!(take().unwrap().value, Some(1.));
    configure(Some((8, hash)), true, false);
    assert!(capture(&patch, bang, "bang", &[]));
    assert!(take().is_none());
    configure(Some((8, hash)), true, true);
    for v in [200, 330] {
        assert!(capture(&patch, slider, "float", &[crate::Atom::Float(v as f32)]));
    }
    for _ in 0..2 {
        assert!(capture(&patch, bang, "bang", &[]));
    }
    let input = take().unwrap();
    assert_eq!((input.slot, input.value), (4, Some(330.)));
    assert_eq!(take().unwrap().slot, 2);
    assert_eq!(take().unwrap().slot, 2);
    assert!(take().is_none());
    mark(Mark {
        input,
        color: 0x123456,
        seq: 1,
    });
    assert_eq!(highlights(&patch)[&slider].color, 0x123456);
    configure(Some((9, hash)), true, true);
    assert!(highlights(&patch).is_empty());
    configure(None, false, false);
}

#[cfg(test)]
#[test]
fn sustained_drag_retains_release() {
    configure(None, false, false);
    let mut patch = Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
    patch.ensure_ids(&mut 42);
    let (hash, slots) = layout(&LiveDocument::new(&patch, false, false));
    configure(Some((1, hash)), true, true);
    for v in 150..350 {
        capture(&patch, slots[4].unwrap(), "float", &[crate::Atom::Float(v as f32)]);
    }
    assert_eq!(take().unwrap().value, Some(349.));
    capture(
        &patch,
        slots[4].unwrap(),
        "float",
        &[crate::Atom::Float(440 as f32)],
    );
    assert!(take().is_none());
    STATE.with_borrow_mut(|s| s.last_slider = None);
    assert_eq!(take().unwrap().value, Some(440.));
}

#[test]
fn waveform_and_number_controls_follow_patch_bounds() {
    let mut patch = Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
    patch.ensure_ids(&mut 70);
    let doc = LiveDocument::new(&patch, false, false);
    let (hash, slots) = layout(&doc);
    configure(Some((12, hash)), true, true);
    for v in [2., 4., 0., -1., 1.5, 5.] {
        assert!(capture(
            &patch,
            slots[6].unwrap(),
            "float",
            &[crate::Atom::Float(v as f32)]
        ));
    }
    for v in [2., 4., 0.] {
        assert_eq!(take().unwrap().value, Some(v));
    }
    assert!(take().is_none());
    for v in [100., 990., 1001.] {
        assert!(capture(
            &patch,
            slots[7].unwrap(),
            "float",
            &[crate::Atom::Float(v as f32)]
        ));
    }
    assert_eq!(take().unwrap().value, Some(990.));
    assert!(take().is_none());
    let mut node = doc.nodes[7].clone();
    node.text = "vradio 20 0 0 3".into();
    assert_eq!(bounds(&node), Some(Rule::Radio(3)));
    node.text = "else/knob 50 1 -1".into();
    assert_eq!(bounds(&node), Some(Rule::Continuous(-1., 1.)));
    node.kind = "floatatom".into();
    node.text = "5 -10 10 0 - - - 0".into();
    assert_eq!(bounds(&node), Some(Rule::Continuous(-10., 10.)));
    node.text = "5 0 0 0 - - - 0".into();
    let unbounded = bounds(&node).unwrap();
    assert!(unbounded.accepts(Some(-330.)));
    assert!(!unbounded.accepts(Some(f32::INFINITY)));
    assert!(!unbounded.accepts(Some(f32::NAN)));
    node.kind = "msg".into();
    node.text = "; pitch 72".into();
    assert!(bounds(&node).is_none());
    configure(None, false, false);
}

/// A contiguous part of an array. Array IDs are local, so the wire carries
/// only a position in the agreed document, never a Pd receiver name.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stroke {
    pub generation: u64,
    pub layout: u32,
    pub slot: u32,
    pub start: u32,
    pub samples: Vec<f32>,
}
pub const PAGE: usize = 64;
pub const INPUT_SAMPLES: usize = 16;

pub(crate) fn following() -> bool {
    STATE.with_borrow(|s| s.viewer && s.anchor.is_some())
}
pub(crate) fn watch_only() -> bool {
    STATE.with_borrow(|s| s.viewer && s.anchor.is_some() && !s.play)
}
pub(crate) fn draw(patch: &Patch, id: u32, start: usize, samples: &[f32]) {
    STATE.with_borrow_mut(|s| {
        let Some((_, hash)) = s.anchor else { return };
        if s.viewer && !s.play {
            return;
        }
        let doc = LiveDocument::new(patch, false, false);
        if layout(&doc).0 != hash {
            return;
        }
        let Some(slot) = doc
            .nodes
            .iter()
            .position(|n| n.kind == "array" && n.id == id)
        else {
            return;
        };
        for (i, &v) in samples.iter().enumerate() {
            if !v.is_finite() {
                continue;
            }
            let key = (slot as u32, (start + i) as u32);
            if s.drawing.len() < 8192 || s.drawing.contains_key(&key) {
                s.drawing.insert(key, v);
            }
        }
    })
}

pub fn take_stroke() -> Option<Stroke> {
    STATE.with_borrow_mut(|s| {
        let (generation, hash) = s.anchor?;
        if s.viewer && s.last_draw.is_some_and(|t| t.elapsed().as_millis() < 42) {
            return None;
        }
        let (&(slot, start), _) = s.drawing.first_key_value()?;
        let mut samples = Vec::new();
        let limit = if s.viewer { INPUT_SAMPLES } else { PAGE };
        for i in start..start + limit as u32 {
            if i as usize / PAGE != start as usize / PAGE {
                break;
            }
            let Some(v) = s.drawing.remove(&(slot, i)) else {
                break;
            };
            samples.push(v);
        }
        s.last_draw = Some(Instant::now());
        Some(Stroke {
            generation,
            layout: hash,
            slot,
            start,
            samples,
        })
    })
}

impl Stroke {
    pub(crate) fn resolve(&self, patch: &Patch) -> Option<(u32, Vec<usize>, usize)> {
        if self.samples.is_empty() || self.samples.len() > PAGE {
            return None;
        }
        let doc = LiveDocument::new(patch, false, false);
        if layout(&doc).0 != self.layout {
            return None;
        }
        let node = doc.nodes.get(self.slot as usize)?;
        if node.kind != "array" {
            return None;
        }
        let (path, index) = patch.find_id(node.id)?;
        let p = patch.at(&path);
        let start = self.start as usize;
        let end = start.checked_add(self.samples.len())?;
        if end > p.data.get(&index)?.len() || start / PAGE != (end - 1) / PAGE {
            return None;
        }
        let (a, b) = crate::editor::array_range(&p.extra);
        if !self
            .samples
            .iter()
            .all(|v| v.is_finite() && (a.min(b)..=a.max(b)).contains(v))
        {
            return None;
        }
        Some((node.id, path, index))
    }
}

#[test]
fn waveform_ranges_use_document_slots_and_validate_sample_limits() {
    let mut patch = Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
    patch.ensure_ids(&mut 91);
    let doc = LiveDocument::new(&patch, false, false);
    let (hash, _) = layout(&doc);
    let wave = doc.nodes.iter().find(|n| n.kind == "array").unwrap();
    assert_eq!(wave.data.as_ref().unwrap().len(), 256);
    configure(Some((9, hash)), true, false);
    draw(&patch, wave.id, 50, &[0.5; 32]);
    assert!(take_stroke().is_none());
    configure(Some((9, hash)), true, true);
    draw(&patch, wave.id, 50, &[0.5; 32]);
    draw(&patch, wave.id, 50, &[-0.5; 2]);
    let mut s = take_stroke().unwrap();
    assert_eq!(s.start, 50);
    assert_eq!(s.samples.len(), 14);
    assert_eq!(s.samples[0], -0.5);
    let mut other = Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
    other.ensure_ids(&mut 800);
    assert_ne!(s.resolve(&other).unwrap().0, wave.id);
    s.samples[0] = f32::NAN;
    assert!(s.resolve(&other).is_none());
    s.samples[0] = 1.1;
    assert!(s.resolve(&other).is_none());
    s.samples[0] = 0.1;
    s.start = 255;
    assert!(s.resolve(&other).is_none());
    s.start = 0;
    s.slot = 2;
    assert!(s.resolve(&other).is_none());
    configure(Some((10, hash)), true, true);
    assert!(take_stroke().is_none());
}

#[test]
fn message_box_clicks_are_discrete_host_scheduled_bangs() {
    let mut patch = Patch::parse(
        r#"#N canvas 0 0 400 300 12;
#X msg 118 334 all bang;
#X msg 130 250 line 0 \, bang;
#X msg 306 286 \; pitch 72 \; dur 4000;
"#,
    )
    .unwrap();
    patch.ensure_ids(&mut 40);
    let doc = LiveDocument::new(&patch, false, false);
    let (hash, slots) = layout(&doc);
    let click = |i: usize| capture(&patch, slots[i].unwrap(), "bang", &[]);
    configure(Some((8, hash)), true, false);
    assert!(click(0));
    assert!(take().is_none());
    configure(Some((8, hash)), true, true);
    for i in [0, 0, 1] {
        assert!(click(i));
        let event = take().unwrap();
        assert_eq!((event.slot, event.value), (i as u32, None));
        let rule = bounds(&doc.nodes[i]).unwrap();
        assert!(rule.accepts(None));
        assert!(!rule.accepts(Some(1.)));
    }
    assert!(click(2));
    assert!(take().is_none());
    configure(Some((8, hash)), false, true);
    assert!(!click(0));
    configure(None, false, false);
}
