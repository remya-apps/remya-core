//! Installed-locale discovery with readable names.
use super::canonical_id;
use std::{collections::BTreeMap, process::Command};

/// Generated locales with names from their `LC_IDENTIFICATION`, plus C and POSIX.
pub fn installed() -> Result<Vec<(String, String)>, String> {
    let names = crate::services::list_locales()?;
    let output = Command::new("locale")
        .args(["-a", "-v"])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("Cannot describe installed locales".into());
    }
    let labels = labels(&String::from_utf8_lossy(&output.stdout));
    let mut locales: Vec<(String, String)> = names
        .iter()
        .filter(|n| !n.is_empty())
        .map(|name| {
            let label = labels
                .get(name)
                .cloned()
                .unwrap_or_else(|| format!("Untranslated ({})", canonical_id(name)));
            (canonical_id(name), label)
        })
        .collect();
    locales.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    Ok(locales)
}

/// Readable names from `locale -a -v`: "Language (Territory)", with any modifier
/// or non-UTF-8 character set so that similar locales stay distinguishable.
pub(super) fn labels(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for block in text.split("locale: ").skip(1) {
        let Some(name) = block.split_whitespace().next() else {
            continue;
        };
        let field = |key: &str| {
            block.lines().find_map(|line| {
                let (k, v) = line.split_once('|')?;
                (k.trim() == key).then(|| v.trim().to_owned())
            })
        };
        let Some(language) = field("language").filter(|l| !l.is_empty()) else {
            out.insert(
                name.to_owned(),
                format!("Untranslated ({})", canonical_id(name)),
            );
            continue;
        };
        let mut details: Vec<String> = field("territory").into_iter().collect();
        if let Some((_, modifier)) = name.split_once('@') {
            details.push(modifier.to_owned());
        }
        if let Some(codeset) = field("codeset").filter(|c| c != "UTF-8") {
            details.push(codeset);
        }
        let label = if details.is_empty() {
            language
        } else {
            format!("{language} ({})", details.join(", "))
        };
        out.insert(name.to_owned(), label);
    }
    out
}
