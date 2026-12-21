//! Embedders provide already-due application messages in session clock time.
use crate::Atom;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub schema: u32,
    pub value: u32,
    pub revision: u64,
    pub at_ms: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub host_ms: f64,
    pub offset_ms: f64,
    pub rtt_ms: f64,
    pub cue: Option<Cue>,
}

#[derive(Default)]
pub(crate) struct Feed {
    last: Option<f64>,
    delivered: Option<Cue>,
}

// Pd floats have 24 significant bits. Split long timestamps at day boundaries.
fn time(ms: f64) -> [Atom; 3] {
    [
        Atom::Float(((ms / 86400000.).floor()) as f32),
        Atom::Float(((ms.rem_euclid(86400000.) / 1000.).floor()) as f32),
        Atom::Float((ms.rem_euclid(1000.)) as f32),
    ]
}

impl Feed {
    pub(crate) fn update(
        &mut self,
        sample: Option<Sample>,
        mut send: impl FnMut(&str, &[Atom]) -> bool,
    ) {
        let Some(s) = sample else {
            if self.last.take().is_some() {
                send("offline", &[]);
            }
            self.delivered = None;
            return;
        };
        if self
            .last
            .is_none_or(|t| s.host_ms < t || s.host_ms - t >= 40.)
        {
            self.last = Some(s.host_ms);
            let [d, t, m] = time(s.host_ms);
            send("clock", &[d, t, m, Atom::Float(s.offset_ms as f32), Atom::Float(s.rtt_ms as f32)]);
        }
        if let Some(c) = s.cue.filter(|c| Some(*c) != self.delivered) {
            let [d, t, m] = time(c.at_ms);
            let r = c.revision;
            if send(
                "cue",
                &[
                    Atom::Float((c.value as u16) as f32),
                    Atom::Float((c.value >> 16) as f32),
                    Atom::Float((c.schema as u16) as f32),
                    Atom::Float((c.schema >> 16) as f32),
                    Atom::Float((r as u16) as f32),
                    Atom::Float(((r >> 16) as u16) as f32),
                    Atom::Float(((r >> 32) as u16) as f32),
                    Atom::Float((r >> 48) as f32),
                    d,
                    t,
                    m,
                ],
            ) {
                self.delivered = Some(c);
            }
        }
    }
}

#[cfg(target_family = "wasm")]
thread_local! {static BROWSER:std::cell::RefCell<Option<Feed>>=const {std::cell::RefCell::new(None)};}
#[cfg(target_family = "wasm")]
pub(crate) fn browser_loaded(loaded: bool) {
    BROWSER.with(|f| *f.borrow_mut() = loaded.then(Feed::default));
}
#[cfg(target_family = "wasm")]
pub fn update_browser(sample: Option<Sample>) {
    BROWSER.with(|f| {
        if let Some(feed) = f.borrow_mut().as_mut() {
            feed.update(sample, |selector, values| {
                crate::EditorHost::send_message(&crate::BrowserHost, "emidi-session", selector, values)
                .is_ok()
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retained_cue_and_disconnect() {
        let mut feed = Feed::default();
        let s = Sample {
            host_ms: 86401002.5,
            offset_ms: -3.,
            rtt_ms: 8.,
            cue: Some(Cue {
                schema: 0x12345678,
                value: 7,
                revision: u64::MAX,
                at_ms: 86401000.,
            }),
        };
        let mut events = vec![];
        for frame in [Some(s), Some(s), None, None, Some(s)] {
            feed.update(frame, |name, atoms| {
                events.push((name.to_owned(), atoms.to_vec()));
                true
            });
        }
        assert_eq!(
            events.iter().map(|e| e.0.as_str()).collect::<Vec<_>>(),
            ["clock", "cue", "offline", "clock", "cue"]
        );
        assert_eq!(events[0].1, [1., 1., 2.5, -3., 8.].map(Atom::Float));
        assert_eq!(events[1].1, [7., 0., 22136., 4660., 65535., 65535., 65535., 65535., 1., 1., 0.].map(Atom::Float));
    }
}
