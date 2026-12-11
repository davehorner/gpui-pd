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
mod tests{
    #[test]fn core_catalog_contains_only_upstream_examples(){
        let examples=super::examples();assert_eq!(examples.len(),17);
        assert!(examples.iter().all(|example|!example.path.starts_with("music/")));
    }
}
