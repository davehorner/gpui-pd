//! Configured model-free tours, independent of the MCP feature.
#[derive(Clone,serde::Deserialize,serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Asset{pub id:String,pub title:String,pub file:String}
pub(crate) fn parse(value:&serde_json::Value)->Result<Vec<Asset>,String>{
 let assets:Vec<Asset>=serde_json::from_value(value.clone()).map_err(|e|e.to_string())?;
 let mut ids=std::collections::BTreeSet::new();
 for a in &assets{
  if a.id.is_empty()||a.title.trim().is_empty()||!ids.insert(a.id.clone()){return Err("Assist IDs must be unique and titles nonempty".into())}
  if !a.file.ends_with(".json")||a.file.contains([':', '\\'])||a.file.starts_with('/')||a.file.split('/').any(|p|p.is_empty()||p==".."||p=="."){return Err("Assist file must be a relative JSON asset path".into())}
 }
 Ok(assets)
}
#[cfg(test)]mod tests{use super::*;#[test]fn validates_asset_paths_and_unique_ids(){
 assert!(parse(&serde_json::json!([{"id":"tour","title":"Full tour","file":"tour.assist.json"}])).is_ok());
 for file in ["../tour.json","/tour.json","C:/tour.json","a/../tour.json"]{assert!(parse(&serde_json::json!([{"id":"t","title":"Tour","file":file}])).is_err());}
 assert!(parse(&serde_json::json!([{"id":"t","title":"Tour","file":"a.json"},{"id":"t","title":"Tour","file":"b.json"}])).is_err());
}}
