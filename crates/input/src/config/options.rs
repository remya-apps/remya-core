//! Every Settings-owned Hyprland option, its value kind and how values are checked.
use super::plain;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Bool,
    Int(i64, i64),
    Float(f64, f64),
    /// Writable strings. Reads may also report Hyprland's empty default.
    Text(&'static [&'static str]),
    /// Touchscreen target: compositor default, focused display, or a connector.
    TouchOutput,
    /// A one-line font family name such as `"Sans"` or `"Noto Sans"`.
    FontFamily,
    /// `"default"`, `"none"`, or an absolute `.wav`/`.ogg`/`.oga` file path.
    BellSound,
    /// `#rrggbb`, written as an opaque Hyprland `rgba(rrggbbff)` string.
    Color,
    /// A CSS-style gap: one number for every side, or `[top, right, bottom, left]`.
    Gap(i64),
    /// `#rrggbbaa`, written as a Hyprland `rgba(rrggbbaa)` string.
    Rgba,
    /// `[x, y]` whole numbers, each within the range.
    Vec2(i64, i64),
    /// `[{"layout", "variant"}]` from xkeyboard-config, written together as
    /// `kb_layout` and `kb_variant` so no mismatched pair is ever compiled.
    Layouts,
    /// Comma-separated xkeyboard-config options.
    XkbOptions,
}

pub struct Opt {
    pub id: &'static str,
    /// The `hyprctl getoption` / `descriptions` name.
    pub name: &'static str,
    pub kind: Kind,
}

impl Opt {
    /// Lua tables use underscores where some legacy option names use hyphens, and
    /// nest `col.active_border` as `col = { active_border = ... }`.
    pub fn path(&self) -> Vec<String> {
        self.name
            .split([':', '.'])
            .map(|p| p.replace('-', "_"))
            .collect()
    }

    pub fn validate(&self, value: &Value) -> Result<Value, String> {
        let invalid = |m: String| Err(format!("InvalidArgument:{m}"));
        match self.kind {
            Kind::Bool => match value.as_bool() {
                Some(b) => Ok(json!(b)),
                None => invalid("Use true or false".into()),
            },
            Kind::Int(min, max) => match value.as_i64().filter(|v| (min..=max).contains(v)) {
                Some(v) => Ok(json!(v)),
                None => invalid(format!("Use a whole number from {min} to {max}")),
            },
            Kind::Float(min, max) => match value.as_f64().filter(|v| (min..=max).contains(v)) {
                Some(v) => Ok(json!(round(v))),
                None => invalid(format!("Use a number from {min} to {max}")),
            },
            Kind::Text(allowed) => match value.as_str().filter(|v| allowed.contains(v)) {
                Some(v) => Ok(json!(v)),
                None => invalid(format!("Use one of {}", allowed.join(", "))),
            },
            Kind::TouchOutput => match value.as_str().filter(|v| touch_output(v)) {
                Some(v) => Ok(json!(v)),
                None => invalid("Choose a touchscreen display connector".into()),
            },
            Kind::FontFamily => match value
                .as_str()
                .map(str::trim)
                .filter(|v| !v.is_empty() && plain(v, 128))
            {
                Some(v) => Ok(json!(v)),
                None => invalid("Use a font family name such as Sans or Noto Sans".into()),
            },
            Kind::BellSound => match value.as_str().map(str::trim) {
                Some("" | "none") => Ok(json!("none")),
                Some("default") => Ok(json!("default")),
                Some(v) if bell_path(v) => Ok(json!(v)),
                _ => {
                    invalid("Use default, none, or an absolute .wav, .ogg or .oga file path".into())
                }
            },
            Kind::Color => match value.as_str().and_then(hex) {
                Some(v) => Ok(json!(v)),
                None => invalid("Use a color such as #1e1e2e".into()),
            },
            Kind::Gap(max) => {
                match gap(value).filter(|s| s.iter().all(|v| (0..=max).contains(v))) {
                    Some(sides) => Ok(gap_value(sides)),
                    None => invalid(format!(
                        "Use a whole number from 0 to {max}, or four of them for top, right, bottom and left"
                    )),
                }
            }
            Kind::Rgba => match value.as_str().and_then(hex_alpha) {
                Some(v) => Ok(json!(v)),
                None => invalid("Use a color such as #1e1e2eff".into()),
            },
            Kind::Vec2(min, max) => {
                match pair(value).filter(|p| p.iter().all(|v| (min..=max).contains(v))) {
                    Some(p) => Ok(json!(p)),
                    None => invalid(format!("Use two whole numbers from {min} to {max}")),
                }
            }
            Kind::Layouts => crate::xkb::Rules::load()?
                .layouts_value(value)
                .or_else(invalid),
            Kind::XkbOptions => crate::xkb::Rules::load()?
                .options_value(value)
                .or_else(invalid),
        }
    }

    /// Whether converting the reported value preserves the setting it denotes.
    pub(crate) fn exact_readback(&self, current: &Value) -> bool {
        let whole = |value: &Value| value.as_f64().is_some_and(|v| v.fract() == 0.0);
        match self.kind {
            Kind::Bool => current.is_boolean() || matches!(current.as_i64(), Some(0 | 1)),
            Kind::Int(..) => whole(current),
            Kind::Text(_)
            | Kind::TouchOutput
            | Kind::FontFamily
            | Kind::BellSound
            | Kind::XkbOptions => current.is_string(),
            Kind::Layouts => {
                let (Some(layouts), Some(variants)) = (current[0].as_str(), current[1].as_str())
                else {
                    return false;
                };
                variants
                    .split(',')
                    .skip(layouts.split(',').count())
                    .all(|variant| variant.trim().is_empty())
            }
            Kind::Color => current.as_str().is_some_and(|text| {
                text.get(..2)
                    .is_some_and(|alpha| alpha.eq_ignore_ascii_case("ff"))
            }),
            Kind::Rgba => current.as_str().is_some_and(|text| {
                let mut fields = text.split_whitespace();
                fields.next().is_some()
                    && fields.next().is_none_or(|angle| angle.ends_with("deg"))
                    && fields.next().is_none()
            }),
            Kind::Vec2(..) => current
                .as_array()
                .is_some_and(|items| items.iter().all(whole)),
            Kind::Gap(..) | Kind::Float(..) => true,
        }
    }

    pub(crate) fn accepts_readback(&self, value: &Value) -> bool {
        // Some writable enums have a separate empty compositor default.
        matches!(self.kind, Kind::Text(_)) && value.as_str() == Some("")
            || self.validate(value).is_ok()
    }

    /// Converts a `descriptions` reading to the value shape `validate` produces.
    pub fn observed(&self, current: &Value) -> Value {
        match self.kind {
            Kind::Bool => json!(current.as_bool().or(current.as_i64().map(|v| v != 0))),
            Kind::Int(..) => json!(current.as_i64().or(current.as_f64().map(|v| v as i64))),
            Kind::Float(..) => json!(current.as_f64().map(round)),
            Kind::Text(_)
            | Kind::TouchOutput
            | Kind::FontFamily
            | Kind::BellSound
            | Kind::XkbOptions => {
                json!(text(current))
            }
            // `read_options` reports layouts as `[kb_layout, kb_variant]`.
            Kind::Layouts => {
                crate::xkb::layouts_json(&crate::xkb::split(&text(&current[0]), &text(&current[1])))
            }
            // Hyprland reports colors as AARRGGBB; Settings only writes opaque ones.
            Kind::Color => json!(
                current
                    .as_str()
                    .filter(|c| c.len() == 8)
                    .and_then(|c| hex(&format!("#{}", &c[2..])))
            ),
            // `descriptions` reports CSS gaps as "top right bottom left".
            Kind::Gap(_) => {
                let sides: Option<Vec<i64>> = current
                    .as_str()
                    .map(|t| t.split_whitespace().map(|v| v.parse().ok()).collect())
                    .unwrap_or_else(|| current.as_i64().map(|v| vec![v]));
                match sides.as_deref() {
                    Some([all]) => json!(all),
                    Some(&[top, right, bottom, left]) => gap_value([top, right, bottom, left]),
                    _ => Value::Null,
                }
            }
            // Gradients are reported as "AARRGGBB[ AARRGGBB...] <angle>deg".
            // shortcut: a multi-color gradient reads as its first color; add a gradient kind if one is ever edited here.
            Kind::Rgba => json!(
                current
                    .as_str()
                    .and_then(|c| c.split_whitespace().next())
                    .filter(|c| c.len() == 8)
                    .and_then(|c| hex_alpha(&format!("#{}{}", &c[2..], &c[..2])))
            ),
            Kind::Vec2(..) => json!(current.as_array().and_then(|a| {
                let items: Vec<i64> = a
                    .iter()
                    .map(|v| v.as_f64().map(|f| f.round() as i64))
                    .collect::<Option<_>>()?;
                <[i64; 2]>::try_from(items).ok()
            })),
        }
    }
}

pub(super) fn touch_output(value: &str) -> bool {
    value == "[[Auto]]"
        || (value.len() <= 64
            && value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c)))
}

/// A `descriptions` string; Hyprland reports an empty one as `[[EMPTY]]`.
fn text(current: &Value) -> String {
    match current.as_str() {
        Some("[[EMPTY]]") | None => String::new(),
        Some(text) => text.to_owned(),
    }
}

/// `[x, y]` whole numbers, or None for any other shape.
pub(super) fn pair(value: &Value) -> Option<[i64; 2]> {
    let items: Vec<i64> = value
        .as_array()?
        .iter()
        .map(Value::as_i64)
        .collect::<Option<_>>()?;
    items.try_into().ok()
}

/// Lowercase `#rrggbbaa`; `#rrggbb` is taken as opaque.
pub(super) fn hex_alpha(text: &str) -> Option<String> {
    let digits = text.strip_prefix('#')?;
    let digits = match digits.len() {
        6 => format!("{digits}ff"),
        8 => digits.to_owned(),
        _ => return None,
    };
    digits
        .chars()
        .all(|c| c.is_ascii_hexdigit())
        .then(|| format!("#{}", digits.to_ascii_lowercase()))
}

/// The four sides of a gap value, or None for any other shape.
pub(super) fn gap(value: &Value) -> Option<[i64; 4]> {
    if let Some(all) = value.as_i64() {
        return Some([all; 4]);
    }
    let sides: Vec<i64> = value
        .as_array()?
        .iter()
        .map(Value::as_i64)
        .collect::<Option<_>>()?;
    sides.try_into().ok()
}

/// Equal sides collapse to one number, so a uniform gap compares equal however it is spelled.
fn gap_value(sides: [i64; 4]) -> Value {
    if sides.iter().all(|v| *v == sides[0]) {
        json!(sides[0])
    } else {
        json!(sides)
    }
}

pub(super) fn gap_lua(sides: [i64; 4]) -> String {
    let [top, right, bottom, left] = sides;
    if sides.iter().all(|v| *v == top) {
        top.to_string()
    } else {
        format!("{{ top = {top}, right = {right}, bottom = {bottom}, left = {left} }}")
    }
}

/// Lowercase `#rrggbb`, or None.
pub(super) fn hex(text: &str) -> Option<String> {
    let digits = text.strip_prefix('#')?;
    (digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| format!("#{}", digits.to_ascii_lowercase()))
}

pub(super) fn bell_path(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    text.starts_with('/')
        && plain(text, 1024)
        && (lower.ends_with(".wav") || lower.ends_with(".ogg") || lower.ends_with(".oga"))
}

/// Settings writes three decimals; finer readback differences are noise.
fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

macro_rules! opts {
    ($table:ident: $(($id:expr, $name:expr, $kind:expr)),* $(,)?) => {
        pub const $table: &[Opt] = &[$(Opt { id: $id, name: $name, kind: $kind }),*];
    };
}
opts![INPUT_OPTIONS:
    ("mouse.primary-button", "input:left_handed", Kind::Bool),
    (crate::TOUCH_OUTPUT, "input:touchdevice:output", Kind::TouchOutput),
    (
        "mouse.pointer-speed",
        "input:sensitivity",
        Kind::Float(-1.0, 1.0)
    ),
    (
        "mouse.acceleration",
        "input:accel_profile",
        Kind::Text(&["adaptive", "flat"])
    ),
    ("mouse.natural-scroll", "input:natural_scroll", Kind::Bool),
    (
        "mouse.scroll-speed",
        "input:scroll_factor",
        Kind::Float(0.0, 100.0)
    ),
    ("mouse.focus-follows", "input:follow_mouse", Kind::Int(0, 3)),
    (
        "mouse.middle-click-paste",
        "misc:middle_click_paste",
        Kind::Bool
    ),
    ("mouse.refocus", "input:mouse_refocus", Kind::Bool),
    (
        "mouse.monitor-focus",
        "misc:mouse_move_focuses_monitor",
        Kind::Bool
    ),
    (
        "mouse.discrete-scroll",
        "input:emulate_discrete_scroll",
        Kind::Int(0, 2)
    ),
    (
        "mouse.scroll-outside",
        "input:off_window_axis_events",
        Kind::Int(0, 3)
    ),
    (
        "touchpad.disable-while-typing",
        "input:touchpad:disable_while_typing",
        Kind::Bool
    ),
    (
        "touchpad.tap-to-click",
        "input:touchpad:tap-to-click",
        Kind::Bool
    ),
    (
        "touchpad.tap-buttons",
        "input:touchpad:tap_button_map",
        Kind::Text(&["lrm", "lmr"])
    ),
    (
        "touchpad.tap-and-drag",
        "input:touchpad:tap-and-drag",
        Kind::Bool
    ),
    (
        "touchpad.drag-lock",
        "input:touchpad:drag_lock",
        Kind::Int(0, 2)
    ),
    (
        "touchpad.click-method",
        "input:touchpad:clickfinger_behavior",
        Kind::Bool
    ),
    (
        "touchpad.natural-scroll",
        "input:touchpad:natural_scroll",
        Kind::Bool
    ),
    (
        "touchpad.scroll-speed",
        "input:touchpad:scroll_factor",
        Kind::Float(0.0, 100.0)
    ),
    (
        "touchpad.three-finger-drag",
        "input:touchpad:drag_3fg",
        Kind::Int(0, 2)
    ),
    (
        "touchpad.middle-button",
        "input:touchpad:middle_button_emulation",
        Kind::Bool
    ),
    (
        "touchpad.swipe-distance",
        "gestures:workspace_swipe_distance",
        Kind::Int(0, 2000)
    ),
    (
        "touchpad.swipe-invert",
        "gestures:workspace_swipe_invert",
        Kind::Bool
    ),
    (
        "touchpad.swipe-create-new",
        "gestures:workspace_swipe_create_new",
        Kind::Bool
    ),
    (
        "touchpad.swipe-cancel-ratio",
        "gestures:workspace_swipe_cancel_ratio",
        Kind::Float(0.0, 1.0)
    ),
    (
        "touchpad.swipe-min-speed",
        "gestures:workspace_swipe_min_speed_to_force",
        Kind::Int(0, 200)
    ),
    (
        "touchpad.swipe-forever",
        "gestures:workspace_swipe_forever",
        Kind::Bool
    ),
    (
        "touchpad.swipe-direction-lock",
        "gestures:workspace_swipe_direction_lock",
        Kind::Bool
    ),
    (
        "keyboard-shortcuts.workspace-back-and-forth",
        "binds:workspace_back_and_forth",
        Kind::Int(0, 2)
    ),
    (
        "keyboard-shortcuts.workspace-cycles",
        "binds:allow_workspace_cycles",
        Kind::Bool
    ),
    (
        "keyboard-shortcuts.scroll-delay",
        "binds:scroll_event_delay",
        Kind::Int(0, 2000)
    ),
    (
        "keyboard-shortcuts.pass-mouse",
        "binds:pass_mouse_when_bound",
        Kind::Bool
    ),
    (
        "accessibility-keyboard.compositor-numlock-by-default",
        "input:numlock_by_default",
        Kind::Bool
    ),
    (
        "accessibility-keyboard.compositor-repeat-delay",
        "input:repeat_delay",
        Kind::Int(0, 2000)
    ),
    (
        "accessibility-keyboard.compositor-repeat-rate",
        "input:repeat_rate",
        Kind::Int(0, 200)
    ),
    (
        crate::SHORTCUTS_BY_SYMBOL,
        "input:resolve_binds_by_sym",
        Kind::Bool
    ),
    ("language.keyboard-layouts", "input:kb_layout", Kind::Layouts),
    ("language.keyboard-options", "input:kb_options", Kind::XkbOptions),
];

opts![DESKTOP_OPTIONS:
    ("background.blur-enabled", "decoration:blur:enabled", Kind::Bool),
    ("background.blur-variant", "decoration:blur:variant", Kind::Int(0, 10)),
    ("background.blur-size", "decoration:blur:size", Kind::Int(1, 100)),
    ("background.blur-passes", "decoration:blur:passes", Kind::Int(1, 10)),
    ("background.blur-noise", "decoration:blur:noise", Kind::Float(0.0, 1.0)),
    ("background.blur-contrast", "decoration:blur:contrast", Kind::Float(0.0, 2.0)),
    ("background.blur-brightness", "decoration:blur:brightness", Kind::Float(0.0, 2.0)),
    ("background.blur-vibrancy", "decoration:blur:vibrancy", Kind::Float(0.0, 1.0)),
    ("background.blur-xray", "decoration:blur:xray", Kind::Bool),
    ("background.blur-popups", "decoration:blur:popups", Kind::Bool),
    ("background.blur-special", "decoration:blur:special", Kind::Bool),
    ("background.fallback-color", "misc:background_color", Kind::Color),
    ("background.hide-logo", "misc:disable_hyprland_logo", Kind::Bool),
    ("fonts.compositor-family", "misc:font_family", Kind::FontFamily),
    ("sound.compositor-bell", "misc:bell_sound", Kind::BellSound),
    ("power.wake-key", "misc:key_press_enables_dpms", Kind::Bool),
    ("power.wake-pointer", "misc:mouse_move_enables_dpms", Kind::Bool),
    ("workspaces.close-special-on-empty", "misc:close_special_on_empty", Kind::Bool),
    (
        "workspaces.hide-special-on-change",
        "binds:hide_special_on_workspace_change",
        Kind::Bool
    ),
    (
        "workspaces.initial-workspace-tracking",
        "misc:initial_workspace_tracking",
        Kind::Int(0, 2)
    ),
    ("workspaces.center-on", "binds:workspace_center_on", Kind::Int(0, 1)),
    ("workspaces.special-fallthrough", "input:special_fallthrough", Kind::Bool),
    (
        "multitasking.layout",
        "general:layout",
        Kind::Text(&["dwindle", "master", "scrolling", "monocle"])
    ),
    ("multitasking.gaps-in", "general:gaps_in", Kind::Gap(500)),
    ("multitasking.gaps-out", "general:gaps_out", Kind::Gap(500)),
    ("multitasking.border-size", "general:border_size", Kind::Int(0, 20)),
    ("multitasking.snap", "general:snap:enabled", Kind::Bool),
    ("multitasking.snap-window-gap", "general:snap:window_gap", Kind::Int(0, 100)),
    ("multitasking.snap-monitor-gap", "general:snap:monitor_gap", Kind::Int(0, 100)),
    ("multitasking.snap-respect-gaps", "general:snap:respect_gaps", Kind::Bool),
    ("multitasking.snap-border-overlap", "general:snap:border_overlap", Kind::Bool),
    ("multitasking.resize-on-border", "general:resize_on_border", Kind::Bool),
    (
        "multitasking.border-grab-area",
        "general:extend_border_grab_area",
        Kind::Int(0, 100)
    ),
    ("multitasking.border-hover-icon", "general:hover_icon_on_border", Kind::Bool),
    ("multitasking.resize-corner", "general:resize_corner", Kind::Int(0, 4)),
    ("multitasking.float-gaps", "general:float_gaps", Kind::Gap(500)),
    ("multitasking.gaps-workspaces", "general:gaps_workspaces", Kind::Int(0, 100)),
    (
        "multitasking.modal-parent-blocking",
        "general:modal_parent_blocking",
        Kind::Bool
    ),
    ("multitasking.no-focus-fallback", "general:no_focus_fallback", Kind::Bool),
    ("multitasking.group-auto", "group:auto_group", Kind::Bool),
    ("multitasking.group-insert-after-current", "group:insert_after_current", Kind::Bool),
    ("multitasking.group-focus-removed", "group:focus_removed_window", Kind::Bool),
    ("multitasking.group-drag-into", "group:drag_into_group", Kind::Int(0, 2)),
    ("multitasking.group-merge-on-drag", "group:merge_groups_on_drag", Kind::Bool),
    ("multitasking.group-on-move", "group:group_on_movetoworkspace", Kind::Bool),
    ("multitasking.groupbar", "group:groupbar:enabled", Kind::Bool),
    ("multitasking.groupbar-titles", "group:groupbar:render_titles", Kind::Bool),
    ("multitasking.groupbar-height", "group:groupbar:height", Kind::Int(1, 64)),
    ("multitasking.groupbar-font-size", "group:groupbar:font_size", Kind::Int(2, 64)),
    ("multitasking.focus-on-activate", "misc:focus_on_activate", Kind::Bool),
    (
        "multitasking.focus-under-fullscreen",
        "misc:on_focus_under_fullscreen",
        Kind::Int(0, 2)
    ),
    (
        "multitasking.exit-retains-fullscreen",
        "misc:exit_window_retains_fullscreen",
        Kind::Int(0, 3)
    ),
    ("multitasking.anr-dialog", "misc:enable_anr_dialog", Kind::Bool),
    ("multitasking.anr-missed-pings", "misc:anr_missed_pings", Kind::Int(1, 20)),
    ("graphics.allow-tearing", "general:allow_tearing", Kind::Bool),
    ("graphics.direct-scanout", "render:direct_scanout", Kind::Int(0, 2)),
    ("graphics.auto-hdr", "render:cm_auto_hdr", Kind::Int(0, 2)),
    ("graphics.xwayland-zero-scaling", "xwayland:force_zero_scaling", Kind::Bool),
    ("cursor.hide-on-key-press", "cursor:hide_on_key_press", Kind::Bool),
    ("cursor.inactive-timeout", "cursor:inactive_timeout", Kind::Float(0.0, 20.0)),
    ("cursor.hide-on-touch", "cursor:hide_on_touch", Kind::Bool),
    ("cursor.hide-on-tablet", "cursor:hide_on_tablet", Kind::Bool),
    ("cursor.no-warps", "cursor:no_warps", Kind::Bool),
    (
        "cursor.warp-on-change-workspace",
        "cursor:warp_on_change_workspace",
        Kind::Int(0, 2)
    ),
    ("cursor.persistent-warps", "cursor:persistent_warps", Kind::Bool),
    ("cursor.hardware", "cursor:no_hardware_cursors", Kind::Int(0, 2)),
    ("cursor.enable-hyprcursor", "cursor:enable_hyprcursor", Kind::Bool),
    ("magnifier.zoom-factor", "cursor:zoom_factor", Kind::Float(1.0, 10.0)),
    ("magnifier.zoom-detached-camera", "cursor:zoom_detached_camera", Kind::Bool),
    ("magnifier.zoom-rigid", "cursor:zoom_rigid", Kind::Bool),
    ("magnifier.zoom-disable-aa", "cursor:zoom_disable_aa", Kind::Bool),
    ("multitasking.dwindle-force-split", "dwindle:force_split", Kind::Int(0, 2)),
    ("multitasking.dwindle-preserve-split", "dwindle:preserve_split", Kind::Bool),
    ("multitasking.dwindle-smart-split", "dwindle:smart_split", Kind::Bool),
    ("multitasking.dwindle-smart-resizing", "dwindle:smart_resizing", Kind::Bool),
    (
        "multitasking.dwindle-permanent-direction",
        "dwindle:permanent_direction_override",
        Kind::Bool
    ),
    (
        "multitasking.dwindle-special-scale",
        "dwindle:special_scale_factor",
        Kind::Float(0.0, 1.0)
    ),
    (
        "multitasking.dwindle-split-width",
        "dwindle:split_width_multiplier",
        Kind::Float(0.1, 3.0)
    ),
    ("multitasking.dwindle-use-active", "dwindle:use_active_for_splits", Kind::Bool),
    (
        "multitasking.dwindle-split-ratio",
        "dwindle:default_split_ratio",
        Kind::Float(0.1, 1.9)
    ),
    ("multitasking.dwindle-split-bias", "dwindle:split_bias", Kind::Int(0, 1)),
    ("multitasking.dwindle-precise-move", "dwindle:precise_mouse_move", Kind::Bool),
    ("multitasking.master-mfact", "master:mfact", Kind::Float(0.0, 1.0)),
    (
        "multitasking.master-orientation",
        "master:orientation",
        Kind::Text(&["left", "right", "top", "bottom", "center"])
    ),
    (
        "multitasking.master-new-status",
        "master:new_status",
        Kind::Text(&["master", "slave", "inherit"])
    ),
    ("multitasking.master-new-on-top", "master:new_on_top", Kind::Bool),
    (
        "multitasking.master-center-min-stack",
        "master:slave_count_for_center_master",
        Kind::Int(0, 10)
    ),
    ("multitasking.master-keep-position", "master:always_keep_position", Kind::Bool),
    ("multitasking.master-focus-on-close", "master:focus_master_on_close", Kind::Bool),
    ("multitasking.master-smart-resizing", "master:smart_resizing", Kind::Bool),
    ("multitasking.master-drop-at-cursor", "master:drop_at_cursor", Kind::Bool),
    ("multitasking.scrolling-column-width", "scrolling:column_width", Kind::Float(0.1, 1.0)),
    (
        "multitasking.scrolling-direction",
        "scrolling:direction",
        Kind::Text(&["right", "left", "down", "up"])
    ),
    (
        "multitasking.scrolling-fullscreen-one-column",
        "scrolling:fullscreen_on_one_column",
        Kind::Bool
    ),
    ("multitasking.scrolling-focus-fit", "scrolling:focus_fit_method", Kind::Int(0, 1)),
    ("multitasking.scrolling-wrap-focus", "scrolling:wrap_focus", Kind::Bool),
    ("window-appearance.active-border", "general:col.active_border", Kind::Rgba),
    ("window-appearance.inactive-border", "general:col.inactive_border", Kind::Rgba),
    ("window-appearance.rounding", "decoration:rounding", Kind::Int(0, 100)),
    ("window-appearance.rounding-power", "decoration:rounding_power", Kind::Float(1.0, 10.0)),
    ("window-appearance.active-opacity", "decoration:active_opacity", Kind::Float(0.0, 1.0)),
    ("window-appearance.inactive-opacity", "decoration:inactive_opacity", Kind::Float(0.0, 1.0)),
    (
        "window-appearance.fullscreen-opacity",
        "decoration:fullscreen_opacity",
        Kind::Float(0.0, 1.0)
    ),
    ("window-appearance.dim-inactive", "decoration:dim_inactive", Kind::Bool),
    ("window-appearance.dim-strength", "decoration:dim_strength", Kind::Float(0.0, 1.0)),
    ("window-appearance.dim-modal", "decoration:dim_modal", Kind::Bool),
    ("window-appearance.dim-special", "decoration:dim_special", Kind::Float(0.0, 1.0)),
    ("window-appearance.shadow", "decoration:shadow:enabled", Kind::Bool),
    ("window-appearance.shadow-color", "decoration:shadow:color", Kind::Rgba),
    ("window-appearance.shadow-range", "decoration:shadow:range", Kind::Int(0, 100)),
    ("window-appearance.shadow-render-power", "decoration:shadow:render_power", Kind::Int(1, 4)),
    ("window-appearance.shadow-offset", "decoration:shadow:offset", Kind::Vec2(-100, 100)),
    ("window-appearance.shadow-scale", "decoration:shadow:scale", Kind::Float(0.05, 2.0)),
    ("window-appearance.shadow-sharp", "decoration:shadow:sharp", Kind::Bool),
    ("window-appearance.glow", "decoration:glow:enabled", Kind::Bool),
    ("window-appearance.glow-color", "decoration:glow:color", Kind::Rgba),
    ("window-appearance.glow-range", "decoration:glow:range", Kind::Int(0, 100)),
    ("window-appearance.glow-render-power", "decoration:glow:render_power", Kind::Int(1, 4)),
    ("window-appearance.group-active-border", "group:col.border_active", Kind::Rgba),
    ("window-appearance.group-inactive-border", "group:col.border_inactive", Kind::Rgba),
    (
        "window-appearance.border-part-of-window",
        "decoration:border_part_of_window",
        Kind::Bool
    ),
    ("animations.enabled", "animations:enabled", Kind::Bool),
    ("animations.workspace-wraparound", "animations:workspace_wraparound", Kind::Bool),
    ("animations.resize", "misc:animate_manual_resizes", Kind::Bool),
    ("animations.drag", "misc:animate_mouse_windowdragging", Kind::Bool),
    ("animations.motion-blur", "decoration:motion_blur:enabled", Kind::Bool),
    ("animations.motion-blur-samples", "decoration:motion_blur:samples", Kind::Int(1, 64)),
    ("animations.wobble", "decoration:wobble:enabled", Kind::Bool),
    ("animations.wobble-intensity", "decoration:wobble:intensity", Kind::Float(0.0, 2.0)),
    ("animations.wobble-stiffness", "decoration:wobble:stiffness", Kind::Float(0.0001, 1000.0)),
    ("animations.wobble-damping", "decoration:wobble:damping", Kind::Float(0.0, 1000.0)),
    ("animations.wobble-mass", "decoration:wobble:mass", Kind::Float(0.0001, 1000.0)),
    ("animations.wobble-mesh", "decoration:wobble:mesh", Kind::Int(2, 32)),
    ("animations.wobble-value-epsilon", "decoration:wobble:value_epsilon", Kind::Float(0.0, 100.0)),
    (
        "animations.wobble-velocity-epsilon",
        "decoration:wobble:velocity_epsilon",
        Kind::Float(0.0, 1000.0)
    ),
];
