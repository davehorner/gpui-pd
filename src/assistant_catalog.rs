//! Read-only, paged discovery over the same mounted tree shown in the sidebar.
use crate::library::{CatalogEntry, Example};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
#[derive(Clone, Serialize)]
pub(crate) struct Entry {
    pub id: String,
    pub title: String,
    pub path: String,
    pub category: String,
    pub breadcrumbs: Vec<String>,
    pub description: String,
    pub kind: &'static str,
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Query {
    pub action: String,
    pub scope: String,
    pub query: String,
    pub folder: String,
    pub id: Option<String>,
    pub offset: usize,
    pub limit: usize,
}
impl Default for Query {
    fn default() -> Self {
        Self {
            action: "summary".into(),
            scope: "all".into(),
            query: String::new(),
            folder: String::new(),
            id: None,
            offset: 0,
            limit: 30,
        }
    }
}
impl Query {
    pub fn parse(argument: &str) -> Result<Self, String> {
        let query: Self = if argument.is_empty() {
            Self::default()
        } else {
            serde_json::from_str(argument).map_err(|e| e.to_string())?
        };
        if !["all", "lessons", "help", "tests"].contains(&query.scope.as_str()) {
            return Err("scope must be all, lessons, help or tests".into());
        }
        if !(1..=100).contains(&query.limit) {
            return Err("limit must be 1..100".into());
        }
        if query.query.len() > 1024 || query.folder.len() > 4096 {
            return Err("Catalog search is too long".into());
        }
        Ok(query)
    }
}
pub(crate) fn entries(examples: &[Example]) -> Vec<Entry> {
    fn walk(
        nodes: &[CatalogEntry],
        examples: &[Example],
        path: &mut Vec<String>,
        rows: &mut Vec<Entry>,
        seen: &mut std::collections::BTreeSet<String>,
    ) {
        for node in nodes {
            match node {
                CatalogEntry::Folder { name, entries, .. } => {
                    path.push(name.clone());
                    walk(entries, examples, path, rows, seen);
                    path.pop();
                }
                CatalogEntry::Example(i) => {
                    let e = &examples[*i];
                    if !seen.insert(e.id.clone()) {
                        continue;
                    }
                    let kind = if e.id.starts_with("pd-help-")
                        || e.id.starts_with("else-help-")
                        || e.id.starts_with("cyclone-help-")
                    {
                        "help"
                    } else if e.category == "Tests" || e.category.starts_with("Tests / ") {
                        "tests"
                    } else {
                        "lessons"
                    };
                    rows.push(Entry {
                        id: e.id.clone(),
                        title: e.title.clone(),
                        path: e.path.clone(),
                        category: path.join(" / "),
                        breadcrumbs: path.clone(),
                        description: e.description.clone(),
                        kind,
                    });
                }
            }
        }
    }
    let mut rows = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for section in crate::library::catalog_tree(examples) {
        walk(
            &section.entries,
            examples,
            &mut vec![section.name],
            &mut rows,
            &mut seen,
        );
    }
    rows
}
fn matches(
    entry: &Entry,
    query: &Query,
    search: &std::collections::BTreeMap<String, String>,
) -> bool {
    (query.scope == "all" || query.scope == entry.kind)
        && (query.folder.is_empty()
            || entry.category == query.folder
            || entry.category.starts_with(&format!("{} / ", query.folder)))
        && (query.query.trim().is_empty() || {
            let text = format!(
                "{} {} {} {} {}",
                entry.title,
                entry.path,
                entry.category,
                entry.description,
                search
                    .get(&entry.path)
                    .map(String::as_str)
                    .unwrap_or_default()
            )
            .to_lowercase();
            query
                .query
                .to_lowercase()
                .split_whitespace()
                .all(|word| text.contains(word))
        })
}
fn folders(rows: &[&Entry], parent: &str) -> Vec<Value> {
    let mut groups: Vec<(String, String, usize)> = vec![];
    for e in rows {
        let suffix = if parent.is_empty() {
            e.category.as_str()
        } else if let Some(suffix) = e.category.strip_prefix(&format!("{parent} / ")) {
            suffix
        } else {
            continue;
        };
        let name = suffix.split(" / ").next().unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let path = if parent.is_empty() {
            name.into()
        } else {
            format!("{parent} / {name}")
        };
        if let Some(group) = groups.iter_mut().find(|g| g.0 == path) {
            group.2 += 1;
        } else {
            groups.push((path, name.into(), 1));
        }
    }
    groups
        .into_iter()
        .map(|(path, name, count)| json!({"folder":path,"name":name,"count":count}))
        .collect()
}
pub(crate) fn selection<'a>(
    rows: &'a [Entry],
    query: &Query,
    current: Option<&str>,
    search: &std::collections::BTreeMap<String, String>,
) -> Result<&'a Entry, String> {
    if query.action == "open" || query.action == "details" {
        let id = query
            .id
            .as_deref()
            .ok_or("Expected catalog id; use search or list first")?;
        return rows
            .iter()
            .find(|e| e.id == id)
            .ok_or("Unknown catalog id")
            .map_err(Into::into);
    }
    let filtered = rows
        .iter()
        .filter(|e| matches(e, query, search))
        .collect::<Vec<_>>();
    let index = filtered
        .iter()
        .position(|e| Some(e.id.as_str()) == current)
        .ok_or("Current document is not in this selection; open a listed lesson first")?;
    let index = match query.action.as_str() {
        "next" => index.checked_add(1),
        "previous" => index.checked_sub(1),
        _ => return Err("Expected open, details, next or previous".into()),
    }
    .ok_or("End of catalog selection")?;
    filtered
        .get(index)
        .copied()
        .ok_or("End of catalog selection")
        .map_err(Into::into)
}
pub(crate) fn inspect(
    rows: &[Entry],
    query: &Query,
    current: Option<&str>,
    search: &std::collections::BTreeMap<String, String>,
) -> Result<Value, String> {
    if !["summary", "state", "tree", "list", "search", "details"].contains(&query.action.as_str()) {
        return Err("Catalog action must be summary, state, tree, list, search, details, open, next, previous or show".into());
    }
    let filtered = rows
        .iter()
        .filter(|e| matches(e, query, search))
        .collect::<Vec<_>>();
    let current_entry = rows.iter().find(|e| Some(e.id.as_str()) == current);
    let index = filtered.iter().position(|e| Some(e.id.as_str()) == current);
    let root = folders(&filtered, &query.folder);
    let chapters = root
        .iter()
        .flat_map(|folder| folders(&filtered, folder["folder"].as_str().unwrap()))
        .take(100)
        .collect::<Vec<_>>();
    let mut value = json!({"scope":query.scope,"query":query.query,"folder":query.folder,"total":filtered.len(),"available":{"all":rows.len(),"lessons":rows.iter().filter(|e|e.kind=="lessons").count(),"help":rows.iter().filter(|e|e.kind=="help").count(),"tests":rows.iter().filter(|e|e.kind=="tests").count()},"current":current_entry,"previous":index.and_then(|i|i.checked_sub(1)).and_then(|i|filtered.get(i)),"next":index.and_then(|i|filtered.get(i+1)),"order":"Mounted sidebar order; search does not change UI filters or download patches"});
    match query.action.as_str() {
        "summary" | "state" => {
            value["folders"] = json!(root);
            value["chapters"] = json!(chapters);
        }
        "tree" => {
            value["folders"] = json!(
                root.iter()
                    .skip(query.offset)
                    .take(query.limit)
                    .collect::<Vec<_>>()
            );
            value["folder_total"] = json!(root.len());
            value["offset"] = json!(query.offset);
            value["next_offset"] = json!(
                (query.offset.saturating_add(query.limit) < root.len())
                    .then(|| query.offset + query.limit)
            );
        }
        "list" | "search" => {
            value["items"] = json!(
                filtered
                    .iter()
                    .skip(query.offset)
                    .take(query.limit)
                    .collect::<Vec<_>>()
            );
            value["offset"] = json!(query.offset);
            value["next_offset"] = json!(
                (query.offset.saturating_add(query.limit) < filtered.len())
                    .then(|| query.offset + query.limit)
            );
        }
        "details" => {
            value["item"] = json!(selection(rows, query, current, search)?);
        }
        _ => {}
    }
    Ok(value)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Vec<Entry> {
        entries(
            &[
                ("a", "Tutorial / Part 1 / Basics", "1.pd"),
                ("b", "Tutorial / Part 2 / Synthesis", "synth.pd"),
                ("c", "Tutorial / Part 1 / Basics", "2.pd"),
                ("else-help-osc", "Help / ELSE", "osc-help.pd"),
            ]
            .into_iter()
            .map(|(id, category, title)| Example {
                id: id.into(),
                category: category.into(),
                title: title.into(),
                path: title.into(),
                description: String::new(),
                startup: vec![],
            })
            .collect::<Vec<_>>(),
        )
    }
    #[test]
    fn navigation_follows_the_toc_and_search_does_not_change_it() {
        let rows = fixture();
        let search = Default::default();
        assert_eq!(
            rows.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["a", "c", "b", "else-help-osc"]
        );
        let q = Query::parse(r#"{"action":"next","scope":"lessons"}"#).unwrap();
        assert_eq!(selection(&rows, &q, Some("a"), &search).unwrap().id, "c");
        let q =
            Query::parse(r#"{"action":"search","scope":"lessons","query":"synthesis","limit":1}"#)
                .unwrap();
        let result = inspect(&rows, &q, Some("a"), &search).unwrap();
        assert_eq!(result["total"], 1);
        assert_eq!(result["items"][0]["id"], "b");
        assert_eq!(result["available"]["help"], 1);
    }
    #[test]
    fn chapters_pagination_and_unknown_ids_are_explicit() {
        let rows = fixture();
        let search = Default::default();
        let q = Query::parse(r#"{"action":"tree","folder":"Tutorial","scope":"lessons"}"#).unwrap();
        let result = inspect(&rows, &q, Some("a"), &search).unwrap();
        assert_eq!(result["folders"][0]["name"], "Part 1");
        assert_eq!(result["folders"][0]["count"], 2);
        let q = Query::parse(r#"{"action":"list","scope":"lessons","limit":1}"#).unwrap();
        assert_eq!(inspect(&rows, &q, None, &search).unwrap()["next_offset"], 1);
        assert!(Query::parse(r#"{"limit":0}"#).is_err());
        let q = Query::parse(r#"{"action":"open","id":"missing"}"#).unwrap();
        assert!(selection(&rows, &q, None, &search).is_err());
    }
}
