use crate::model::{Node, Patch, Wire};
use std::collections::{BTreeMap, BTreeSet};

impl Patch {
    fn add_wire(&mut self, w: Wire) {
        if w.from != w.to
            && w.outlet < self.ports(w.from).1
            && w.inlet < self.ports(w.to).0
            && !self.wires.contains(&w)
        {
            self.wires.push(w);
        }
    }
    pub fn connect_selection(&mut self, selected: &BTreeSet<usize>, line: Option<usize>) {
        let indices = selected.iter().copied().collect::<Vec<_>>();
        match indices.as_slice() {
            &[one] => {
                if let Some(w) = line.and_then(|i| self.wires.get(i)).cloned() {
                    if self.ports(one).0 > 0
                        && self.ports(one).1 > 0
                        && one != w.from
                        && one != w.to
                    {
                        self.wires.remove(line.unwrap());
                        self.add_wire(Wire {
                            from: w.from,
                            outlet: w.outlet,
                            to: one,
                            inlet: 0,
                        });
                        self.add_wire(Wire {
                            from: one,
                            outlet: 0,
                            to: w.to,
                            inlet: w.inlet,
                        });
                    }
                } else {
                    self.wires.retain(|w| w.from != one && w.to != one);
                }
            }
            &[mut from, mut to] => {
                if self.nodes[from].y > self.nodes[to].y {
                    std::mem::swap(&mut from, &mut to);
                }
                let outs = self.ports(from).1;
                let ins = self.ports(to).0;
                let signal = outs == 1 && self.signal_outlet(from, 0);
                for i in 0..if signal { ins } else { ins.min(outs) } {
                    let w = Wire {
                        from,
                        outlet: if signal { 0 } else { i },
                        to,
                        inlet: i,
                    };
                    if !self.wires.contains(&w) {
                        self.add_wire(w);
                        break;
                    }
                }
            }
            &[a, b, c] => {
                for (from, middle, to) in [
                    (a, b, c),
                    (a, c, b),
                    (b, a, c),
                    (b, c, a),
                    (c, a, b),
                    (c, b, a),
                ] {
                    let first = self
                        .wires
                        .iter()
                        .filter(|w| w.from == from && w.to == middle)
                        .cloned()
                        .collect::<Vec<_>>();
                    let second = self
                        .wires
                        .iter()
                        .filter(|w| w.from == middle && w.to == to)
                        .cloned()
                        .collect::<Vec<_>>();
                    let direct = self
                        .wires
                        .iter()
                        .filter(|w| w.from == from && w.to == to)
                        .cloned()
                        .collect::<Vec<_>>();
                    if first.len() == 1 && second.len() == 1 && direct.is_empty() {
                        self.wires.retain(|w| w != &first[0] && w != &second[0]);
                        self.add_wire(Wire {
                            from,
                            outlet: first[0].outlet,
                            to,
                            inlet: second[0].inlet,
                        });
                        break;
                    }
                    if first.is_empty()
                        && second.is_empty()
                        && direct.len() == 1
                        && self.ports(middle).0 > 0
                        && self.ports(middle).1 > 0
                    {
                        self.wires.retain(|w| w != &direct[0]);
                        self.add_wire(Wire {
                            from,
                            outlet: direct[0].outlet,
                            to: middle,
                            inlet: 0,
                        });
                        self.add_wire(Wire {
                            from: middle,
                            outlet: 0,
                            to,
                            inlet: direct[0].inlet,
                        });
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    pub fn tidy_selection(&mut self, selected: &BTreeSet<usize>) {
        // Pd aligns nearby rows, then estimates vertical spacing from a histogram.
        let ids = if selected.is_empty() {
            (0..self.nodes.len()).collect::<Vec<_>>()
        } else {
            selected.iter().copied().collect()
        };
        for &a in &ids {
            let (x, y) = (self.nodes[a].x, self.nodes[a].y);
            if ids
                .iter()
                .any(|&b| self.nodes[b].x < x && (self.nodes[b].y - y).abs() <= 17.)
            {
                continue;
            }
            for &b in &ids {
                if (self.nodes[b].y - y).abs() <= 17. {
                    self.nodes[b].y = y;
                }
            }
        }
        let mut histogram = [0i32; 35];
        for &a in &ids {
            for &b in &ids {
                let gap = self.nodes[b].y - self.nodes[a].y - self.dimensions(a).1;
                if (self.nodes[b].x - self.nodes[a].x).abs() <= 18. && (0.0..35.).contains(&gap) {
                    histogram[gap as usize] += 1;
                }
            }
        }
        let mut best = 4;
        let mut score = 0;
        for i in 2..33 {
            let hit = histogram[i - 2]
                + 2 * histogram[i - 1]
                + 3 * histogram[i]
                + 2 * histogram[i + 1]
                + histogram[i + 2];
            if hit > score {
                score = hit;
                best = i;
            }
        }
        for &a in &ids {
            let (mut x, mut y) = (self.nodes[a].x, self.nodes[a].y);
            let mut bottom = y + self.dimensions(a).1;
            if ids.iter().any(|&b| {
                a != b
                    && (self.nodes[b].x - x).abs() <= 18.
                    && y >= self.nodes[b].y + self.dimensions(b).1 - 10.
                    && y < self.nodes[b].y + self.dimensions(b).1 + 35.
            }) {
                continue;
            }
            for _ in 0..ids.len() {
                let Some(b) = ids.iter().copied().find(|&b| {
                    b != a
                        && (self.nodes[b].x - x).abs() <= 18.
                        && self.nodes[b].y > y
                        && self.nodes[b].y < bottom + 35.
                }) else {
                    break;
                };
                self.nodes[b].x = x;
                self.nodes[b].y = bottom + best as f32;
                x = self.nodes[b].x;
                y = self.nodes[b].y;
                bottom = y + self.dimensions(b).1;
            }
        }
    }
    pub fn trigger_selection(&mut self, selected: &BTreeSet<usize>, line: Option<usize>) {
        if let Some(w) = line.and_then(|i| self.wires.get(i)).cloned() {
            let index = self.nodes.len();
            let x = (self.nodes[w.from].x + self.nodes[w.to].x) / 2.;
            let y = (self.nodes[w.from].y + self.nodes[w.to].y) / 2.;
            let signal = self.signal_outlet(w.from, w.outlet);
            self.nodes.push(Node {
                kind: if signal { "restore" } else { "obj" }.into(),
                x,
                y,
                text: if signal { "pd nop~" } else { "t a" }.into(),
            });
            if signal {
                let child=Patch::parse("#N canvas 0 0 200 200 nop~ 0;#X obj 20 20 inlet~;#X obj 20 80 outlet~;#X connect 0 0 1 0;").unwrap();
                self.children.insert(index, child);
            }
            self.wires.remove(line.unwrap());
            self.add_wire(Wire {
                from: w.from,
                outlet: w.outlet,
                to: index,
                inlet: 0,
            });
            self.add_wire(Wire {
                from: index,
                outlet: 0,
                to: w.to,
                inlet: w.inlet,
            });
            return;
        }
        let mut defanned = false;
        for &index in selected {
            let Some((name, types)) = trigger_types(&self.nodes[index]) else {
                for outlet in 0..self.ports(index).1 {
                    if self.signal_outlet(index, outlet) {
                        continue;
                    }
                    let wires = self
                        .wires
                        .iter()
                        .filter(|w| w.from == index && w.outlet == outlet)
                        .cloned()
                        .collect::<Vec<_>>();
                    if wires.len() < 2 {
                        continue;
                    }
                    defanned = true;
                    let new = self.nodes.len();
                    let (width, height) = self.dimensions(index);
                    let x = (self.nodes[index].x
                        + outlet as f32 * (width - 7.) / (self.ports(index).1.max(2) - 1) as f32
                        - 10.)
                        .max(0.);
                    self.nodes.push(Node {
                        kind: "obj".into(),
                        x,
                        y: self.nodes[index].y + height + 5.,
                        text: format!("t {}", vec!["a"; wires.len()].join(" ")),
                    });
                    self.wires.retain(|w| w.from != index || w.outlet != outlet);
                    self.add_wire(Wire {
                        from: index,
                        outlet,
                        to: new,
                        inlet: 0,
                    });
                    for (order, w) in wires.iter().enumerate() {
                        self.add_wire(Wire {
                            from: new,
                            outlet: wires.len() - order - 1,
                            to: w.to,
                            inlet: w.inlet,
                        });
                    }
                }
                continue;
            };
            let outgoing = (0..types.len())
                .map(|outlet| {
                    self.wires
                        .iter()
                        .enumerate()
                        .filter(|(_, w)| w.from == index && w.outlet == outlet)
                        .map(|(i, _)| i)
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            if !outgoing.iter().any(|w| w.len() > 1) {
                continue;
            }
            defanned = true;
            // Match Pd's in-place trigger expansion: repeat each outlet's
            // type, reverse each fanout into right-to-left trigger outlets.
            let mut expanded = vec![];
            for (outlet, wires) in outgoing.iter().enumerate() {
                let first = expanded.len();
                for &wire in wires.iter().rev() {
                    self.wires[wire].outlet = expanded.len();
                    expanded.push(types[outlet].clone());
                }
                debug_assert_eq!(expanded.len(), first + wires.len());
            }
            self.nodes[index].text = format!("{name} {}", expanded.join(" "));
        }
        // Pd performs one phase per invocation across the entire selection:
        // fanout first; otherwise minimize all triggers; otherwise expand all.
        if defanned
            || selected.is_empty()
            || selected
                .iter()
                .any(|&i| trigger_types(&self.nodes[i]).is_none())
        {
            return;
        }
        let mut minimized = false;
        for &index in selected {
            let (name, types) = trigger_types(&self.nodes[index]).unwrap();
            let used = (0..types.len())
                .filter(|&outlet| {
                    self.wires
                        .iter()
                        .any(|w| w.from == index && w.outlet == outlet)
                })
                .collect::<Vec<_>>();
            if used.is_empty() || used.len() == types.len() {
                continue;
            }
            minimized = true;
            for wire in self.wires.iter_mut().filter(|w| w.from == index) {
                wire.outlet = used.iter().position(|&old| old == wire.outlet).unwrap();
            }
            self.nodes[index].text = format!(
                "{name} {}",
                used.iter()
                    .map(|&i| types[i].as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
        if minimized {
            return;
        }
        for &index in selected {
            let (name, types) = trigger_types(&self.nodes[index]).unwrap();
            self.nodes[index].text = format!("{name} a {}", types.join(" "));
            for wire in self.wires.iter_mut().filter(|w| w.from == index) {
                wire.outlet += 1;
            }
        }
    }
    pub fn signal_outlet(&self, index: usize, outlet: usize) -> bool {
        if let Some(child) = self.children.get(&index) {
            let mut outputs = child
                .nodes
                .iter()
                .enumerate()
                .filter(|(_, n)| matches!(n.text.as_str(), "outlet" | "outlet~"))
                .collect::<Vec<_>>();
            outputs.sort_by(|(ai, a), (bi, b)| a.x.total_cmp(&b.x).then(ai.cmp(bi)));
            return outputs
                .get(outlet)
                .is_some_and(|(_, n)| n.text == "outlet~");
        }
        let name = self.nodes[index]
            .text
            .split_whitespace()
            .next()
            .unwrap_or("");
        match name {
            "snapshot~" | "vsnapshot~" | "env~" | "bang~" | "threshold~" | "fiddle~"
            | "sigmund~" => false,
            "bonk~" => false,
            _ => name.ends_with('~'),
        }
    }
    pub fn selection(&self, selected: &BTreeSet<usize>) -> Patch {
        let mut result = Patch::empty("clipboard");
        result.scalar_layouts=self.scalar_layouts.clone();
        let mut indices = BTreeMap::new();
        for &old in selected {
            if let Some(node) = self.nodes.get(old) {
                let new = result.nodes.len();
                indices.insert(old, new);
                result.nodes.push(node.clone());
                if let Some(child) = self.children.get(&old) {
                    result.children.insert(new, child.clone());
                }
                if let Some(data) = self.data.get(&old) {
                    result.data.insert(new, data.clone());
                }
                if let Some(records) = self.trailing.get(&old) {
                    result.trailing.insert(new, records.clone());
                }
            }
        }
        for wire in &self.wires {
            if let (Some(&from), Some(&to)) = (indices.get(&wire.from), indices.get(&wire.to)) {
                let mut wire = wire.clone();
                wire.from = from;
                wire.to = to;
                result.wires.push(wire);
            }
        }
        result.clear_ids();
        result
    }
    pub fn paste_selection(&mut self, mut fragment: Patch, dx: f32, dy: f32) -> BTreeSet<usize> {
        fragment.clear_ids();
        let first = self.nodes.len();
        let selected = (first..first + fragment.nodes.len()).collect();
        for node in &mut fragment.nodes {
            node.x += dx;
            node.y += dy;
        }
        self.nodes.extend(fragment.nodes);
        self.children
            .extend(fragment.children.into_iter().map(|(i, p)| (first + i, p)));
        self.data
            .extend(fragment.data.into_iter().map(|(i, p)| (first + i, p)));
        self.trailing
            .extend(fragment.trailing.into_iter().map(|(i, p)| (first + i, p)));
        self.wires.extend(fragment.wires.into_iter().map(|mut w| {
            w.from += first;
            w.to += first;
            w
        }));
        selected
    }
    pub fn delete_selection(&mut self, selected: &BTreeSet<usize>) {
        for &index in selected.iter().rev() {
            if index < self.nodes.len() {
                self.delete(index);
            }
        }
    }
    pub fn move_selection(&mut self, selected: &BTreeSet<usize>, dx: f32, dy: f32) {
        let min_x = selected
            .iter()
            .filter_map(|&i| self.nodes.get(i).map(|n| n.x))
            .fold(f32::INFINITY, f32::min);
        let min_y = selected
            .iter()
            .filter_map(|&i| self.nodes.get(i).map(|n| n.y))
            .fold(f32::INFINITY, f32::min);
        for &i in selected {
            if let Some(n) = self.nodes.get_mut(i) {
                n.x += dx.max(-min_x);
                n.y += dy.max(-min_y);
            }
        }
    }
    pub fn in_rectangle(&self, a: (f32, f32), b: (f32, f32)) -> BTreeSet<usize> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(i, n)| {
                let (w, h) = self.dimensions(*i);
                n.kind != "declare"
                    && a.0.min(b.0) <= n.x + w
                    && a.0.max(b.0) >= n.x
                    && a.1.min(b.1) <= n.y + h
                    && a.1.max(b.1) >= n.y
            })
            .map(|(i, _)| i)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trigger_fanout_expands_in_place_with_types_and_ids() {
        let mut p=Patch::parse("#N canvas 0 0 800 600 12;#X obj 20 20 r test;#X obj 20 80 trigger f b s;#X obj 20 180 print first;#X obj 120 180 print second;#X obj 220 180 print third;#X connect 0 0 1 0;#X connect 1 1 2 0;#X connect 1 1 3 0;#X connect 1 0 4 0;").unwrap();
        p.ensure_ids(&mut 1);
        let ids = p.ids.clone();
        p.trigger_selection(&BTreeSet::from([1]), None);
        assert_eq!(p.nodes.len(), 5);
        assert_eq!(p.nodes[1].text, "trigger f b b");
        assert_eq!(p.ids, ids);
        assert_eq!(
            p.wires[0],
            Wire {
                from: 0,
                outlet: 0,
                to: 1,
                inlet: 0
            }
        );
        assert_eq!(
            p.wires
                .iter()
                .filter(|w| w.from == 1)
                .map(|w| (w.outlet, w.to))
                .collect::<Vec<_>>(),
            vec![(2, 2), (1, 3), (0, 4)]
        );
    }
    #[test]
    fn trigger_cleanup_minimizes_then_adds_left_outlet() {
        let mut p=Patch::parse("#N canvas 0 0 800 600 12;#X obj 20 20 t f s a b;#X obj 20 100 print one;#X obj 120 100 print two;#X connect 0 3 1 0;#X connect 0 0 2 0;").unwrap();
        let selected = BTreeSet::from([0]);
        p.trigger_selection(&selected, None);
        assert_eq!(p.nodes[0].text, "t f b");
        assert_eq!(
            p.wires.iter().map(|w| w.outlet).collect::<Vec<_>>(),
            vec![1, 0]
        );
        p.trigger_selection(&selected, None);
        assert_eq!(p.nodes[0].text, "t a f b");
        assert_eq!(
            p.wires.iter().map(|w| w.outlet).collect::<Vec<_>>(),
            vec![2, 1]
        );
        p.trigger_selection(&selected, None);
        assert_eq!(p.nodes[0].text, "t f b");
    }
    #[test]
    fn default_trigger_and_mixed_selection_keep_pd_phase_rules() {
        let mut p=Patch::parse("#N canvas 0 0 800 600 12;#X obj 20 20 t;#X obj 120 20 t f s;#X obj 20 120 print;#X connect 0 0 2 0;#X connect 1 0 2 0;#X connect 1 1 2 0;").unwrap();
        p.trigger_selection(&BTreeSet::from([0, 1]), None);
        assert_eq!(p.nodes[0].text, "t b");
        assert_eq!(p.nodes[1].text, "t f s");
        p.trigger_selection(&BTreeSet::from([0, 1]), None);
        assert_eq!(p.nodes[0].text, "t a b");
        assert_eq!(p.nodes[1].text, "t a f s");
        let before = p.clone();
        p.trigger_selection(&BTreeSet::from([0, 2]), None);
        assert_eq!(p, before);
    }
    #[test]
    fn trigger_on_subpatch_signal_uses_real_outlet_kind() {
        let mut p=Patch::parse("#N canvas 0 0 800 600 12;#N canvas 0 0 300 300 voice 0;#X obj 20 20 outlet~;#X obj 120 20 outlet;#X restore 20 20 pd voice;#X obj 20 100 dac~;#X connect 0 0 1 0;").unwrap();
        assert!(p.signal_outlet(0, 0));
        assert!(!p.signal_outlet(0, 1));
        p.trigger_selection(&BTreeSet::new(), Some(0));
        assert_eq!(p.nodes[2].kind, "restore");
    }
    #[test]
    fn connect_selection_can_insert_and_bypass_an_object() {
        let mut p=Patch::parse("#N canvas 0 0 800 600 12;#X obj 20 20 f;#X obj 20 80 + 1;#X obj 20 140 print;#X connect 0 0 2 0;").unwrap();
        p.connect_selection(&BTreeSet::from([0, 1, 2]), None);
        assert_eq!(
            p.wires,
            vec![
                Wire {
                    from: 0,
                    outlet: 0,
                    to: 1,
                    inlet: 0
                },
                Wire {
                    from: 1,
                    outlet: 0,
                    to: 2,
                    inlet: 0
                }
            ]
        );
        p.connect_selection(&BTreeSet::from([0, 1, 2]), None);
        assert_eq!(
            p.wires,
            vec![Wire {
                from: 0,
                outlet: 0,
                to: 2,
                inlet: 0
            }]
        );
        p.connect_selection(&BTreeSet::from([1]), Some(0));
        assert_eq!(p.wires.len(), 2);
        p.connect_selection(&BTreeSet::from([1]), None);
        assert!(p.wires.is_empty());
    }
    #[test]
    fn triggerize_preserves_fanout_order_and_signal_cords() {
        let mut p=Patch::parse("#N canvas 0 0 800 600 12;#X obj 20 20 f;#X obj 20 80 print first;#X obj 150 80 print second;#X connect 0 0 1 0;#X connect 0 0 2 0;").unwrap();
        p.trigger_selection(&BTreeSet::from([0]), None);
        assert_eq!(p.nodes[3].text, "t a a");
        assert_eq!(p.ports(3), (1, 2));
        assert!(p.wires.contains(&Wire {
            from: 3,
            outlet: 1,
            to: 1,
            inlet: 0
        }));
        assert!(p.wires.contains(&Wire {
            from: 3,
            outlet: 0,
            to: 2,
            inlet: 0
        }));
        let mut p = Patch::parse(
            "#N canvas 0 0 800 600 12;#X obj 20 20 osc~ 440;#X obj 20 100 dac~;#X connect 0 0 1 0;",
        )
        .unwrap();
        p.trigger_selection(&BTreeSet::new(), Some(0));
        assert_eq!(p.ports(2), (1, 1));
        assert_eq!(p.children[&2].wires.len(), 1);
        assert_eq!(p.wires.len(), 2);
    }
    #[test]
    fn tidy_preserves_ids_and_unselected_positions() {
        let mut p = Patch::parse(
            "#N canvas 0 0 800 600 12;#X obj 20 20 f;#X obj 120 25 f;#X obj 250 27 f;",
        )
        .unwrap();
        p.ensure_ids(&mut 1);
        let ids = p.ids.clone();
        p.tidy_selection(&BTreeSet::from([0, 1]));
        assert_eq!(p.nodes[0].y, p.nodes[1].y);
        assert_eq!(p.nodes[2].y, 27.);
        assert_eq!(p.ids, ids);
    }
    #[test]
    fn copy_nested_graph_and_internal_wires_with_fresh_ids() {
        let mut p = Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
        let mut next = 1;
        p.ensure_ids(&mut next);
        let selected = (0..p.nodes.len()).collect();
        let fragment = p.selection(&selected);
        assert_eq!(Patch::parse(&fragment.source()).unwrap(), fragment);
        let first = p.nodes.len();
        let old_ids = p.ids.clone();
        let old_source = p.source();
        let old_next = next;
        let pasted = p.paste_selection(fragment.clone(), 10., 10.);
        p.ensure_ids(&mut next);
        assert_eq!(pasted.len(), first);
        assert_eq!(&p.ids[..first], old_ids);
        assert!(p.ids[first..].iter().all(|&id| id >= old_next));
        fn ids(p: &Patch, result: &mut Vec<u32>) {
            result.extend(&p.ids);
            for child in p.children.values() {
                ids(child, result);
            }
        }
        let mut all = vec![];
        ids(&p, &mut all);
        assert_eq!(
            all.iter().copied().collect::<BTreeSet<_>>().len(),
            all.len()
        );
        for (_, child) in p.children.range(first..) {
            let mut copied = vec![];
            ids(child, &mut copied);
            assert!(copied.iter().all(|&id| id >= old_next));
        }
        for wire in &p.wires[fragment.wires.len()..] {
            assert!(wire.from >= first && wire.to >= first);
        }
        assert_eq!(p.children.len(), fragment.children.len() * 2);
        p.delete_selection(&pasted);
        assert_eq!(p.source(), old_source);
    }
    #[test]
    fn excludes_boundary_cords_and_keeps_group_spacing() {
        let mut p=Patch::parse("#N canvas 0 0 800 600 12;#X obj 2 3 f;#X obj 20 30 + 1;#X obj 50 60 print;#X connect 0 0 1 0;#X connect 1 0 2 0;").unwrap();
        let selected = BTreeSet::from([0, 1]);
        let c = p.selection(&selected);
        assert_eq!(c.wires.len(), 1);
        p.move_selection(&selected, -10., -10.);
        assert_eq!((p.nodes[0].x, p.nodes[0].y), (0., 0.));
        assert_eq!((p.nodes[1].x, p.nodes[1].y), (18., 27.));
        assert_eq!(p.in_rectangle((1., 1.), (3., 3.)), BTreeSet::from([0]));
        p.delete_selection(&selected);
        assert_eq!(p.nodes.len(), 1);
        assert!(p.wires.is_empty());
    }
}

fn trigger_types(node: &Node) -> Option<(String, Vec<String>)> {
    if node.kind != "obj" {
        return None;
    }
    let mut atoms = node.text.split_whitespace();
    let name = atoms.next()?;
    if !matches!(name, "t" | "trigger") {
        return None;
    }
    let mut types = atoms.map(str::to_owned).collect::<Vec<_>>();
    if types.is_empty() {
        types = vec!["b".into(), "b".into()];
    }
    Some((name.into(), types))
}
