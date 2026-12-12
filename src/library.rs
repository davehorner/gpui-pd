use serde::{Deserialize, Serialize};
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
    serde_json::from_str(include_str!("../patches/library.json"))
        .expect("Valid bundled example catalog")
}
#[cfg(test)]
mod catalog_tests{
    #[test]fn core_catalog_contains_only_upstream_examples(){
        let examples=super::examples();assert_eq!(examples.len(),17);
        assert!(examples.iter().all(|example|!example.path.starts_with("music/")));
    }
}

/// Small original regression fixtures, separate from the upstream music catalog.
pub fn tests()->Vec<Example>{vec![Example{id:"test-gop-arrays".into(),title:"GOP controls & embedded arrays".into(),category:"Tests".into(),path:"tests/gop-controls-arrays.pd".into(),description:"Test the GOP subpatch on the left and the abstraction on the right: toggle gate, draw an array, double-click to inspect, and return with Parent. This fixture is silent.".into(),startup:vec![]},Example{id:"test-javascript-creation".into(),title:"JavaScript onload / onbang".into(),category:"Tests".into(),path:"tests/javascript-creation.pd".into(),description:"onload creates a js creation trigger. Clicking it runs embedded onbang JavaScript and builds the working demo.".into(),startup:vec![]}]}
pub fn test_bundle()->String{
    let mut bytes=Vec::new();let mut files=vec![];
    for(path,source)in [("javascript-creation.pd",include_str!("../patches/tests/javascript-creation.pd")),("gop-controls-arrays.pd",include_str!("../patches/tests/gop-controls-arrays.pd")),("runtime-view.pd",include_str!("../patches/tests/runtime-view.pd"))]{
        files.push(serde_json::json!({"path":format!("/pd/tests/{path}"),"offset":bytes.len(),"length":source.len()}));bytes.extend_from_slice(source.as_bytes());
    }let mut examples=serde_json::to_value(tests()).unwrap();for example in examples.as_array_mut().unwrap(){example["source"]=serde_json::json!("Bundled gpui-pd regression fixture");}serde_json::json!({"manifest":{"examples":examples,"files":files},"bytes":bytes}).to_string()
}
