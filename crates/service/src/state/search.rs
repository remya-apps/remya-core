//! Search the labels and identifiers users can actually act on.
use serde_json::{Value, json};

fn text<'a>(obj: &'a Value, key: &str) -> &'a str {
    obj[key].as_str().unwrap_or_default()
}

struct Query<'a> {
    phrase: &'a str,
    terms: Vec<&'a str>,
}

impl Query<'_> {
    fn matches(&self, fields: &[&str]) -> bool {
        self.terms
            .iter()
            .all(|term| fields.iter().any(|field| field.contains(term)))
    }

    /// Exact and prefix matches precede other all-term matches.
    fn rank(&self, fields: &[&str]) -> Option<u8> {
        if fields.contains(&self.phrase) {
            Some(0)
        } else if fields.iter().any(|field| field.starts_with(self.phrase)) {
            Some(2)
        } else {
            self.matches(fields).then_some(4)
        }
    }
}

fn page_match(query: &Query<'_>, page: &Value, category: &str) -> Option<(u8, Value)> {
    let id = text(page, "id");
    let title = text(page, "title").to_lowercase();
    let context = format!(
        "{id} {title} {category} {} {}",
        text(page, "category"),
        text(page, "description")
    )
    .to_lowercase();
    let mut best = query
        .rank(&[id, &title])
        .or_else(|| query.matches(&[&context]).then_some(7));
    if page["windowsUris"]
        .as_array()
        .is_some_and(|uris| uris.iter().any(|uri| uri.as_str() == Some(query.phrase)))
    {
        best = Some(0);
    }
    let mut matched = None;
    for section in page["sections"].as_array()? {
        let section_title = text(section, "title").to_lowercase();
        if query.matches(&[&context, &section_title]) && best.is_none_or(|rank| rank > 7) {
            best = Some(7);
            matched = None;
        }
        for control in section["controls"].as_array()? {
            let control_id = text(control, "id");
            let label = text(control, "title").to_lowercase();
            let option = remya_input::config::option(control_id).map_or("", |opt| opt.name);
            let score = query
                .rank(&[control_id, &label, option])
                .map(|rank| rank + 1)
                .or_else(|| {
                    query
                        .matches(&[&context, control_id, &label, option, &section_title])
                        .then_some(8)
                });
            if let Some(score) = score
                && best.is_none_or(|current| score < current)
            {
                best = Some(score);
                matched = Some(control);
            }
        }
    }
    let mut result = json!({"id": id, "title": page["title"], "category": page["category"]});
    if let Some(control) = matched {
        result["match"] = json!({"id": control["id"], "title": control["title"]});
    }
    best.map(|score| (score, result))
}

pub(super) fn ranked(catalog: &Value, query: &str, apps: Vec<Value>) -> Value {
    let phrase = query.trim().to_lowercase();
    let query = Query {
        phrase: &phrase,
        terms: phrase.split_whitespace().collect(),
    };
    let mut hits = Vec::new();
    for page in catalog["pages"].as_array().unwrap() {
        let category = catalog["categories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == page["category"])
            .map_or("", |c| text(c, "title"));
        if let Some(hit) = page_match(&query, page, category) {
            hits.push(hit);
        }
    }
    for row in apps {
        let rank = query
            .rank(&[text(&row, "id"), &text(&row, "title").to_lowercase()])
            .map_or(7, |rank| rank + u8::from(row["id"] != row["page"]));
        hits.push((rank, row));
    }
    hits.sort_by_key(|(rank, _)| *rank);
    json!({"pages": hits.into_iter().map(|(_, row)| row).collect::<Vec<_>>()})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_named_controls_and_hyprland_options_without_indexing_internal_metadata() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../../assets/catalog.json")).unwrap();
        let lookup = |q| ranked(&catalog, q, vec![])["pages"].clone();
        assert_eq!(lookup("DisPLay")[0]["id"], "display");
        for q in ["Pointer speed", "mouse.pointer-speed", "input:sensitivity"] {
            assert_eq!(lookup(q)[0]["match"]["id"], "mouse.pointer-speed", "{q}");
        }
        assert_eq!(lookup("ms-settings:display")[0]["id"], "display");
        assert!(lookup("windowsUris").as_array().unwrap().is_empty());
        let app = json!({"id":"pointer", "page":"pointer", "title":"Pointer", "app":"example"});
        assert_eq!(
            ranked(&catalog, "pointer", vec![app])["pages"][0]["app"],
            "example"
        );
    }
}
