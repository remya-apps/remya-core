//! Provider rows: visibility classification and the visible/addable catalog.
use super::prefs::Custom;
use serde_json::{Value, json};
use std::collections::HashSet;

/// Removes account e-mail addresses at any depth before usage leaves CodexBar.
pub(super) fn strip_email(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|key, _| !key.to_ascii_lowercase().ends_with("email"));
            map.values_mut().for_each(strip_email);
        }
        Value::Array(items) => items.iter_mut().for_each(strip_email),
        _ => {}
    }
}

pub(super) fn credential_configured(dump: Option<&Value>) -> bool {
    dump.is_some_and(|entry| {
        ["apiKey", "cookieHeader"]
            .iter()
            .any(|key| entry[key].as_str().is_some_and(|s| !s.is_empty()))
            || entry["tokenAccounts"]
                .as_array()
                .is_some_and(|accounts| !accounts.is_empty())
            || entry["tokenAccounts"]
                .as_object()
                .is_some_and(|accounts| !accounts.is_empty())
    })
}

#[derive(Debug, PartialEq)]
enum Visibility {
    Visible(&'static str, Option<String>),
    Catalog,
    Hidden,
}

/// Ready usage, or a configured credential, makes a provider visible. Runtime
/// failures of providers without a Linux credential path stay hidden.
fn classify(provider: &Value, dump: Option<&Value>, usage: Option<&Value>) -> Visibility {
    let auth = &provider["authentication"];
    let error = usage.map(|row| &row["error"]).filter(|e| e.is_object());
    if usage.is_some_and(|row| row["usage"].is_object()) {
        return Visibility::Visible("ready", None);
    }
    if credential_configured(dump) {
        return match error {
            Some(error) => Visibility::Visible("error", Some(short_error(error))),
            None => Visibility::Visible("needs-setup", None),
        };
    }
    let supports =
        auth["supportsConfigAPIKey"] == true || auth["supportsConfigCookieHeader"] == true;
    if error.is_some_and(|e| e["kind"] == "runtime") && !supports {
        return Visibility::Hidden;
    }
    Visibility::Catalog
}

/// One bounded line, including for errors returned by provider detail reads.
pub(super) fn short_error(error: &Value) -> String {
    let line = error["message"]
        .as_str()
        .unwrap_or("Usage unavailable")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if line.chars().count() > 200 {
        format!("{}…", line.chars().take(199).collect::<String>())
    } else {
        line
    }
}

pub(super) fn summarize_usage(mut state: Value, visible: &[Value]) -> Value {
    let failures = visible
        .iter()
        .filter(|row| row["usageError"].is_string())
        .count();
    if failures > 0 {
        state["error"] = json!(format!(
            "Usage could not be read for {failures} tracked provider{}.",
            if failures == 1 { "" } else { "s" }
        ));
    }
    state
}

fn models_dev_id(id: &str, catalog: Option<&Value>) -> Option<String> {
    let alias = match id {
        "claude" => Some("anthropic"),
        "codex" => Some("openai"),
        "gemini" | "antigravity" => Some("google"),
        "moonshot" => Some("moonshotai"),
        "xai" | "grok" => Some("xai"),
        "vertexai" => Some("google-vertex"),
        _ => None,
    };
    alias.map(str::to_owned).or_else(|| {
        catalog
            .is_some_and(|catalog| catalog[id].is_object())
            .then(|| id.to_owned())
    })
}

fn window_label(minutes: Option<u64>) -> Option<String> {
    match minutes? {
        10080 => Some("Week".into()),
        1440 => Some("Day".into()),
        m if m > 0 && m < 1440 && m % 60 == 0 => Some(format!("{}h", m / 60)),
        _ => None,
    }
}

fn windows(usage: Option<&Value>) -> Vec<Value> {
    let Some(row) = usage.filter(|row| row["usage"].is_object()) else {
        return Vec::new();
    };
    ["primary", "secondary", "tertiary"]
        .into_iter()
        .filter_map(|slot| {
            let window = &row["usage"][slot];
            let used = window["usedPercent"].as_f64()?;
            let minutes = window["windowMinutes"].as_u64();
            let label = row["rateWindowLabels"][slot]
                .as_str()
                .map(str::to_owned)
                .or_else(|| window_label(minutes));
            Some(json!({"slot":slot,"label":label,"windowMinutes":minutes,
                "usedPercent":used,"resetsAt":window["resetsAt"].as_str()}))
        })
        .collect()
}

pub(super) struct Inputs<'a> {
    pub(super) providers: &'a [Value],
    pub(super) dump: &'a [Value],
    pub(super) usage: &'a [Value],
    pub(super) custom: &'a [(Custom, bool)],
    pub(super) models_dev: Option<&'a Value>,
}

fn codexbar_credential(provider: &Value, configured: Option<bool>) -> Value {
    let auth = &provider["authentication"];
    let mut credential = json!({"apiKey":auth["supportsConfigAPIKey"] == true,
        "cookie":auth["supportsConfigCookieHeader"] == true});
    if let Some(configured) = configured {
        credential["configured"] = json!(configured);
    }
    credential
}

pub(super) fn source_modes(provider: &Value) -> Value {
    json!(
        provider["authentication"]["sourceModes"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    )
}

/// Returns the visible provider rows and the addable catalog.
pub(super) fn build(inputs: &Inputs) -> (Vec<Value>, Vec<Value>) {
    let mut visible = Vec::new();
    let mut catalog = Vec::new();
    let mut mapped = HashSet::new();
    for provider in inputs.providers {
        let id = provider["provider"].as_str().unwrap_or_default();
        let dump = inputs.dump.iter().find(|entry| entry["id"] == id);
        let usage = inputs.usage.iter().find(|row| row["provider"] == id);
        let models_dev = models_dev_id(id, inputs.models_dev);
        mapped.extend(models_dev.clone());
        mapped.insert(id.to_owned());
        match classify(provider, dump, usage) {
            Visibility::Visible(status, error) => {
                let ready = usage.filter(|row| row["usage"].is_object());
                let source = ready
                    .and_then(|row| row["source"].as_str())
                    .or_else(|| dump.and_then(|entry| entry["source"].as_str()))
                    .unwrap_or("auto");
                let plan = ready.and_then(|row| {
                    row["usage"]["identity"]["loginMethod"]
                        .as_str()
                        .or_else(|| row["usage"]["loginMethod"].as_str())
                });
                visible.push(json!({
                    "id":id,"name":provider["displayName"],"kind":"codexbar","status":status,
                    "enabled":provider["enabled"] == true,
                    "source":source,"plan":plan,"sourceModes":source_modes(provider),
                    "credential":codexbar_credential(provider, Some(credential_configured(dump))),
                    "envVars":provider["authentication"]["environmentVariables"].as_array().cloned().unwrap_or_default(),
                    "error":error,"usageError":usage.and_then(|row| row["error"].as_object().map(|_| short_error(&row["error"]))),"baseUrl":null,"modelsDev":models_dev,"windows":windows(ready),
                }));
            }
            Visibility::Catalog => catalog.push(json!({
                "id":id,"name":provider["displayName"],"kind":"codexbar",
                "credential":codexbar_credential(provider, None),"sourceModes":source_modes(provider),
            })),
            Visibility::Hidden => {}
        }
    }
    for (custom, configured) in inputs.custom {
        let base_url = custom.public_base_url();
        let error = base_url
            .is_none()
            .then_some("Remove this endpoint and add it again with a valid base URL.");
        visible.push(json!({
            "id":custom.id,"name":custom.name,"kind":"custom",
            "status":if error.is_some() { "error" } else { "custom" },"enabled":error.is_none(),
            "source":null,"plan":null,"sourceModes":[],
            "credential":{"apiKey":true,"cookie":false,"configured":configured},
            "envVars":[],"error":error,"usageError":null,"baseUrl":base_url,"modelsDev":custom.models_dev,"windows":[],
        }));
    }
    let mut extra: Vec<Value> = inputs
        .models_dev
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(id, provider)| provider["api"].is_string() && !mapped.contains(*id))
        .map(|(id, provider)| {
            json!({"id":format!("models.dev:{id}"),"name":provider["name"].as_str().unwrap_or(id),
                "kind":"models-dev","baseUrl":provider["api"],"modelsDev":id})
        })
        .collect();
    extra.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    catalog.extend(extra);
    (visible, catalog)
}
