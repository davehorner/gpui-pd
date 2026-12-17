use serde::{Deserialize, Serialize};
#[cfg(target_family="wasm")]
thread_local!{static HOST_EXAMPLES:std::cell::RefCell<Option<Vec<Example>>>=const{std::cell::RefCell::new(None)};}
#[cfg(target_family="wasm")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn configure_library(examples:&str,metadata:Option<String>)->Result<(),wasm_bindgen::JsValue>{
    let examples:Vec<Example>=serde_json::from_str(examples).map_err(|e|wasm_bindgen::JsValue::from_str(&e.to_string()))?;
    if let Some(metadata)=metadata{crate::help_catalog::set_host_metadata(&metadata).map_err(|e|wasm_bindgen::JsValue::from_str(&e))?;}
    HOST_EXAMPLES.with(|slot|*slot.borrow_mut()=Some(examples));Ok(())
}
#[derive(Clone, Deserialize, Serialize)]
pub struct Example {
    pub id: String,
    pub title: String,
    pub category: String,
    pub path: String,
    pub description: String,
    pub startup: Vec<Startup>,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct Startup {
    pub kind: String,
    pub text: String,
    pub selector: String,
    pub values: Vec<serde_json::Value>,
    #[serde(default)]
    pub all: bool,
}
pub fn examples() -> Vec<Example> {
    #[cfg(target_family="wasm")]
    if let Some(examples)=HOST_EXAMPLES.with(|slot|slot.borrow().clone()){return examples;}
    let mut examples:Vec<Example>=serde_json::from_str(include_str!("../patches/library.json"))
        .expect("Valid bundled example catalog");
    examples.extend(help_examples());examples
}
thread_local!{static HELP_EXAMPLES:std::cell::RefCell<Vec<Example>>=const{std::cell::RefCell::new(Vec::new())};}
pub(crate) fn set_help_examples(examples:Vec<Example>){HELP_EXAMPLES.with(|slot|*slot.borrow_mut()=examples);}
/// Help is mounted from a pinned pd-help release, never embedded in the crate.
pub fn pd_help_examples()->Vec<Example>{help_examples().into_iter().filter(|e|e.id.starts_with("pd-help-")).collect()}
pub fn help_examples()->Vec<Example>{
    #[cfg(target_family="wasm")]
    if HOST_EXAMPLES.with(|slot|slot.borrow().is_some()){return vec![];}
    HELP_EXAMPLES.with(|slot|slot.borrow().clone())
}
pub(crate) fn extension_files()->Vec<(&'static str,&'static [u8])>{vec![]}
pub fn extension_examples()->Vec<Example>{help_examples().into_iter().filter(|e|!e.id.starts_with("pd-help-")).collect()}
pub fn extension_bundle()->String{serde_json::json!({"manifest":{"examples":[],"files":[]},"bytes":[]}).to_string()}
#[cfg(test)]
mod catalog_tests{
    #[test]fn help_catalog_is_loaded_by_the_host_not_embedded(){
        let expected=0; // Feature selection alone never embeds or fetches help.
        assert_eq!(super::help_examples().len(),expected);
        assert_eq!(super::examples().len(),17+expected);
    }
    #[test]fn core_catalog_contains_only_upstream_examples(){
        let examples=super::examples();assert_eq!(examples.len(),17+super::help_examples().len());
        assert!(examples.iter().all(|example|!example.path.starts_with("music/")));
        let files=super::extension_files();let mut ids=std::collections::BTreeSet::new();
        for example in super::extension_examples(){
            assert!(ids.insert(example.id));
            assert!(files.iter().any(|(name,_)|example.path==format!("extensions/{name}")),"{}",example.path);
        }
    }
    #[cfg(all(feature="native-host",feature="ext-else",feature="ext-cyclone",not(feature="help-none")))]
    #[test]fn extension_catalog_assets_load_and_render(){
        use crate::{model::Patch,live::LiveDocument};
        let host=crate::native_host::NativeHost::new(std::env::temp_dir().join(format!("gpui-extension-examples-{}",std::process::id()))).unwrap();
        let directory=std::env::temp_dir().join(format!("gpui-extension-examples-{}/pd",std::process::id()));
        for (name,bytes) in super::extension_files(){
            assert_eq!(std::fs::read(directory.join("extensions").join(name)).unwrap(),bytes);
        }
        for example in super::extension_examples().into_iter().filter(|e|matches!(e.title.as_str(),"minimum-help.pd"|"maximum-help.pd"|"peak-help.pd"|"trough-help.pd"|"db2lin-help.pd"|"spectrograph~-help.pd")){
            crate::EditorHost::dispatch(&host,"example",&example.id).unwrap();
            let path=directory.join(&example.path);let source=std::fs::read_to_string(&path).unwrap();let mut patch=Patch::parse(&source).unwrap();patch.ensure_ids(&mut 1);
            let mut engine=pd_runtime::native::Engine::new(48000).unwrap();for shared in [directory.join("extensions/cyclone/documentation/extra_files"),directory.join("extensions/else/Documentation/Extra-files")]{if shared.is_dir(){engine.search_path(&shared).unwrap();}}engine.editor_load(LiveDocument::new(&patch,false,true),path.parent().unwrap()).unwrap();
            for _ in 0..375{assert!(engine.render_block().iter().flatten().all(|v|v.is_finite()),"{}",example.title);}
            if let Some(raw)=engine.editor_gops().unwrap(){pd_runtime::gop::View::parse(&raw).unwrap();}
            assert!(engine.editor_arrays().iter().all(|(_,a)|a.iter().all(|v|v.is_finite())));
            let prints=engine.take_prints();assert!(!prints.contains("error:"),"{}: {prints}",example.title);
        }
        drop(host);
    }
}

/// Small original regression fixtures, separate from the upstream music catalog.
pub fn tests()->Vec<Example>{vec![Example{id:"test-javascript-ui".into(),title:"JavaScript UI controls".into(),category:"Tests".into(),path:"tests/javascript-ui.pd".into(),description:"Silent clickable JavaScript tests for catalog, sidebar, menus, dock, chrome, status, pointer and assistant canvases. Scripts are editable in text define boxes.".into(),startup:vec![]},Example{id:"editor-demo".into(),title:"Editor demo".into(),category:"Tests".into(),path:"tests/editor-demo.pd".into(),description:"Interactive editor demo: trigger, gate, gain, waveform, subpatch voice and embedded JavaScript demo.".into(),startup:vec![]},Example{id:"test-gop-arrays".into(),title:"GOP controls & embedded arrays".into(),category:"Tests".into(),path:"tests/gop-controls-arrays.pd".into(),description:"Test the GOP subpatch on the left and the abstraction on the right: toggle gate, draw an array, double-click to inspect, and return with Parent. This fixture is silent.".into(),startup:vec![]},Example{id:"test-javascript-creation".into(),title:"JavaScript onload / onbang".into(),category:"Tests".into(),path:"tests/javascript-creation.pd".into(),description:"onload creates a js creation trigger. Clicking it runs embedded onbang JavaScript and builds the working demo.".into(),startup:vec![]}]}
pub fn test_bundle()->String{
    let mut bytes=Vec::new();let mut files=vec![];
    for(path,source)in [("javascript-ui.pd",include_str!("../patches/tests/javascript-ui.pd")),("editor-demo.pd",include_str!("../patches/editor-demo.pd")),("javascript-creation.pd",include_str!("../patches/tests/javascript-creation.pd")),("gop-controls-arrays.pd",include_str!("../patches/tests/gop-controls-arrays.pd")),("runtime-view.pd",include_str!("../patches/tests/runtime-view.pd"))]{
        files.push(serde_json::json!({"path":format!("/pd/tests/{path}"),"offset":bytes.len(),"length":source.len()}));bytes.extend_from_slice(source.as_bytes());
    }let mut examples=serde_json::to_value(tests()).unwrap();for example in examples.as_array_mut().unwrap(){example["source"]=serde_json::json!("Bundled gpui-pd regression fixture");}serde_json::json!({"manifest":{"examples":examples,"files":files},"bytes":bytes}).to_string()
}

/// Catalog folders retain input order and the full category path at every depth.
#[derive(Debug)]
pub(crate) enum CatalogEntry {
    Folder { name:String, key:String, entries:Vec<CatalogEntry> },
    Example(usize),
}
#[derive(Debug)]
pub(crate) struct CatalogSection {pub name:String,pub entries:Vec<CatalogEntry>}
pub(crate) fn catalog_tree(examples:&[Example])->Vec<CatalogSection>{
    fn insert(entries:&mut Vec<CatalogEntry>,folders:&[&str],key:&str,index:usize){
        let Some((name,rest))=folders.split_first()else{entries.push(CatalogEntry::Example(index));return;};
        let next_key=format!("{key} / {name}");
        let position=entries.iter().position(|entry|matches!(entry,CatalogEntry::Folder{name:existing,..} if existing==name));
        let position=position.unwrap_or_else(||{entries.push(CatalogEntry::Folder{name:(*name).into(),key:next_key.clone(),entries:vec![]});entries.len()-1});
        if let CatalogEntry::Folder{entries,..}=&mut entries[position]{insert(entries,rest,&next_key,index);}
    }
    let mut sections:Vec<CatalogSection>=vec![];
    for(index,example)in examples.iter().enumerate(){
        // Keep older host-provided manifests compatible with the unified Help tree.
        let category=if let Some(suffix)=example.category.strip_prefix("ELSE / Help") {format!("Help / ELSE{suffix}")}else if let Some(suffix)=example.category.strip_prefix("Cyclone / Help"){format!("Help / Cyclone{suffix}")}else{example.category.clone()};
        let (section,path)=category.split_once(" / ").unwrap_or(("Music examples",&category));
        let position=sections.iter().position(|s|s.name==section).unwrap_or_else(||{sections.push(CatalogSection{name:section.into(),entries:vec![]});sections.len()-1});
        let folders=path.split(" / ").filter(|name|!name.is_empty()).collect::<Vec<_>>();
        insert(&mut sections[position].entries,&folders,section,index);
    }
    if !sections.iter().any(|s|s.name=="Help"){sections.push(CatalogSection{name:"Help".into(),entries:vec![]});}
    if let Some(help)=sections.iter_mut().find(|section|section.name=="Help"){
        help.entries.sort_by_key(|entry|match entry{CatalogEntry::Folder{name,..}=>match name.as_str(){"Pure Data"=>0,"Cyclone"=>1,"ELSE"=>2,_=>3},_=>4});
    }
    sections
}
#[cfg(test)]
mod hierarchy_tests {
    use super::*;
    #[test]
    fn catalog_keeps_all_folder_levels_and_same_named_siblings_separate(){
        let examples=[("Tutorial / 01 / A / Deep / More","one"),("Tutorial / 01 / A / Deep / More","two"),("Tutorial / 01 / B / Deep / More","three")].into_iter().map(|(category,title)|Example{id:title.into(),title:title.into(),category:category.into(),path:title.into(),description:String::new(),startup:vec![]}).collect::<Vec<_>>();
        let tree=catalog_tree(&examples);
        let tutorial=tree.iter().find(|section|section.name=="Tutorial").unwrap();
        assert!(tree.iter().any(|section|section.name=="Help"));
        fn leaves(entries:&[CatalogEntry],depth:usize,out:&mut Vec<(usize,usize)>){for entry in entries{match entry{CatalogEntry::Example(index)=>out.push((*index,depth)),CatalogEntry::Folder{entries,..}=>leaves(entries,depth+1,out)}}}
        let mut result=vec![];leaves(&tutorial.entries,0,&mut result);assert_eq!(result,[(0,4),(1,4),(2,4)]);
        if let CatalogEntry::Folder{entries,..}=&tutorial.entries[0]{assert_eq!(entries.len(),2);}else{panic!("chapter folder")}
    }
}

#[cfg(all(test,not(feature="help-none"),feature="native-host",not(target_family="wasm")))]
mod help_tests {
    use super::*;
    #[test]
    fn reference_help_is_bundled_with_companions_and_catalogued_once(){
        let catalog=crate::help_assets::load_selected().unwrap();
        set_help_examples(catalog.examples.clone());
        let bundle=crate::help_assets::load_for(catalog.examples.iter().find(|e|e.id.starts_with("pd-help-")).unwrap()).unwrap();
        let help=pd_help_examples();assert_eq!(help.len(),146);
        let manifest=&bundle.manifest;
        let files=manifest["files"].as_array().unwrap();let pack=&bundle.bytes;
        for example in &help {
            assert!(example.category.starts_with("Help / Pure Data / "));
            let file=files.iter().find(|file|file["path"]==format!("/pd/{}",example.path)).unwrap();
            let offset=file["offset"].as_u64().unwrap() as usize;let length=file["length"].as_u64().unwrap() as usize;
            crate::model::Patch::parse(std::str::from_utf8(&pack[offset..offset+length]).unwrap()).unwrap_or_else(|error|panic!("{}: {error}",example.title));
            assert_eq!(examples().iter().filter(|entry|entry.id==example.id).count(),1);
        }
        for name in ["textfile.txt","qlist.txt","array-object-help.txt","ds-text.txt"]{assert!(files.iter().any(|file|file["path"]==format!("/pd/doc/5.reference/{name}")));}
    }
    #[test]
    fn help_libraries_share_one_section_in_vanilla_first_order(){
        let examples=[("ELSE / Help / A","else"),("Cyclone / Help / B","cyclone"),("Help / Pure Data / C","pd")].into_iter().map(|(category,id)|Example{id:id.into(),title:id.into(),category:category.into(),path:id.into(),description:String::new(),startup:vec![]}).collect::<Vec<_>>();
        let tree=catalog_tree(&examples);assert_eq!(tree.len(),1);assert_eq!(tree[0].name,"Help");
        let names=tree[0].entries.iter().map(|entry|match entry{CatalogEntry::Folder{name,..}=>name.as_str(),_=>panic!("help library folder")}).collect::<Vec<_>>();assert_eq!(names,["Pure Data","Cyclone","ELSE"]);
    }
    #[cfg(feature="native-host")]
    #[test]
    fn vanilla_reference_controls_load_in_native_editor(){
        use crate::{model::Patch,live::LiveDocument};
        let storage=std::env::temp_dir().join(format!("gpui-pd-vanilla-help-{}",std::process::id()));
        let _host=crate::native_host::NativeHost::new(storage.clone()).unwrap();
        let catalog=crate::help_assets::load_selected().unwrap();
        _host.mount(&catalog.manifest.to_string(),&catalog.bytes).unwrap();
        set_help_examples(catalog.examples);
        for name in ["osc~-help.pd","metro-help.pd","text-object-help.pd","array-object-help.pd","sliders-help.pd"]{
            let Some(example)=pd_help_examples().into_iter().find(|example|example.title==name)else{panic!("Missing {name}")};
            crate::EditorHost::dispatch(&_host,"example",&example.id).unwrap();
            let path=storage.join("pd").join(&example.path);let source=std::fs::read_to_string(&path).unwrap();let mut patch=Patch::parse(&source).unwrap();patch.ensure_ids(&mut 1);
            let mut engine=pd_runtime::native::Engine::new(48000).unwrap();engine.search_path(&storage.join("pd/extra")).unwrap();engine.editor_load(LiveDocument::new(&patch,false,true),path.parent().unwrap()).unwrap();
            for _ in 0..20 {assert!(engine.render_block().iter().flatten().all(|value|value.is_finite()));}
            assert!(!engine.take_prints().contains("couldn't create"),"{name}");
        }
    }
}

#[cfg(test)]
mod graph_help_tests {
    #[test]
    fn graph_axis_records_survive_editor_round_trip(){
        let source="#N canvas 0 0 500 400 12;\n#N canvas 0 0 300 200 graph 0;\n#X array graph 16 float 3;\n#X xlabel -0.2 0 1 2;\n#X ylabel -0.3 -1 0 1;\n#X xticks 0 1 5;\n#X yticks 0 0.1 5;\n#X coords 0 1 15 -1 200 100 1;\n#X restore 20 20 graph;\n";
        let patch=crate::model::Patch::parse(source).unwrap();let again=crate::model::Patch::parse(&patch.source()).unwrap();assert_eq!(patch,again);
        for record in ["#X xlabel -0.2 0 1 2;","#X ylabel -0.3 -1 0 1;","#X xticks 0 1 5;","#X yticks 0 0.1 5;"]{assert!(again.source().contains(record));}
    }
}
