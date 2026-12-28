//! Applying one validated setting change.
use super::*;

impl<H: Hypr> Input<H> {
    pub(crate) fn apply(&mut self, id: &str, input: &str) -> Result<(), String> {
        let value: Value = serde_json::from_str(input).map_err(|_| invalid("Expected JSON"))?;
        if id == RECORD {
            return self.record(&value);
        }
        if id == LIST {
            return Err(invalid("The shortcut list is read-only"));
        }
        let (mut next, owned) = self.current()?;
        match id {
            ADD | REMOVE | DISABLE if !self.group.shortcuts => {
                return Err(invalid("Unknown setting"));
            }
            RULE_SET if self.group.rules => {
                let (rule, previous) = validate_rule(&value)?;
                let edited = previous.as_deref().unwrap_or(&rule.workspace);
                if edited != rule.workspace
                    && next.rules.iter().any(|r| r.workspace == rule.workspace)
                {
                    return Err(invalid(format!(
                        "Workspace {} already has a rule",
                        rule.workspace
                    )));
                }
                let at = next.rules.iter().position(|r| r.workspace == edited);
                next.rules.retain(|r| r.workspace != edited);
                // A display starts with one workspace, so the newest choice wins.
                if rule.default {
                    for other in next.rules.iter_mut().filter(|r| r.monitor == rule.monitor) {
                        other.default = false;
                    }
                }
                next.rules.insert(at.unwrap_or(next.rules.len()), rule);
            }
            WINDOW_RULE_SET if self.group.rules => {
                let (rule, previous) = window::request::<WindowRule>(
                    &value,
                    "class, title, the rule's effects and previous",
                )?;
                let rule = rule.validate(selector)?;
                let edited = match &previous {
                    Some(p) => (
                        p["class"].as_str().unwrap_or_default().to_owned(),
                        p["title"].as_str().unwrap_or_default().to_owned(),
                    ),
                    None => (rule.class.clone(), rule.title.clone()),
                };
                let is_edited = |r: &WindowRule| r.key() == (edited.0.as_str(), edited.1.as_str());
                if !is_edited(&rule) && next.window_rules.iter().any(|r| r.key() == rule.key()) {
                    return Err(invalid("A rule for that app and title already exists"));
                }
                // Hyprland checks every field; the probe is off and gone after the reload.
                self.hypr.eval(&window::probe_line(&rule))?;
                let at = next.window_rules.iter().position(is_edited);
                next.window_rules.retain(|r| !is_edited(r));
                next.window_rules
                    .insert(at.unwrap_or(next.window_rules.len()), rule);
            }
            WINDOW_RULE_REMOVE if self.group.rules => {
                let key = (
                    value["class"].as_str().unwrap_or_default(),
                    value["title"].as_str().unwrap_or_default(),
                );
                let before = next.window_rules.len();
                next.window_rules.retain(|r| r.key() != key);
                if before == next.window_rules.len() {
                    return Err(invalid("Settings has no rule for that app and title"));
                }
            }
            ENV_SET if self.group.rules => {
                let (var, previous) =
                    window::request::<EnvVar>(&value, "name, value and previous")?;
                let var = var.validate()?;
                let edited = previous
                    .as_ref()
                    .and_then(Value::as_str)
                    .unwrap_or(&var.name)
                    .to_owned();
                if edited != var.name && next.env.iter().any(|v| v.name == var.name) {
                    return Err(invalid(format!("{} is already set", var.name)));
                }
                let at = next.env.iter().position(|v| v.name == edited);
                next.env.retain(|v| v.name != edited);
                next.env.insert(at.unwrap_or(next.env.len()), var);
            }
            ENV_REMOVE if self.group.rules => {
                let name = value["name"]
                    .as_str()
                    .ok_or_else(|| invalid("Expected {\"name\":...}"))?;
                let before = next.env.len();
                next.env.retain(|v| v.name != name);
                if before == next.env.len() {
                    return Err(invalid("Settings does not set that variable"));
                }
            }
            RULE_REMOVE if self.group.rules => {
                let workspace = value["workspace"]
                    .as_str()
                    .ok_or_else(|| invalid("Expected {\"workspace\":...}"))?;
                let before = next.rules.len();
                next.rules.retain(|r| r.workspace != workspace);
                if before == next.rules.len() {
                    return Err(invalid("Settings has no rule for that workspace"));
                }
            }
            ADD => {
                let (shortcut, replace) = self.validate_shortcut(&value)?;
                let previous = value["previous"].as_str().map(str::to_owned);
                let previous_release = value["previous_release"].as_bool();
                let keys_ctx = self.keys();
                next.shortcuts.retain(|s| {
                    !(Some(&s.keys) == previous.as_ref()
                        && previous_release.is_none_or(|r| r == s.release))
                });
                let conflicts = self.lookup(
                    &json!({"keys": shortcut.keys, "release": shortcut.release}).to_string(),
                )?["conflicts"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                let previous_press = previous.as_deref().and_then(|p| {
                    shortcuts::effective_press(
                        p,
                        previous_release.unwrap_or(false),
                        keys_ctx.as_ref(),
                    )
                });
                let foreign: Vec<_> = conflicts
                    .iter()
                    .filter(|c| {
                        let c_keys = c["keys"].as_str().unwrap_or_default();
                        let c_release = c["release"] == true;
                        let same_previous = previous_press.is_some()
                            && shortcuts::effective_press(c_keys, c_release, keys_ctx.as_ref())
                                == previous_press;
                        !same_previous && Some(c_keys) != previous.as_deref()
                    })
                    .collect();
                if !foreign.is_empty() {
                    if !replace {
                        return Err(format!(
                            "Conflict:{} is already used. Replace it to continue.",
                            shortcut.keys
                        ));
                    }
                    for conflict in foreign {
                        let keys = conflict["keys"].as_str().unwrap_or_default().to_owned();
                        let conflict_press = shortcuts::effective_press(
                            &keys,
                            conflict["release"] == true,
                            keys_ctx.as_ref(),
                        );
                        next.shortcuts.retain(|s| {
                            s.keys != keys
                                && shortcuts::effective_press(&s.keys, s.release, keys_ctx.as_ref())
                                    != conflict_press
                        });
                        if conflict["custom"] != true && !next.disabled.contains(&keys) {
                            next.disabled.push(keys);
                        }
                    }
                }
                next.shortcuts.push(shortcut);
            }
            REMOVE => {
                let keys = value["keys"]
                    .as_str()
                    .ok_or_else(|| invalid("Expected {\"keys\":...}"))?;
                let release = value["release"].as_bool();
                let before = next.shortcuts.len();
                next.shortcuts
                    .retain(|s| !(s.keys == keys && release.is_none_or(|r| r == s.release)));
                if before == next.shortcuts.len() {
                    return Err(invalid("No custom shortcut uses that combination"));
                }
            }
            DISABLE => {
                let keys = value["keys"]
                    .as_str()
                    .ok_or_else(|| invalid("Expected keys"))?;
                let disabled = value["disabled"]
                    .as_bool()
                    .ok_or_else(|| invalid("Expected disabled"))?;
                let (mask, key) =
                    keys::parse_combo(keys).ok_or_else(|| invalid("Unknown key combination"))?;
                let keys = keys::combo(mask, &key);
                if disabled {
                    if !next.disabled.contains(&keys) {
                        next.disabled.push(keys);
                    }
                } else if next.disabled.contains(&keys) {
                    next.disabled.retain(|k| *k != keys);
                } else {
                    return Err(invalid("That combination is not turned off"));
                }
            }
            _ => {
                let opt = self
                    .group
                    .option(id)
                    .ok_or_else(|| invalid("Unknown setting"))?;
                let validated = opt.validate(&value)?;
                if id == TOUCH_OUTPUT {
                    self.validate_touch_target(&validated)?;
                }
                if id == "sound.compositor-bell"
                    && let Some(path) = validated.as_str()
                    && !matches!(path, "default" | "none")
                    && !PathBuf::from(path).is_file()
                {
                    return Err(invalid(format!("{path} does not exist")));
                }
                next.options.insert(id.into(), validated);
            }
        }
        self.write(next, owned)
    }
}
