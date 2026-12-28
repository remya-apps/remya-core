//! The Settings-owned `remya-settings/<group>.lua` files and their one-line `require`
//! blocks in `hyprland.lua`. Only the exact shapes rendered here are accepted, so a
//! file that has been edited into something else is never overwritten.
use crate::window::{self, EnvVar, WindowRule};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

mod options;
pub use options::{DESKTOP_OPTIONS, INPUT_OPTIONS, Kind, Opt};
use options::{bell_path, gap, gap_lua, hex, hex_alpha, pair, touch_output};

/// One Settings-owned Lua file and the options it may contain.
pub struct Group {
    /// File stem, `require` module and service feature name.
    pub name: &'static str,
    pub options: &'static [Opt],
    /// Whether the file also holds `hl.bind`/`hl.unbind` shortcuts.
    pub shortcuts: bool,
    /// Whether the file also holds workspace rules, window rules and environment variables.
    pub rules: bool,
    pub header: &'static str,
}

pub const INPUT: Group = Group {
    name: "input",
    options: INPUT_OPTIONS,
    shortcuts: true,
    rules: false,
    header: "-- Managed by Remy'a Settings. Change Mouse, Touchpad, Keyboard shortcuts and keyboard layouts in Settings.",
};

pub const DESKTOP: Group = Group {
    name: "desktop",
    options: DESKTOP_OPTIONS,
    shortcuts: false,
    rules: true,
    header: "-- Managed by Remy'a Settings. Change Background, Cursor, Window appearance, Animations, Multitasking, Graphics, Workspaces, Window rules, Environment variables and Power & battery in Settings.",
};

impl Group {
    pub fn option(&self, id: &str) -> Option<&'static Opt> {
        self.options.iter().find(|o| o.id == id)
    }

    fn begin(&self) -> String {
        format!("-- BEGIN Remy'a Settings {}", self.name)
    }

    fn end(&self) -> String {
        format!("-- END Remy'a Settings {}", self.name)
    }

    pub fn block(&self) -> String {
        format!(
            "{}\nrequire(\"remya-settings.{}\")\n{}\n",
            self.begin(),
            self.name,
            self.end()
        )
    }
}

pub fn option(id: &str) -> Option<&'static Opt> {
    INPUT.option(id).or_else(|| DESKTOP.option(id))
}

/// The fixed actions a custom shortcut may run; nothing else reaches the Lua file.
pub const ACTIONS: &[(&str, &str)] = &[
    ("close", "hl.dsp.window.close()"),
    ("float", "hl.dsp.window.float({ action = \"toggle\" })"),
    (
        "fullscreen",
        "hl.dsp.window.fullscreen({ mode = \"fullscreen\", action = \"toggle\" })",
    ),
    (
        "maximize",
        "hl.dsp.window.fullscreen({ mode = \"maximized\", action = \"toggle\" })",
    ),
    ("pin", "hl.dsp.window.pin()"),
    ("scratchpad", "hl.dsp.workspace.toggle_special(\"special\")"),
    ("group", "hl.dsp.group.toggle()"),
    ("group-next", "hl.dsp.group.next()"),
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shortcut {
    pub keys: String,
    pub action: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub release: bool,
}

/// One `hl.workspace_rule`: the subset of `HL.WorkspaceRuleSpec` Settings edits.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceRule {
    /// A number, `name:<text>` or `special:<text>`.
    pub workspace: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub monitor: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub default: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub persistent: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub default_name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    pub options: BTreeMap<String, Value>,
    pub disabled: Vec<String>,
    pub shortcuts: Vec<Shortcut>,
    pub rules: Vec<WorkspaceRule>,
    pub env: Vec<EnvVar>,
    pub window_rules: Vec<WindowRule>,
}

pub fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Text Settings is willing to place inside a Lua string.
pub fn plain(text: &str, limit: usize) -> bool {
    text.len() <= limit && !text.chars().any(char::is_control)
}

pub fn literal(value: &Value) -> String {
    match value {
        Value::String(s) => quote(s),
        other => other.to_string(),
    }
}

pub fn option_line(opt: &Opt, value: &Value) -> String {
    if opt.kind == Kind::Layouts {
        let text = crate::xkb::join(value)
            .map(|(layouts, variants)| {
                format!(
                    "{{ kb_layout = {}, kb_variant = {} }}",
                    quote(&layouts),
                    quote(&variants)
                )
            })
            .unwrap_or_else(|| "null".into());
        return format!("hl.config({{ input = {text} }})");
    }
    let path = opt.path();
    let mut text = match (opt.kind, value) {
        // `parse` finds the value by rendering `null` in its place, so keep that spelling.
        (Kind::Color, Value::String(c)) => quote(&format!("rgba({}ff)", c.trim_start_matches('#'))),
        (Kind::Color, _) => quote("rgba(nullff)"),
        (Kind::Gap(_), value) => gap(value).map(gap_lua).unwrap_or_else(|| "null".into()),
        (Kind::Rgba, Value::String(c)) => quote(&format!("rgba({})", c.trim_start_matches('#'))),
        (Kind::Rgba, _) => quote("rgba(null)"),
        (Kind::Vec2(..), value) => pair(value)
            .map(|[x, y]| format!("{{ {x}, {y} }}"))
            .unwrap_or_else(|| "null".into()),
        _ => literal(value),
    };
    for key in path.iter().rev() {
        text = format!("{{ {key} = {text} }}");
    }
    format!("hl.config({text})")
}

pub fn action_code(shortcut: &Shortcut) -> Option<String> {
    if shortcut.action == "command" {
        return Some(format!("hl.dsp.exec_cmd({})", quote(&shortcut.command)));
    }
    ACTIONS
        .iter()
        .find(|(name, _)| *name == shortcut.action)
        .map(|(_, code)| (*code).to_owned())
}

pub fn bind_line(shortcut: &Shortcut) -> String {
    let action = action_code(shortcut).unwrap_or_default();
    let mut options = Vec::new();
    if shortcut.release {
        options.push("release = true".into());
    }
    if !shortcut.description.is_empty() {
        options.push(format!("description = {}", quote(&shortcut.description)));
    }
    if options.is_empty() {
        format!("hl.bind({}, {action})", quote(&shortcut.keys))
    } else {
        format!(
            "hl.bind({}, {action}, {{ {} }})",
            quote(&shortcut.keys),
            options.join(", ")
        )
    }
}

pub fn render(group: &Group, file: &File) -> String {
    let mut text = format!("{}\n", group.header);
    for opt in group.options {
        if let Some(value) = file.options.get(opt.id) {
            text += &option_line(opt, value);
            text.push('\n');
        }
    }
    // Unbinds come first so a custom shortcut may take over a turned-off combination.
    for keys in &file.disabled {
        text += &format!("hl.unbind({})\n", quote(keys));
    }
    for shortcut in &file.shortcuts {
        text += &bind_line(shortcut);
        text.push('\n');
    }
    for rule in &file.rules {
        text += &rule_line(rule);
        text.push('\n');
    }
    for var in &file.env {
        text += &window::env_line(var);
        text.push('\n');
    }
    for rule in &file.window_rules {
        text += &window::rule_line(rule);
        text.push('\n');
    }
    text
}

pub fn rule_line(rule: &WorkspaceRule) -> String {
    let mut fields = vec![format!("workspace = {}", quote(&rule.workspace))];
    if !rule.monitor.is_empty() {
        fields.push(format!("monitor = {}", quote(&rule.monitor)));
    }
    if rule.default {
        fields.push("default = true".into());
    }
    if rule.persistent {
        fields.push("persistent = true".into());
    }
    if !rule.default_name.is_empty() {
        fields.push(format!("default_name = {}", quote(&rule.default_name)));
    }
    format!("hl.workspace_rule({{ {} }})", fields.join(", "))
}

/// Reads a line in exactly the shape `rule_line` renders.
fn workspace_rule(line: &str) -> Option<WorkspaceRule> {
    let rest = line.strip_prefix("hl.workspace_rule({ workspace = ")?;
    let (workspace, mut rest) = string(rest)?;
    let mut rule = WorkspaceRule {
        workspace,
        ..WorkspaceRule::default()
    };
    if let Some(field) = rest.strip_prefix(", monitor = ") {
        (rule.monitor, rest) = string(field)?;
    }
    if let Some(field) = rest.strip_prefix(", default = true") {
        (rule.default, rest) = (true, field);
    }
    if let Some(field) = rest.strip_prefix(", persistent = true") {
        (rule.persistent, rest) = (true, field);
    }
    if let Some(field) = rest.strip_prefix(", default_name = ") {
        (rule.default_name, rest) = string(field)?;
    }
    (rest == " })").then_some(rule)
}

/// Reads one double-quoted Lua string at the start of `text`.
pub(crate) fn string(text: &str) -> Option<(String, &str)> {
    let mut chars = text.strip_prefix('"')?.char_indices();
    let mut out = String::new();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Some((out, &text[at + 2..])),
            '\\' => match chars.next()?.1 {
                c @ ('\\' | '"') => out.push(c),
                _ => return None,
            },
            c if c.is_control() => return None,
            c => out.push(c),
        }
    }
    None
}

fn value(text: &str, kind: Kind) -> Option<Value> {
    match kind {
        Kind::Bool => text.parse::<bool>().ok().map(Value::from),
        Kind::Int(..) => text.parse::<i64>().ok().map(Value::from),
        Kind::Float(..) => text.parse::<f64>().ok().map(Value::from),
        Kind::Text(_) | Kind::XkbOptions => string(text)
            .filter(|(_, rest)| rest.is_empty())
            .map(|(s, _)| s.into()),
        Kind::TouchOutput => string(text)
            .filter(|(s, rest)| rest.is_empty() && touch_output(s))
            .map(|(s, _)| s.into()),
        Kind::FontFamily => string(text)
            .filter(|(s, rest)| {
                rest.is_empty() && !s.trim().is_empty() && plain(s, 128) && s == s.trim()
            })
            .map(|(s, _)| s.into()),
        Kind::BellSound => string(text)
            .filter(|(s, rest)| {
                rest.is_empty()
                    && (matches!(s.as_str(), "" | "none" | "default")
                        || (bell_path(s) && s == s.trim()))
            })
            .map(|(s, _)| s.into()),
        Kind::Layouts => {
            let (layouts, rest) = string(text.strip_prefix("{ kb_layout = ")?)?;
            let (variants, rest) = string(rest.strip_prefix(", kb_variant = ")?)?;
            (rest == " }")
                .then(|| crate::xkb::layouts_json(&crate::xkb::split(&layouts, &variants)))
        }
        Kind::Color => hex(&format!("#{text}")).map(Value::from),
        Kind::Rgba => (text.len() == 8)
            .then(|| hex_alpha(&format!("#{text}")))
            .flatten()
            .map(Value::from),
        Kind::Vec2(..) => {
            let (x, y) = text
                .strip_prefix("{ ")?
                .strip_suffix(" }")?
                .split_once(", ")?;
            Some(json!([x.parse::<i64>().ok()?, y.parse::<i64>().ok()?]))
        }
        Kind::Gap(_) => {
            if let Ok(all) = text.parse::<i64>() {
                return Some(json!(all));
            }
            let mut sides = vec![];
            let mut rest = text.strip_prefix("{ ")?.strip_suffix(" }")?;
            for (index, side) in ["top", "right", "bottom", "left"].iter().enumerate() {
                let field = rest.strip_prefix(&format!("{side} = "))?;
                let end = field.find(", ").unwrap_or(field.len());
                sides.push(field[..end].parse::<i64>().ok()?);
                rest = if index < 3 {
                    field.get(end + 2..)?
                } else {
                    &field[end..]
                };
            }
            rest.is_empty().then(|| json!(sides))
        }
    }
}

fn bind(line: &str) -> Option<Shortcut> {
    let (keys, rest) = string(line.strip_prefix("hl.bind(")?)?;
    let rest = rest.strip_prefix(", ")?;
    let mut shortcut = Shortcut {
        keys,
        ..Shortcut::default()
    };
    let rest = if let Some(command) = rest.strip_prefix("hl.dsp.exec_cmd(") {
        let (command, rest) = string(command)?;
        shortcut.action = "command".into();
        shortcut.command = command;
        rest.strip_prefix(')')?
    } else {
        let (name, code) = ACTIONS.iter().find(|(_, code)| rest.starts_with(code))?;
        shortcut.action = (*name).into();
        &rest[code.len()..]
    };
    if let Some(mut options) = rest.strip_prefix(", { ") {
        if let Some(after) = options.strip_prefix("release = true") {
            shortcut.release = true;
            if after == " })" {
                return Some(shortcut);
            }
            options = after.strip_prefix(", ")?;
        }
        let described = options.strip_prefix("description = ")?;
        let (description, rest) = string(described)?;
        (rest == " })").then_some(())?;
        shortcut.description = description;
    } else {
        (rest == ")").then_some(())?;
    }
    Some(shortcut)
}

pub fn parse(group: &Group, text: &str) -> Result<File, String> {
    let mut file = File::default();
    let name = group.name;
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        let refuse = || format!("Settings cannot safely edit {name}.lua line {}", number + 1);
        if line.is_empty() || line.starts_with("--") {
            continue;
        }
        if !group.shortcuts && (line.starts_with("hl.unbind(") || line.starts_with("hl.bind(")) {
            return Err(refuse());
        }
        if let Some(keys) = line.strip_prefix("hl.unbind(") {
            match string(keys) {
                Some((keys, ")")) => file.disabled.push(keys),
                _ => return Err(refuse()),
            }
            continue;
        }
        if line.starts_with("hl.bind(") {
            file.shortcuts.push(bind(line).ok_or_else(refuse)?);
            continue;
        }
        if line.starts_with("hl.workspace_rule(") {
            if !group.rules {
                return Err(refuse());
            }
            file.rules.push(workspace_rule(line).ok_or_else(refuse)?);
            continue;
        }
        if line.starts_with("hl.env(") || line.starts_with("hl.window_rule(") {
            if !group.rules {
                return Err(refuse());
            }
            match (window::parse_env(line), window::parse_rule(line)) {
                (Some(var), _) => file.env.push(var),
                (_, Some(rule)) => file.window_rules.push(rule),
                _ => return Err(refuse()),
            }
            continue;
        }
        let parsed = group.options.iter().find_map(|opt| {
            let empty = option_line(opt, &Value::Null);
            let (prefix, suffix) = empty.split_once("null")?;
            let inner = line.strip_prefix(prefix)?.strip_suffix(suffix)?;
            Some((opt, value(inner, opt.kind)?))
        });
        let (opt, value) = parsed.ok_or_else(refuse)?;
        file.options.insert(opt.id.into(), value);
    }
    if render(group, &file) != format!("{}\n{}", group.header, strip_header(text)) {
        return Err(format!(
            "Settings cannot safely edit {name}.lua: it was changed outside Settings"
        ));
    }
    Ok(file)
}

fn strip_header(text: &str) -> String {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.trim().starts_with("--"))
        .map(|l| format!("{}\n", l.trim()))
        .collect()
}

/// Appends the `require` block, or confirms the existing one is intact.
pub fn with_block(group: &Group, main: &str) -> Result<Option<String>, String> {
    let (begin, end, block) = (group.begin(), group.end(), group.block());
    match (main.find(&begin), main.find(&end)) {
        (None, None) => {
            let separator = if main.is_empty() || main.ends_with('\n') {
                ""
            } else {
                "\n"
            };
            Ok(Some(format!("{main}{separator}{block}")))
        }
        (Some(start), Some(stop)) if main[start..stop + end.len()] == block[..block.len() - 1] => {
            Ok(None)
        }
        _ => Err(format!(
            "The Remy'a Settings {} block in hyprland.lua was edited",
            group.name
        )),
    }
}

#[cfg(test)]
mod tests;
