use gpui_pd::{library, live::LiveDocument, model::Patch};
use serde_json::json;
fn main() {
    if std::env::args().any(|a|a=="--console-tone"){let source=include_str!("../src/console-tone.js").split_once("pd.load(`").unwrap().1.split_once("`);").unwrap().0.replace("\\\\","\\");let mut patch=Patch::parse(&source).unwrap();patch.ensure_ids(&mut 1);println!("{}",serde_json::to_string(&LiveDocument::new(&patch,false,true)).unwrap());return;}
    if std::env::args().any(|a|a=="--editor-demo") {
        let mut patch=Patch::parse(include_str!("../patches/editor-demo.pd")).unwrap();
        patch.ensure_ids(&mut 1);
        println!("{}",serde_json::to_string(&LiveDocument::new(&patch,false,false)).unwrap());
        return;
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("upstream/pure-data");
    let host=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/1-visible-dave/vendor/e-midi/e_midi/pd");
    let examples=if std::env::args().any(|a|a=="--host-songs"){
        serde_json::from_str(&std::fs::read_to_string(host.join("examples.json")).expect("e_midi song catalog is required for --host-songs")).unwrap()
    }else if std::env::args().any(|a|a=="--pd-help"){library::pd_help_examples()}else{library::examples().into_iter().filter(|example|!example.id.starts_with("pd-help-")).collect()};
    let fixtures=examples.into_iter().map(|example:library::Example|{
        let path = if example.path.starts_with("music/") {
            host.parent().unwrap().join("puredata").join(example.path.strip_prefix("music/").unwrap())
        } else if example.path.starts_with("extensions/") {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("patches").join(&example.path)
        } else { root.join(&example.path) };
        let source=std::fs::read_to_string(path).unwrap();
        let mut patch=Patch::parse(&source).unwrap_or_else(|error|panic!("{}: {error}",example.id));
        let mut next=1;patch.ensure_ids(&mut next);
        json!({"directory":format!("/pd/{}",example.path.rsplit_once('/').unwrap().0),"example":example,"document":LiveDocument::new(&patch,false,false),"comments":patch.nodes.iter().enumerate().filter(|(_,n)|n.kind=="text").map(|(i,_)|json!({"id":patch.ids[i],"display":patch.display_text(i),"lines":patch.comment_lines(i),"columns":patch.text_columns(i)})).collect::<Vec<_>>()})
    }).collect::<Vec<_>>();
    println!("{}", serde_json::to_string(&fixtures).unwrap());
}
