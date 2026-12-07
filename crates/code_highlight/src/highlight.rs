//! Highlights a snippet into deduplicated styles and per-line styled pieces.
use crate::{
    catalog,
    store::Store,
    theme::{self, hex},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    str::FromStr,
    sync::{Arc, Mutex, OnceLock},
    time::SystemTime,
};
use syntect::{
    easy::HighlightLines,
    highlighting::{Color, FontStyle, ScopeSelectors, Style, StyleModifier, Theme, ThemeItem},
    parsing::{SyntaxReference, SyntaxSet},
    util::LinesWithEndings,
};

pub const MAX_TEXT_BYTES: usize = 64 << 10;
pub const MAX_LINES: usize = 2000;
/// JSON escaping can grow the text up to six times.
const MAX_REQUEST_BYTES: usize = MAX_TEXT_BYTES * 6 + 4096;
const CACHED_THEMES: usize = 2;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub text: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub dark: bool,
}

impl Request {
    pub fn parse(raw: &str) -> Result<Self, String> {
        if raw.len() > MAX_REQUEST_BYTES {
            return Err("Highlight requests are limited to 64 KiB of text".into());
        }
        let request: Self = serde_json::from_str(raw)
            .map_err(|error| format!("Expected {{text, path?, language?, dark}}: {error}"))?;
        if request.text.len() > MAX_TEXT_BYTES {
            return Err("Highlight requests are limited to 64 KiB of text".into());
        }
        if request.text.lines().count() > MAX_LINES {
            return Err(format!(
                "Highlight requests are limited to {MAX_LINES} lines"
            ));
        }
        Ok(request)
    }
}

/// Role names of the internal theme used when no code theme applies; apps color them.
pub const ROLES: [&str; 9] = [
    "comment",
    "string",
    "keyword",
    "number",
    "function",
    "type",
    "variable",
    "operator",
    "punctuation",
];

/// The role theme is internal: role `i` is encoded as `Color { r: i, a: 1 }` and
/// the default foreground as alpha 0; real colors come from the app's color scheme.
fn role_theme() -> &'static Theme {
    static THEME: OnceLock<Theme> = OnceLock::new();
    THEME.get_or_init(|| {
        let rules: [(&str, &str); 9] = [
            ("comment, comment punctuation", "comment"),
            ("string, string punctuation", "string"),
            ("keyword, storage, keyword.operator.word", "keyword"),
            (
                "constant.numeric, constant.language, constant.character",
                "number",
            ),
            (
                "entity.name.function, support.function, variable.function",
                "function",
            ),
            (
                "entity.name.type, entity.name.class, support.type, support.class",
                "type",
            ),
            ("variable, variable.parameter", "variable"),
            ("keyword.operator", "operator"),
            ("punctuation", "punctuation"),
        ];
        let mut theme = Theme::default();
        theme.settings.foreground = Some(Color {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        });
        theme.settings.background = theme.settings.foreground;
        theme.scopes = rules
            .iter()
            .map(|&(selector, role)| ThemeItem {
                scope: ScopeSelectors::from_str(selector).expect("valid role selector"),
                style: StyleModifier {
                    foreground: Some(Color {
                        r: ROLES.iter().position(|name| *name == role).unwrap() as u8,
                        g: 0,
                        b: 0,
                        a: 1,
                    }),
                    background: None,
                    font_style: Some(FontStyle::empty()),
                },
            })
            .collect();
        theme
    })
}

#[derive(Default)]
pub struct Highlighter {
    syntaxes: OnceLock<SyntaxSet>,
    themes: Mutex<Vec<(PathBuf, SystemTime, Arc<Theme>)>>,
}

impl Highlighter {
    pub fn syntaxes(&self) -> &SyntaxSet {
        self.syntaxes.get_or_init(two_face::syntax::extra_newlines)
    }

    /// Resolves a bundled or saved theme. Material and missing files use the role theme.
    pub fn theme_for_choice(
        &self,
        choice: &str,
        store: &Store,
    ) -> Result<Option<Arc<Theme>>, String> {
        static LIGHT: OnceLock<Result<Arc<Theme>, String>> = OnceLock::new();
        static DARK: OnceLock<Result<Arc<Theme>, String>> = OnceLock::new();
        let cache = match choice {
            catalog::DEFAULT_LIGHT => &LIGHT,
            catalog::DEFAULT_DARK => &DARK,
            _ => return store.path(choice).map(|path| self.theme(&path)).transpose(),
        };
        cache
            .get_or_init(|| {
                let bytes = catalog::bundled(choice).expect("bundled theme bytes");
                theme::parse(bytes).map(Arc::new)
            })
            .clone()
            .map(Some)
    }

    /// A parsed theme file, cached by path and modification time.
    pub fn theme(&self, path: &Path) -> Result<Arc<Theme>, String> {
        let modified = std::fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .map_err(|error| error.to_string())?;
        let mut themes = self.themes.lock().unwrap();
        if let Some((_, _, theme)) = themes
            .iter()
            .find(|(cached, time, _)| cached == path && *time == modified)
        {
            return Ok(theme.clone());
        }
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        let theme = Arc::new(theme::parse(&bytes)?);
        themes.retain(|(cached, ..)| cached != path);
        if themes.len() >= CACHED_THEMES {
            themes.remove(0);
        }
        themes.push((path.to_owned(), modified, theme.clone()));
        Ok(theme)
    }

    /// Language hint, file name, first line, then the detection model.
    fn pick(&self, request: &Request) -> (Option<&SyntaxReference>, Option<f32>) {
        let syntaxes = self.syntaxes();
        // `shell` is the caller saying "a shell command" without knowing the dialect.
        if request.language.as_deref() == Some("shell") {
            let name = remya_code_language::shell_syntax(&request.text);
            return (syntaxes.find_syntax_by_name(name), None);
        }
        let hinted = request
            .language
            .as_deref()
            .and_then(|language| syntaxes.find_syntax_by_token(language))
            .or_else(|| {
                let path = Path::new(request.path.as_deref()?);
                let name = path.file_name()?.to_str()?;
                syntaxes
                    .find_syntax_by_extension(name)
                    .or_else(|| syntaxes.find_syntax_by_extension(path.extension()?.to_str()?))
            })
            .or_else(|| syntaxes.find_syntax_by_first_line(request.text.lines().next()?));
        if hinted.is_some() {
            return (hinted, None);
        }
        remya_code_language::detect(&request.text)
            .and_then(|detection| {
                let syntax = syntaxes.find_syntax_by_name(detection.syntax)?;
                Some((Some(syntax), Some(detection.confidence)))
            })
            .unwrap_or((None, None))
    }

    /// `theme` is `None` for Material or when the slot's theme is unavailable.
    pub fn highlight(&self, request: &Request, theme: Option<&Theme>) -> Result<Value, String> {
        let syntaxes = self.syntaxes();
        let (syntax, confidence) = self.pick(request);
        let active = theme.unwrap_or_else(|| role_theme());
        let default = Style {
            foreground: active.settings.foreground.expect("parsed theme foreground"),
            background: active.settings.background.expect("parsed theme background"),
            font_style: FontStyle::empty(),
        };
        let key = |style: Style| (style.foreground, style.font_style);
        let mut keys = vec![key(default)];
        let mut lines = Vec::new();
        let mut highlighter = HighlightLines::new(
            syntax.unwrap_or_else(|| syntaxes.find_syntax_plain_text()),
            active,
        );
        for line in LinesWithEndings::from(&request.text) {
            let mut pieces: Vec<(String, usize)> = Vec::new();
            for (style, text) in highlighter
                .highlight_line(line, syntaxes)
                .map_err(|error| format!("Highlighting failed: {error}"))?
            {
                let text = text.trim_end_matches('\n').trim_end_matches('\r');
                if text.is_empty() {
                    continue;
                }
                let index = keys
                    .iter()
                    .position(|known| *known == key(style))
                    .unwrap_or_else(|| {
                        keys.push(key(style));
                        keys.len() - 1
                    });
                match pieces.last_mut() {
                    Some((merged, last)) if *last == index => merged.push_str(text),
                    _ => pieces.push((text.to_owned(), index)),
                }
            }
            lines.push(pieces);
        }
        let styles: Vec<Value> = keys
            .iter()
            .map(|&(color, font)| {
                let mut style = json!({
                    "bold": font.contains(FontStyle::BOLD),
                    "italic": font.contains(FontStyle::ITALIC),
                    "underline": font.contains(FontStyle::UNDERLINE),
                });
                if theme.is_some() {
                    style["fg"] = hex(color).into();
                } else if color.a != 0 {
                    style["role"] = ROLES[color.r as usize].into();
                }
                style
            })
            .collect();
        Ok(json!({
            "language": syntax.map(|syntax| syntax.name.clone()),
            "confidence": confidence,
            "theme": theme.map(|theme| json!({
                "name": theme.name,
                "foreground": hex(default.foreground),
                "background": hex(default.background),
                "lineHighlight": theme.settings.line_highlight.map(hex),
            })),
            "styles": styles,
            "lines": lines,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FISH: &str = "function greet\n    set -l name (whoami)\n    echo \"hi $name\"\nend";

    fn request(text: &str, path: Option<&str>) -> Request {
        Request {
            text: text.into(),
            path: path.map(Into::into),
            language: None,
            dark: false,
        }
    }

    #[test]
    fn fish_by_path_uses_role_styles() {
        let highlighter = Highlighter::default();
        let value = highlighter
            .highlight(&request(FISH, Some("x.fish")), None)
            .unwrap();
        assert_eq!(value["language"], "Fish");
        assert_eq!(value["confidence"], Value::Null);
        assert_eq!(value["theme"], Value::Null);
        let styles = value["styles"].as_array().unwrap();
        assert!(styles[0].get("role").is_none() && styles[0].get("fg").is_none());
        assert!(styles.iter().any(|style| style["role"] == "keyword"));
        let lines = value["lines"].as_array().unwrap();
        assert_eq!(lines.len(), 4);
        let first: String = lines[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|piece| piece[0].as_str().unwrap())
            .collect();
        assert_eq!(first, "function greet");
    }

    #[test]
    fn shell_hint_picks_the_dialect() {
        let highlighter = Highlighter::default();
        let mut command = request("sudo pacman -S imagemagick", None);
        command.language = Some("shell".into());
        let value = highlighter.highlight(&command, None).unwrap();
        assert_eq!(value["language"], "Bourne Again Shell (bash)");
        command.text = "set -gx EDITOR nvim".into();
        let value = highlighter.highlight(&command, None).unwrap();
        assert_eq!(value["language"], "Fish");
    }

    #[test]
    fn real_themes_emit_colors_and_merge_pieces() {
        let theme = theme::parse(
            br##"{"name":"T","colors":{"editor.foreground":"#ffffff","editor.background":"#000000"},
            "tokenColors":[{"scope":"keyword","settings":{"foreground":"#ff0000","fontStyle":"bold"}}]}"##,
        )
        .unwrap();
        let highlighter = Highlighter::default();
        let mut fish = request(FISH, None);
        fish.language = Some("fish".into());
        let value = highlighter.highlight(&fish, Some(&theme)).unwrap();
        assert_eq!(value["theme"]["background"], "#000000ff");
        assert_eq!(value["theme"]["lineHighlight"], Value::Null);
        assert_eq!(value["styles"][0]["fg"], "#ffffffff");
        assert!(
            value["styles"]
                .as_array()
                .unwrap()
                .iter()
                .any(|style| style["fg"] == "#ff0000ff" && style["bold"] == true)
        );
        let plain = highlighter
            .highlight(&request("just words\n\nmore", None), Some(&theme))
            .unwrap();
        assert_eq!(plain["language"], Value::Null);
        assert_eq!(
            plain["lines"],
            json!([[["just words", 0]], [], [["more", 0]]])
        );
    }

    #[test]
    fn bundled_themes_render_without_saved_files() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::new(root.path().join("code-themes"), |_, _| {
            panic!("bundled themes do not write files")
        });
        let highlighter = Highlighter::default();
        let fish = request(FISH, Some("x.fish"));
        for (choice, name, background) in [
            (catalog::DEFAULT_LIGHT, "One Light", "#fafafaff"),
            (catalog::DEFAULT_DARK, "One Dark Pro", "#282c34ff"),
        ] {
            let theme = highlighter
                .theme_for_choice(choice, &store)
                .unwrap()
                .unwrap();
            let value = highlighter.highlight(&fish, Some(&theme)).unwrap();
            assert_eq!(value["language"], "Fish");
            assert_eq!(value["theme"]["name"], name);
            assert_eq!(value["theme"]["background"], background);
        }
    }

    #[test]
    fn requests_are_bounded() {
        assert!(Request::parse(r#"{"text":"x","dark":true}"#).unwrap().dark);
        assert!(Request::parse(r#"{"text":"x","other":1}"#).is_err());
        let big = json!({"text": "x".repeat(MAX_TEXT_BYTES + 1)}).to_string();
        assert!(Request::parse(&big).is_err());
        let tall = json!({"text": "\n".repeat(MAX_LINES + 1)}).to_string();
        assert!(Request::parse(&tall).is_err());
        assert!(Request::parse(&" ".repeat(MAX_REQUEST_BYTES + 1)).is_err());
    }
}
