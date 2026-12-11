//! Emits the real Rust editor transformations for the Pd WASM regression test.
use gpui_pd::{live::LiveDocument, model::Patch};
use serde_json::json;
use std::collections::BTreeSet;

fn fixture(name: &str, text: &str, selected: &[usize], passes: usize) -> serde_json::Value {
    let mut patch = Patch::parse(text).unwrap();
    let mut next = 1;
    patch.ensure_ids(&mut next);
    let mut documents = vec![LiveDocument::new(&patch, false, false)];
    for _ in 0..passes {
        patch.trigger_selection(&BTreeSet::from_iter(selected.iter().copied()), None);
        patch.ensure_ids(&mut next);
        documents.push(LiveDocument::new(&patch, false, false));
    }
    json!({"name":name,"documents":documents})
}
fn main() {
    // Incoming fanout intentionally visits the trigger before a sibling send.
    let prefix = "#N canvas 0 0 800 600 12;#X obj 20 20 r test;#X obj 20 80 ";
    let suffix = ";#X obj 20 180 s first;#X obj 150 180 s second;#X obj 280 180 s third;#X obj 350 80 s sibling;#X obj 500 20 osc~ 237;#X obj 500 80 *~ 0.05;#X obj 500 140 dac~;#X connect 0 0 1 0;#X connect 0 0 5 0;#X connect 6 0 7 0;#X connect 7 0 8 0;#X connect 7 0 8 1;";
    let cases = vec![
        fixture(
            "anything-fanout",
            &format!(
                "{prefix}t a a{suffix}#X connect 1 1 2 0;#X connect 1 1 3 0;#X connect 1 0 4 0;"
            ),
            &[1],
            3,
        ),
        fixture(
            "typed-fanout",
            &format!(
                "{prefix}t f b{suffix}#X connect 1 1 2 0;#X connect 1 1 3 0;#X connect 1 0 4 0;"
            ),
            &[1],
            3,
        ),
        fixture(
            "minimize-expand",
            &format!(
                "{prefix}trigger f s a b{suffix}#X connect 1 3 2 0;#X connect 1 2 3 0;#X connect 1 0 4 0;"
            ),
            &[1],
            3,
        ),
        fixture(
            "implicit-default",
            &format!("{prefix}t{suffix}#X connect 1 1 2 0;#X connect 1 0 3 0;"),
            &[1],
            2,
        ),
        fixture(
            "ordinary-fanout",
            &format!(
                "{prefix}f 7{suffix}#X connect 1 0 2 0;#X connect 1 0 3 0;#X connect 1 0 4 0;"
            ),
            &[1],
            1,
        ),
    ];
    println!("{}", serde_json::to_string(&cases).unwrap());
}
