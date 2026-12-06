//! Code theme files: TextMate `.tmTheme` plists and VS Code JSONC color themes.
use serde_json::Value;
use std::str::FromStr;
use syntect::highlighting::{
    Color, FontStyle, ScopeSelectors, StyleModifier, Theme, ThemeItem, ThemeSet,
};

/// Theme files larger than this are rejected before parsing.
pub const MAX_BYTES: usize = 2 << 20;

/// True when the bytes look like a TextMate plist rather than JSON.
pub fn is_tm_theme(bytes: &[u8]) -> bool {
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(256)]);
    let start = start.trim_start_matches('\u{feff}').trim_start();
    ["<?xml", "<!DOCTYPE plist", "<plist"]
        .iter()
        .any(|prefix| start.starts_with(prefix))
}

/// Parses a theme with both a default foreground and background.
pub fn parse(bytes: &[u8]) -> Result<Theme, String> {
    if bytes.len() > MAX_BYTES {
        return Err("Theme files are limited to 2 MiB".into());
    }
    let theme = if is_tm_theme(bytes) {
        ThemeSet::load_from_reader(&mut std::io::Cursor::new(bytes))
            .map_err(|error| format!("Invalid tmTheme: {error}"))?
    } else {
        parse_vscode(bytes)?
    };
    if theme.settings.foreground.is_none() || theme.settings.background.is_none() {
        return Err("Theme has no default foreground and background".into());
    }
    Ok(theme)
}

fn parse_vscode(bytes: &[u8]) -> Result<Theme, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "Theme is not UTF-8")?;
    let json: Value = jsonc_parser::parse_to_serde_value(text, &Default::default())
        .map_err(|error| format!("Invalid theme JSON: {error}"))?;
    let object = json.as_object().ok_or("Theme JSON must be an object")?;
    if object.contains_key("include") {
        return Err("Theme includes another theme file, which is not supported".into());
    }
    let tokens = match object.get("tokenColors") {
        None => &Vec::new(),
        Some(Value::Array(tokens)) => tokens,
        Some(Value::String(_)) => {
            return Err("Theme token colors in a separate file are not supported".into());
        }
        Some(_) => return Err("Invalid tokenColors".into()),
    };
    let colors = &json["colors"];
    let color = |key: &str| colors[key].as_str().and_then(parse_color);
    let mut theme = Theme {
        name: json["displayName"]
            .as_str()
            .or(json["name"].as_str())
            .map(str::to_owned),
        ..Theme::default()
    };
    theme.settings.foreground = color("editor.foreground");
    theme.settings.background = color("editor.background");
    theme.settings.selection = color("editor.selectionBackground");
    theme.settings.line_highlight = color("editor.lineHighlightBackground");
    for token in tokens {
        let settings = &token["settings"];
        let style = StyleModifier {
            foreground: settings["foreground"].as_str().and_then(parse_color),
            background: settings["background"].as_str().and_then(parse_color),
            font_style: settings["fontStyle"].as_str().map(font_style),
        };
        let scope = match &token["scope"] {
            Value::String(scope) => scope.clone(),
            Value::Array(scopes) => scopes
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", "),
            _ => {
                // A scopeless entry sets the global defaults; editor colors win.
                let settings = &mut theme.settings;
                settings.foreground = settings.foreground.or(style.foreground);
                settings.background = settings.background.or(style.background);
                continue;
            }
        };
        // Selectors syntect cannot represent only lose that entry.
        if let Ok(scope) = ScopeSelectors::from_str(&scope) {
            theme.scopes.push(ThemeItem { scope, style });
        }
    }
    Ok(theme)
}

fn font_style(words: &str) -> FontStyle {
    words
        .split_whitespace()
        .fold(FontStyle::empty(), |style, word| match word {
            "bold" => style | FontStyle::BOLD,
            "italic" => style | FontStyle::ITALIC,
            "underline" | "strikethrough" => style | FontStyle::UNDERLINE,
            _ => style,
        })
}

/// `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
pub fn parse_color(text: &str) -> Option<Color> {
    let hex = text.strip_prefix('#')?;
    if !hex.is_ascii() {
        return None;
    }
    let digits: Vec<u8> = match hex.len() {
        3 | 4 => hex
            .chars()
            .map(|c| u8::from_str_radix(&format!("{c}{c}"), 16).ok())
            .collect::<Option<_>>()?,
        6 | 8 => (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
            .collect::<Option<_>>()?,
        _ => return None,
    };
    Some(Color {
        r: digits[0],
        g: digits[1],
        b: digits[2],
        a: digits.get(3).copied().unwrap_or(255),
    })
}

pub fn hex(color: Color) -> String {
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        color.r, color.g, color.b, color.a
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const VSCODE: &str = r##"{
        // comments and trailing commas are JSONC
        "name": "Sample",
        "type": "dark",
        "colors": {"editor.foreground": "#abc", "editor.background": "#10203040",
                   "editor.lineHighlightBackground": "#ffffff10",},
        "semanticTokenColors": {"variable": "#ff0000"},
        "tokenColors": [
            {"settings": {"foreground": "#000000", "background": "#111111"}},
            {"scope": "comment, string.quoted", "settings": {"foreground": "#6a737d", "fontStyle": "italic bold"}},
            {"scope": ["keyword", "storage"], "settings": {"foreground": "#f00", "fontStyle": ""}},
            {"scope": "markup.underline", "settings": {"fontStyle": "underline strikethrough"}},
        ],
    }"##;

    #[test]
    fn converts_vscode_jsonc_themes() {
        let theme = parse(VSCODE.as_bytes()).unwrap();
        assert_eq!(theme.name.as_deref(), Some("Sample"));
        assert_eq!(hex(theme.settings.foreground.unwrap()), "#aabbccff");
        assert_eq!(hex(theme.settings.background.unwrap()), "#10203040");
        assert_eq!(hex(theme.settings.line_highlight.unwrap()), "#ffffff10");
        assert_eq!(theme.scopes.len(), 3);
        assert_eq!(theme.scopes[0].scope.selectors.len(), 2);
        assert_eq!(
            theme.scopes[0].style.font_style,
            Some(FontStyle::ITALIC | FontStyle::BOLD)
        );
        assert_eq!(theme.scopes[1].scope.selectors.len(), 2);
        assert_eq!(theme.scopes[1].style.font_style, Some(FontStyle::empty()));
        assert_eq!(theme.scopes[2].style.font_style, Some(FontStyle::UNDERLINE));
    }

    #[test]
    fn global_token_colors_fill_missing_editor_colors() {
        let theme = parse(
            br##"{"tokenColors":[{"settings":{"foreground":"#010203","background":"#040506"}}]}"##,
        )
        .unwrap();
        assert_eq!(hex(theme.settings.foreground.unwrap()), "#010203ff");
        assert!(parse(br#"{"tokenColors":[]}"#).is_err());
    }

    #[test]
    fn rejects_includes_external_token_files_and_oversized_input() {
        let include = br##"{"include":"./base.json","colors":{"editor.foreground":"#fff","editor.background":"#000"}}"##;
        assert_eq!(
            parse(include).unwrap_err(),
            "Theme includes another theme file, which is not supported"
        );
        assert!(parse(br#"{"tokenColors":"./tokens.tmTheme"}"#).is_err());
        assert!(parse(&vec![b' '; MAX_BYTES + 1]).is_err());
        assert!(parse(b"[1,2]").is_err());
    }

    #[test]
    fn parses_tm_themes() {
        let plist = br#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>name</key><string>Plist</string>
<key>settings</key><array>
<dict><key>settings</key><dict><key>foreground</key><string>#CDD6F4</string><key>background</key><string>#1E1E2E</string></dict></dict>
<dict><key>scope</key><string>comment</string><key>settings</key><dict><key>foreground</key><string>#6C7086</string><key>fontStyle</key><string>italic</string></dict></dict>
</array></dict></plist>"#;
        assert!(is_tm_theme(plist));
        let theme = parse(plist).unwrap();
        assert_eq!(hex(theme.settings.background.unwrap()), "#1e1e2eff");
        assert_eq!(theme.scopes.len(), 1);
    }

    #[test]
    fn parses_colors() {
        assert_eq!(hex(parse_color("#1234").unwrap()), "#11223344");
        for bad in ["123456", "#12", "#12345", "#gggggg", "#ééé"] {
            assert!(parse_color(bad).is_none(), "{bad}");
        }
    }
}
