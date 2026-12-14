//! A stable-ID projection for the worklet. Saved .pd files never contain IDs.
use crate::model::Patch;
use serde::{Serialize,Deserialize};

#[derive(Clone,Serialize,Deserialize)]
pub struct LiveDocument {
    #[serde(default)] pub scope:u32,
    pub source: String,
    pub nodes: Vec<LiveNode>,
    pub wires: Vec<LiveWire>,
    pub canvases: Vec<LiveCanvas>,
    pub restore_arrays: bool,
    pub replace_document: bool,
}
#[derive(Clone,Serialize,Deserialize)]
pub struct LiveNode {
    pub id: u32,
    pub parent: u32,
    pub index: usize,
    pub kind: String,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub fragment: String,
    pub flags: u8,
    pub data: Option<Vec<f32>>,
}
impl LiveNode {
    /// Saved GUI positions change during interaction without changing the object.
    pub fn creation_signature(&self)->String{let mut atoms=crate::model::atoms(&self.text);let saved=match atoms.first().map(String::as_str){Some("tgl")=>Some(13),Some("hsl"|"vsl"|"nbx")=>Some(17),Some("hradio"|"vradio")=>Some(15),_=>None};if self.kind=="obj"{if let Some(index)=saved.filter(|i|*i<atoms.len()){atoms[index]="<runtime-value>".into();}}format!("{}:{}",self.kind,atoms.join(" "))}
}
#[derive(Clone,Serialize,Deserialize,PartialEq,Eq)]
pub struct LiveWire {
    pub from: u32,
    pub outlet: usize,
    pub to: u32,
    pub inlet: usize,
}
#[derive(Clone,Serialize,Deserialize)]
pub struct LiveCanvas {
    pub id: u32,
    pub extra: Vec<String>,
}
impl LiveDocument {
    pub fn new(patch: &Patch, restore_arrays: bool, replace_document: bool) -> Self {
        let mut doc = Self {
            scope:0,
            source: patch.source(),
            nodes: vec![],
            wires: vec![],
            canvases: vec![],
            restore_arrays,
            replace_document,
        };
        doc.visit(patch, 0);
        doc
    }
    pub fn scoped(patch:&Patch,scope:u32,restore_arrays:bool)->Self{let mut doc=Self::new(patch,restore_arrays,false);doc.scope=scope;for node in &mut doc.nodes{if node.parent==0{node.parent=scope;}}if let Some(canvas)=doc.canvases.first_mut(){canvas.id=scope;}doc}
    fn visit(&mut self, patch: &Patch, parent: u32) {
        self.canvases.push(LiveCanvas {
            id: parent,
            extra: patch.extra.clone(),
        });
        for (index, node) in patch.nodes.iter().enumerate() {
            let id = patch.ids[index];
            let mut fragment = String::new();
            if let Some(child) = patch.children.get(&index) {
                fragment.push_str(&child.header);
                fragment.push_str(";\n");
                for extra in &child.extra {
                    fragment.push_str(extra);
                    fragment.push_str(";\n");
                }
            }
            if matches!(node.kind.as_str(), "array" | "declare" | "scalar") {
                fragment.push_str(&format!("#X {} {};\n", node.kind, node.text));
            } else {
                fragment.push_str(&format!(
                    "#X {} {} {} {};\n",
                    node.kind, node.x, node.y, node.text
                ));
            }
            if let Some(samples) = patch.data.get(&index) {
                for (chunk, data) in samples.chunks(128).enumerate() {
                    fragment.push_str(&format!(
                        "#A {} {};\n",
                        chunk * 128,
                        data.iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(" ")
                    ));
                }
            }
            if let Some(trailing) = patch.trailing.get(&index) {
                for record in trailing {
                    fragment.push_str(record);
                    fragment.push_str(";\n");
                }
            }
            let flags = if node.kind == "array" {
                2
            } else if node.widget().is_some_and(|w| matches!(w.name.as_str(),"keyboard"|"slider2d"|"circle")) {
                65 // actionable plus a read-only 128-note state snapshot
            } else if node.widget().is_some_and(|w| w.name == "scope~") {
                16
            } else if node.widget().is_some_and(|w| w.name == "numbox~") {
                8
            } else if node.widget().is_some_and(|w| w.name == "vu") {
                4
            } else if node.actionable() {
                1
            } else {
                0
            };
            self.nodes.push(LiveNode {
                id,
                parent,
                index,
                kind: node.kind.clone(),
                text: node.text.clone(),
                x: node.x,
                y: node.y,
                fragment,
                flags,
                data: patch.data.get(&index).cloned(),
            });
            if let Some(child) = patch.children.get(&index) {
                self.visit(child, id);
            }
        }
        for wire in &patch.wires {
            self.wires.push(LiveWire {
                from: patch.ids[wire.from],
                outlet: wire.outlet,
                to: patch.ids[wire.to],
                inlet: wire.inlet,
            });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deleting_preserves_remaining_runtime_ids() {
        let mut p = Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
        let mut next = 1;
        p.ensure_ids(&mut next);
        let ids = p.ids.clone();
        p.delete(0);
        p.ensure_ids(&mut next);
        assert_eq!(p.ids, ids[1..]);
        let d = LiveDocument::new(&p, false, false);
        assert!(d.wires.iter().all(
            |w| d.nodes.iter().any(|n| n.id == w.from) && d.nodes.iter().any(|n| n.id == w.to)
        ));
    }
    #[test]
    fn undo_ids_are_not_reused_for_a_new_object() {
        let mut p = Patch::parse(include_str!("../patches/hello.pd")).unwrap();
        let mut next = 1;
        p.ensure_ids(&mut next);
        let old = p.ids[2];
        p.delete(2);
        p.nodes.push(crate::model::Node {
            kind: "obj".into(),
            x: 1.,
            y: 1.,
            text: "osc~ 440".into(),
        });
        p.ensure_ids(&mut next);
        assert!(p.ids.last().copied().unwrap() > old);
    }
    #[test]
    fn nested_fragments_create_only_the_canvas() {
        let mut p = Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
        p.ensure_ids(&mut 1);
        let d = LiveDocument::new(&p, false, false);
        let n = d.nodes.iter().find(|n| n.kind == "restore").unwrap();
        assert!(!n.fragment.contains("osc~"));
        assert!(d.nodes.iter().any(|child| child.parent == n.id));
    }
}
