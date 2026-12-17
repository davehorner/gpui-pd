//! Grouped help search, using GPUI Kit's native searchable combobox.
use crate::library::Example;
use gpui_kit::{SharedString,component::searchable_list::{SearchableGroup,SearchableListItem,SearchableVec}};
use std::sync::Arc;
#[derive(Clone)]
pub(crate) struct HelpItem { id:String, title:SharedString, search:Arc<str> }
impl SearchableListItem for HelpItem {
    type Value=String;
    fn title(&self)->SharedString{self.title.clone()}
    fn value(&self)->&String{&self.id}
    fn matches(&self,query:&str)->bool{query.to_lowercase().split_whitespace().all(|word|self.search.contains(word))}
}
pub(crate) type HelpDelegate=SearchableVec<SearchableGroup<HelpItem>>;
fn library(example:&Example)->Option<&'static str>{
    if example.id.starts_with("pd-help-"){Some("Pure Data")}
    else if example.id.starts_with("cyclone-help-"){Some("Cyclone")}
    else if example.id.starts_with("else-help-"){Some("ELSE")}else if example.category=="Tests"{Some("Tests")}else{Some("Examples")}
}
pub(crate) fn groups(examples:&[Example])->Vec<SearchableGroup<HelpItem>>{
    let sources=crate::help_catalog::host_search();
    ["Pure Data","Cyclone","ELSE","Examples","Tests"].into_iter().filter_map(|name|{
        let mut items=examples.iter().filter(|example|library(example)==Some(name)).map(|example|{
            let source=sources.get(&example.path).map(String::as_str).unwrap_or_default();
            HelpItem{id:example.id.clone(),title:example.title.clone().into(),search:format!("{name} {} {} {} {source}",example.title,example.path,example.description).to_lowercase().into()}
        }).collect::<Vec<_>>();
        items.sort_by(|a,b|a.title.to_lowercase().cmp(&b.title.to_lowercase()).then_with(||a.id.cmp(&b.id)));items.dedup_by(|a,b|a.id==b.id);
        (!items.is_empty()).then(||SearchableGroup::new(name).items(items))
    }).collect()
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn core_examples_are_searchable_as_examples(){
  let examples:Vec<Example>=serde_json::from_str(include_str!("../patches/library.json")).unwrap();
  let groups=groups(&examples);let group=groups.iter().find(|g|g.title.as_ref()=="Examples").unwrap();
  assert_eq!(group.items.len(),17);assert!(group.items.iter().all(|item|item.matches("examples")));
 }
 #[test]fn regression_fixtures_have_a_separate_tests_group(){
  let examples=crate::library::tests();let groups=groups(&examples);
  assert_eq!(groups.len(),1);assert_eq!(groups[0].title.as_ref(),"Tests");assert_eq!(groups[0].items.len(),4);
  assert!(groups[0].items.iter().any(|item|item.value()=="editor-demo"));
  assert!(groups[0].items.iter().any(|item|item.value()=="test-gop-arrays"));
  assert!(groups[0].items.iter().any(|item|item.value()=="test-javascript-ui"));
 }
 #[cfg(all(not(feature="help-none"),feature="native-host",not(target_family="wasm")))]
 #[test]fn search_is_grouped_and_matches_names_libraries_and_patch_text(){
  let help=crate::help_assets::load_selected().unwrap();crate::library::set_help_examples(help.examples);crate::help_catalog::set_host_metadata(&help.metadata).unwrap();
  let oscillator=crate::library::pd_help_examples().into_iter().find(|e|e.id=="pd-help-osc~-help.pd").unwrap();let pack=crate::help_assets::load_for(&oscillator).unwrap();crate::help_catalog::set_host_metadata(&pack.metadata).unwrap();
  let examples=crate::library::help_examples();let groups=groups(&examples);assert_eq!(groups[0].title.as_ref(),"Pure Data");assert_eq!(groups.iter().map(|group|group.items.len()).sum::<usize>(),examples.len());
  let oscillator=groups[0].items.iter().find(|item|item.id=="pd-help-osc~-help.pd").unwrap();assert!(oscillator.matches("PURE DATA osc~"));assert!(oscillator.matches("cosine"));assert!(!oscillator.matches("osc~ nonexistent_query"));
  let ids=groups.iter().flat_map(|group|group.items.iter().map(|item|item.id.clone())).collect::<std::collections::BTreeSet<_>>();assert_eq!(ids.len(),examples.len());
 }
}
