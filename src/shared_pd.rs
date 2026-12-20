use super::*;
use crate::model::{Node, Wire};

/// Only structured editor objects travel over the session. Never interpret
/// a peer-supplied Pd file, path, library name or script.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SessionDocument {
    pub tab: u64,
    pub nodes: Vec<(u32, Node)>,
    pub wires: Vec<Wire>,
}

impl SessionDocument {
    pub fn validate(&self) -> Result<(), String> {
        if self.nodes.len() > 256 || self.wires.len() > 512 {
            return Err("Session patch too large".into());
        }
        let mut ids = std::collections::HashSet::new();
        for (id, n) in &self.nodes {
            if *id == 0
                || *id > 10_000_000
                || !ids.insert(*id)
                || !n.x.is_finite()
                || !n.y.is_finite()
                || n.x.abs() > 32000.
                || n.y.abs() > 32000.
                || n.text.len() > 512
                || n.text
                    .chars()
                    .any(|c| c.is_control() || matches!(c, ';' | ',' | '\\' | '$'))
            {
                return Err("Unsupported session node".into());
            }
            let mut atoms = n.text.split_whitespace();
            let numeric = |s: &str| {
                s.parse::<f32>()
                    .is_ok_and(|v| v.is_finite() && v.abs() <= 1_000_000.)
            };
            let allowed = match n.kind.as_str() {
                "text" => true,
                "floatatom" => atoms.all(|a| numeric(a) || a == "-"),
                "msg" => {
                    atoms.all(|a| numeric(a) || matches!(a, "bang" | "float" | "stop" | "start"))
                }
                "obj" => match atoms.next().unwrap_or("") {
                    "osc~" | "phasor~" | "noise~" | "cos~" | "sig~" | "line~" | "line" | "lop~"
                    | "hip~" | "bp~" | "clip~" | "clip" | "mtof" | "mtof~" | "ftom" | "abs"
                    | "abs~" | "sqrt" | "sqrt~" | "dac~" | "snapshot~" | "env~" | "loadbang"
                    | "bang" | "b" | "float" | "f" | "int" | "i" | "+" | "-" | "*" | "/" | "+~"
                    | "-~" | "*~" | "/~" | "mod" | "%" | "min" | "max" | "sel" | "select"
                    | "change" | "spigot" => {
                        atoms.take(10).all(numeric) && n.text.split_whitespace().count() <= 9
                    }
                    "t" | "trigger" => {
                        atoms.all(|s| matches!(s, "b" | "f" | "bang" | "float"))
                            && n.text.split_whitespace().count() <= 9
                    }
                    "bng" | "tgl" | "hsl" | "vsl" | "nbx" | "hradio" | "vradio" => atoms.all(|s| {
                        numeric(s)
                            || s == "empty"
                            || (s.len() == 7
                                && s.starts_with('#')
                                && s[1..].bytes().all(|b| b.is_ascii_hexdigit()))
                    }),
                    _ => false,
                },
                _ => false,
            };
            if !allowed {
                return Err(format!("Unsupported session object: {}", n.kind));
            }
        }
        let mut indegree = vec![0; self.nodes.len()];
        for w in &self.wires {
            if w.from >= self.nodes.len()
                || w.to >= self.nodes.len()
                || w.outlet > 15
                || w.inlet > 15
            {
                return Err("Invalid session wire".into());
            }
            indegree[w.to] += 1;
        }
        // Reject feedback loops before a loadbang can recurse.
        let mut ready: Vec<_> = (0..indegree.len()).filter(|&i| indegree[i] == 0).collect();
        let mut seen = 0;
        while let Some(i) = ready.pop() {
            seen += 1;
            for w in self.wires.iter().filter(|w| w.from == i) {
                indegree[w.to] -= 1;
                if indegree[w.to] == 0 {
                    ready.push(w.to);
                }
            }
        }
        if seen != self.nodes.len() {
            return Err("Session feedback loops are unsupported".into());
        }
        Ok(())
    }
}

impl Editor {
    pub(crate) fn session_document(&self) -> Result<Option<SessionDocument>, String> {
        if !self.share_new || self.sample_id.is_some() {
            return Ok(None);
        }
        let p = &self.patch;
        if !p.children.is_empty()
            || !p.extra.is_empty()
            || !p.data.is_empty()
            || !p.trailing.is_empty()
            || !p.preamble.is_empty()
            || p.ids.len() != p.nodes.len()
        {
            return Err("Only flat session patches are supported".into());
        }
        let doc = SessionDocument {
            tab: self.document_tab_id,
            nodes: p.ids.iter().copied().zip(p.nodes.iter().cloned()).collect(),
            wires: p.wires.clone(),
        };
        doc.validate()?;
        Ok(Some(doc))
    }

    pub(crate) fn follow_document(
        &mut self,
        doc: &SessionDocument,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        doc.validate()?;
        let same = self.session_tab == Some((self.document_tab_id, doc.tab)) && !self.dirty;
        if !same {
            self.host_bridge.prepare_playback("Session.pd", None);
            self.open_document_source("#N canvas 0 0 900 650 12;", "Session.pd", None, cx)?;
            self.session_tab = Some((self.document_tab_id, doc.tab));
        }
        self.patch.nodes = doc.nodes.iter().map(|(_, n)| n.clone()).collect();
        self.patch.ids = doc.nodes.iter().map(|(id, _)| *id).collect();
        self.next_id = self
            .patch
            .ids
            .iter()
            .max()
            .copied()
            .unwrap_or(0)
            .saturating_add(1);
        self.patch.wires = doc.wires.clone();
        self.reset_selection();
        self.drag = None;
        self.pending_structure = true;
        self.sync_live();
        if !self.engine_started {
            self.host("start", cx);
        }
        self.host_bridge.dispatch("session-document", "")?;
        self.remember_document();
        cx.notify();
        Ok(())
    }
}
