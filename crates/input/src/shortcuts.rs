//! Keyboard shortcuts: live binds, validation, collision lookup and key recording.
use super::*;

/// `hyprctl binds` reports either a key name or, for `code:` binds, a keycode.
fn bind_key(bind: &Value) -> Option<String> {
    match (bind["key"].as_str(), bind["keycode"].as_u64()) {
        (Some(key), _) if !key.is_empty() => Some(key.to_owned()),
        (_, Some(code)) if code > 0 => Some(format!("code:{code}")),
        _ => None,
    }
}

/// A stored combination with what the keycaps show.
pub(crate) fn caps(text: &str, keys: Option<&Keys>) -> Value {
    let (mask, key) = keys::parse_combo(text).unwrap_or_default();
    json!({"keys": text, "modifiers": keys::modifier_names(mask), "label": keys::label(&key, keys)})
}

/// Plain-language names for the dispatchers `hyprctl binds` reports.
fn action_label(dispatcher: &str) -> String {
    let name = dispatcher
        .strip_prefix("HL.Dispatcher(")
        .and_then(|d| d.strip_suffix(')'))
        .unwrap_or(dispatcher);
    match name {
        "exec_cmd" | "exec" => "Run a command",
        "global" => "Desktop shell action",
        "focus" => "Move focus",
        "move" => "Move window",
        "toggle_special" => "Show or hide a special workspace",
        "drag" => "Drag window",
        "resize" => "Resize window",
        "close" => "Close window",
        "float" => "Float or tile window",
        "fullscreen" | "fullscreen_state" => "Fullscreen",
        "layout" => "Layout action",
        "pin" => "Pin window",
        "toggle" => "Group or ungroup windows",
        "next" | "prev" | "active" => "Switch tab in group",
        "submap" => "Switch shortcut mode",
        _ if name.starts_with("function:") => "Script",
        other => other,
    }
    .to_owned()
}

/// What a bind triggers on in live Hyprland state, including `release`.
/// A release bind on `Super_L`/`Super_R` reports `SUPER` in Hyprland's modmask.
pub(crate) fn effective_press(
    text: &str,
    release: bool,
    keys: Option<&Keys>,
) -> Option<(u32, keys::KeyId, bool)> {
    let (mut mask, key) = keys::parse_combo(text)?;
    if release
        && mask == 0
        && keys::parse_sym(&key).is_some_and(|sym| {
            matches!(
                xkbcommon::xkb::keysym_get_name(sym).as_str(),
                "Super_L" | "Super_R"
            )
        })
    {
        mask |= 64;
    }
    Some((mask, keys::key_id(&key, keys), release))
}

impl<H: Hypr> Input<H> {
    pub(crate) fn keys(&self) -> Option<Keys> {
        Keys::new(&self.observed.layout).ok()
    }

    /// Live shortcuts grouped by submap, combination and trigger mode, in configuration order.
    pub(crate) fn shortcuts(&self, keys: Option<&Keys>) -> Vec<Value> {
        let custom = self
            .saved
            .as_ref()
            .map(|s| s.shortcuts.clone())
            .unwrap_or_default();
        let mut groups: Vec<(String, String, bool, Value)> = Vec::new();
        for bind in &self.observed.binds {
            let mask = bind["modmask"].as_u64().unwrap_or(0) as u32;
            let Some(key) = bind_key(bind) else { continue };
            let combo = keys::combo(mask, &key);
            let submap = bind["submap"].as_str().unwrap_or_default().to_owned();
            let release = bind["release"] == true;
            if submap == RECORD_SUBMAP {
                continue;
            }
            let description = bind["description"].as_str().unwrap_or_default();
            let action = action_label(bind["dispatcher"].as_str().unwrap_or_default());
            if let Some((_, _, _, entry)) = groups
                .iter_mut()
                .find(|(s, c, r, _)| *s == submap && *c == combo && *r == release)
            {
                if entry["description"] == "" && !description.is_empty() {
                    entry["description"] = json!(description);
                }
                if !entry["actions"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(action))
                {
                    entry["actions"].as_array_mut().unwrap().push(json!(action));
                }
                continue;
            }
            let bind_press = effective_press(&combo, release, keys);
            groups.push((
                submap.clone(),
                combo.clone(),
                release,
                json!({
                    "keys": combo,
                    "modifiers": keys::modifier_names(mask),
                    "key": key,
                    "label": keys::label(&key, keys),
                    "code": keys::key_code(&key, keys),
                    "submap": submap,
                    "description": description,
                    "actions": [action],
                    "locked": bind["locked"] == true,
                    "release": release,
                    "mouse": bind["mouse"] == true || key.starts_with("mouse"),
                    "custom": custom.iter().any(|s| effective_press(&s.keys, s.release, keys) == bind_press),
                }),
            ));
        }
        groups.into_iter().map(|(_, _, _, entry)| entry).collect()
    }

    /// True when every saved shortcut is live and every turned-off combination is gone.
    pub(crate) fn binds_match(&self, saved: &Saved, binds: &[Value]) -> bool {
        let keys = self.keys();
        let live: Vec<_> = binds
            .iter()
            .filter(|b| b["submap"] == "")
            .filter_map(|b| {
                effective_press(
                    &keys::combo(b["modmask"].as_u64()? as u32, &bind_key(b)?),
                    b["release"] == true,
                    keys.as_ref(),
                )
            })
            .collect();
        let present = |s: &Shortcut| {
            effective_press(&s.keys, s.release, keys.as_ref()).is_some_and(|p| live.contains(&p))
        };
        let custom = |text: &str| {
            let wanted = keys::press(text, keys.as_ref());
            saved.shortcuts.iter().any(|s| {
                effective_press(&s.keys, s.release, keys.as_ref()).map(|(m, id, _)| (m, id))
                    == wanted
            })
        };
        let live_has = |text: &str| {
            let wanted = keys::press(text, keys.as_ref());
            live.iter()
                .any(|(m, id, _)| Some((*m, id.clone())) == wanted)
        };
        saved.shortcuts.iter().all(present)
            && saved.disabled.iter().all(|k| custom(k) || !live_has(k))
    }

    pub(crate) fn validate_shortcut(&self, request: &Value) -> Result<(Shortcut, bool), String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Request {
            keys: String,
            action: String,
            #[serde(default)]
            command: String,
            #[serde(default)]
            description: String,
            #[serde(default)]
            release: bool,
            #[serde(default)]
            replace: bool,
            /// The combination of the shortcut being edited; read by `apply`.
            #[serde(default)]
            #[allow(dead_code)]
            previous: Option<String>,
            #[serde(default)]
            #[allow(dead_code)]
            previous_release: Option<bool>,
        }
        let r: Request = serde_json::from_value(request.clone())
            .map_err(|_| invalid("Expected keys, action, command, description and replace"))?;
        let keys = self.canonical(&r.keys, r.release)?;
        if r.action == "command" {
            if r.command.trim().is_empty() || !config::plain(&r.command, 4096) {
                return Err(invalid("Enter a command on one line"));
            }
        } else if !config::ACTIONS.iter().any(|(name, _)| *name == r.action)
            || !r.command.is_empty()
        {
            return Err(invalid("Unknown shortcut action"));
        }
        if !config::plain(&r.description, 200) {
            return Err(invalid("Use a one-line description"));
        }
        Ok((
            Shortcut {
                keys,
                action: r.action,
                command: r.command.trim().to_owned(),
                description: r.description.trim().to_owned(),
                release: r.release,
            },
            r.replace,
        ))
    }

    /// Canonical spelling for a new shortcut: named keysyms rather than keycodes.
    fn canonical(&self, text: &str, release: bool) -> Result<String, String> {
        let (mask, key) =
            keys::parse_combo(text).ok_or_else(|| invalid("Unknown key combination"))?;
        let keys = self.keys();
        let key = match key
            .strip_prefix("code:")
            .and_then(|c| c.parse::<u32>().ok())
        {
            Some(code) => keys
                .as_ref()
                .and_then(|k| k.sym(code))
                .map(xkbcommon::xkb::keysym_get_name)
                .unwrap_or(key),
            None if keys::parse_sym(&key).is_some() => {
                xkbcommon::xkb::keysym_get_name(keys::parse_sym(&key).unwrap())
            }
            None => return Err(invalid("Unknown key")),
        };
        if xkbcommon::xkb::keysym_from_name(&key, 0).is_modifier_key() {
            if release && matches!(key.as_str(), "Super_L" | "Super_R") && (mask == 0 || mask == 64)
            {
                return Ok(key);
            }
            return Err(invalid(
                "Finish the combination with a key that is not a modifier",
            ));
        }
        if mask & (64 | 4 | 8) == 0 && !keys::standalone(&key) {
            return Err(invalid("Add Super, Ctrl or Alt so typing is not affected"));
        }
        Ok(keys::combo(mask, &key))
    }

    /// Live shortcuts that a new combination would collide with.
    pub fn lookup(&mut self, request: &str) -> Result<Value, String> {
        let _ = self.refresh();
        let parsed = serde_json::from_str::<Value>(request)
            .ok()
            .filter(|v| v["keys"].is_string())
            .ok_or_else(|| invalid("Expected {\"keys\":\"SUPER + code:24\"}"))?;
        let keys_text = parsed["keys"].as_str().unwrap().to_owned();
        let release = parsed["release"].as_bool().unwrap_or(false);
        let canonical = self.canonical(&keys_text, release)?;
        let (mask, key) = keys::parse_combo(&canonical).unwrap();
        let keys = self.keys();
        let wanted = effective_press(&canonical, release, keys.as_ref());
        let conflicts: Vec<Value> = self
            .shortcuts(keys.as_ref())
            .into_iter()
            .filter(|s| {
                s["submap"] == ""
                    && effective_press(
                        s["keys"].as_str().unwrap_or_default(),
                        s["release"] == true,
                        keys.as_ref(),
                    ) == wanted
            })
            .collect();
        Ok(json!({
            "keys": canonical,
            "modifiers": keys::modifier_names(mask),
            "label": keys::label(&key, keys.as_ref()),
            "release": release,
            "conflicts": conflicts,
        }))
    }

    /// Suspends compositor shortcuts in an empty submap so the recorder sees every key.
    /// Escape, a reload or `stop` leaves it; the service also stops it when the GUI exits.
    pub(crate) fn record(&mut self, value: &Value) -> Result<(), String> {
        match value.as_bool() {
            Some(true) => {
                self.hypr.eval(&format!(
                    "hl.define_submap(\"{RECORD_SUBMAP}\", function() hl.bind(\"Escape\", hl.dsp.submap(\"reset\"), {{ non_consuming = true }}) end)"
                ))?;
                self.hypr
                    .eval(&format!("hl.dispatch(hl.dsp.submap(\"{RECORD_SUBMAP}\"))"))?;
                self.recording = true;
                Ok(())
            }
            Some(false) => self.stop_recording(),
            None => Err(invalid("Use true or false")),
        }
    }

    pub fn stop_recording(&mut self) -> Result<(), String> {
        self.recording = false;
        let current = self.hypr.json("submap")?;
        if current == RECORD_SUBMAP {
            self.hypr.eval("hl.dispatch(hl.dsp.submap(\"reset\"))")?;
        }
        Ok(())
    }

    pub fn is_recording(&self) -> bool {
        self.recording
    }
}
