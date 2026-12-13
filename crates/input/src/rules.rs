//! Workspace rules: request validation, live readback and write confirmation.
use super::*;

/// A live `workspacerules` entry, keyed like `WorkspaceRule`.
fn rule_value(e: &Value, key: &str) -> Value {
    e[match key {
        "workspace" => "workspaceString",
        "default_name" => "defaultName",
        other => other,
    }]
    .clone()
}

/// True when Hyprland reports every saved rule and dropped the fields of removed ones.
///
/// shortcut: Hyprland merges rules for the same workspace, so a field removed here that
/// another file sets the same way never disappears and the write times out and is undone.
pub(crate) fn rules_match(
    next: &[WorkspaceRule],
    before: &[WorkspaceRule],
    live: &[Value],
) -> bool {
    let entry = |w: &str| live.iter().find(|e| e["workspaceString"] == w);
    let has = |e: Option<&Value>, key: &str, v: Value| e.is_some_and(|e| rule_value(e, key) == v);
    let present = next.iter().all(|r| {
        let e = entry(&r.workspace);
        e.is_some()
            && (r.monitor.is_empty() || has(e, "monitor", json!(r.monitor)))
            && (!r.default || has(e, "default", json!(true)))
            && (!r.persistent || has(e, "persistent", json!(true)))
            && (r.default_name.is_empty() || has(e, "default_name", json!(r.default_name)))
    });
    let gone = before.iter().filter(|b| !next.contains(b)).all(|b| {
        let n = next.iter().find(|r| r.workspace == b.workspace);
        let e = entry(&b.workspace);
        (b.monitor.is_empty()
            || n.is_some_and(|n| !n.monitor.is_empty())
            || !has(e, "monitor", json!(b.monitor)))
            && (!b.default || n.is_some_and(|n| n.default) || !has(e, "default", json!(true)))
            && (!b.persistent
                || n.is_some_and(|n| n.persistent)
                || !has(e, "persistent", json!(true)))
            && (b.default_name.is_empty()
                || n.is_some_and(|n| !n.default_name.is_empty())
                || !has(e, "default_name", json!(b.default_name)))
    });
    present && gone
}

pub(crate) fn verifies_workspace_rules(
    next: &[WorkspaceRule],
    before: &[WorkspaceRule],
    live: &[Value],
) -> bool {
    let mut live_selectors = BTreeSet::new();
    if !live.iter().all(|entry| {
        entry["workspaceString"]
            .as_str()
            .is_some_and(|workspace| !workspace.is_empty() && live_selectors.insert(workspace))
    }) {
        return false;
    }
    let mut selectors = BTreeSet::new();
    let valid = next.iter().all(|rule| {
        selectors.insert(rule.workspace.as_str())
            && validate_rule(&json!(rule)).is_ok_and(|(validated, _)| validated == *rule)
    });
    // With no fields, the selector itself is the only evidence of an old rule.
    let removed = before
        .iter()
        .filter(|rule| {
            rule.monitor.is_empty()
                && !rule.default
                && !rule.persistent
                && rule.default_name.is_empty()
        })
        .all(|rule| {
            selectors.contains(rule.workspace.as_str())
                || !live_selectors.contains(rule.workspace.as_str())
        });
    valid && removed && rules_match(next, before, live)
}

/// A checked rule and the workspace of the rule it replaces.
pub(crate) fn validate_rule(request: &Value) -> Result<(WorkspaceRule, Option<String>), String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Request {
        workspace: String,
        #[serde(default)]
        monitor: String,
        #[serde(default)]
        default: bool,
        #[serde(default)]
        persistent: bool,
        #[serde(default)]
        default_name: String,
        #[serde(default)]
        previous: Option<String>,
    }
    let r: Request = serde_json::from_value(request.clone()).map_err(|_| {
        invalid("Expected workspace, monitor, default, persistent, default_name and previous")
    })?;
    let workspace = selector(&r.workspace)
        .ok_or_else(|| invalid("Use a workspace number, name:<name> or special:<name>"))?;
    let monitor = r.monitor.trim();
    if monitor.len() > 64
        || !monitor
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    {
        return Err(invalid("Use a display connector name such as DP-1"));
    }
    if r.default && (monitor.is_empty() || workspace.starts_with("special:")) {
        return Err(invalid(
            "A display can start with a regular workspace only, and needs a display chosen",
        ));
    }
    let default_name = r.default_name.trim();
    if !config::plain(default_name, 64) || (!default_name.is_empty() && workspace.contains(':')) {
        return Err(invalid("Only a numbered workspace takes a one-line name"));
    }
    Ok((
        WorkspaceRule {
            workspace,
            monitor: monitor.to_owned(),
            default: r.default,
            persistent: r.persistent,
            default_name: default_name.to_owned(),
        },
        r.previous,
    ))
}

/// A workspace selector Settings writes: a number, `name:<text>` or `special:<text>`.
pub(crate) fn selector(text: &str) -> Option<String> {
    let text = text.trim();
    if text.parse::<u32>().is_ok_and(|n| (1..=9999).contains(&n)) {
        return Some(text.trim_start_matches('0').to_owned());
    }
    let (kind, name) = text.split_once(':')?;
    let name = name.trim();
    (["name", "special"].contains(&kind) && !name.is_empty() && config::plain(name, 64))
        .then(|| format!("{kind}:{name}"))
}

impl<H: Hypr> Input<H> {
    /// Every live workspace rule; `settings` marks the ones Settings wrote.
    pub(crate) fn live_rules(&self) -> Vec<Value> {
        let saved = self.saved.as_ref().map(|s| &s.rules[..]).unwrap_or(&[]);
        self.observed
            .workspace_rules
            .iter()
            .map(|e| {
                let workspace = rule_value(e, "workspace");
                json!({
                    "workspace": workspace,
                    "monitor": rule_value(e, "monitor").as_str().unwrap_or_default(),
                    "default": rule_value(e, "default") == true,
                    "persistent": rule_value(e, "persistent") == true,
                    "default_name": rule_value(e, "default_name").as_str().unwrap_or_default(),
                    "settings": saved.iter().any(|r| workspace == r.workspace.as_str()),
                })
            })
            .collect()
    }
}
