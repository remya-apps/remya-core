//! Programming-language detection for short code snippets.
//!
//! Uses Google's pretrained Magika `standard_v3_3` content-type model (vendored
//! under `model/`) through the pure-Rust rten ONNX runtime.

mod fish;
mod magika;

/// A confident language guess for a snippet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detection {
    /// Stable class label, for example `fish` or `typescript`.
    pub label: &'static str,
    /// The two-face/syntect syntax name used to highlight this class.
    pub syntax: &'static str,
    /// Model probability of the predicted class, in `0..=1`.
    pub confidence: f32,
}

/// Magika labels that two-face 0.5 can highlight, with their syntax names.
/// Every other label (txt, csv, binaries, unknown, …) is not reported as code.
/// `fish` is not a Magika label; see [`fish`].
pub const CLASSES: &[(&str, &str)] = &[
    ("asm", "x86_64 Assembly"),
    ("asp", "ASP"),
    ("awk", "AWK"),
    ("batch", "Batch File"),
    ("bib", "BibTeX"),
    ("c", "C"),
    ("clojure", "Clojure"),
    ("cmake", "CMake"),
    ("cobol", "COBOL"),
    ("coffeescript", "CoffeeScript"),
    ("cpp", "C++"),
    ("cs", "C#"),
    ("csproj", "XML"),
    ("css", "CSS"),
    ("dart", "Dart"),
    ("diff", "Diff"),
    ("dockerfile", "Dockerfile"),
    ("elixir", "Elixir"),
    ("erb", "HTML (Rails)"),
    ("erlang", "Erlang"),
    ("fish", "Fish"),
    ("fortran", "Fortran (Modern)"),
    ("gemfile", "Ruby"),
    ("gemspec", "Ruby"),
    ("gitattributes", "Git Attributes"),
    ("gitmodules", "Git Config"),
    ("go", "Go"),
    ("gradle", "Groovy"),
    ("groovy", "Groovy"),
    ("haskell", "Haskell"),
    ("hcl", "Terraform"),
    ("htaccess", "Apache Conf"),
    ("html", "HTML"),
    ("ignorefile", "Git Ignore"),
    ("ini", "INI"),
    ("ipynb", "JSON"),
    ("java", "Java"),
    ("javascript", "JavaScript"),
    ("jinja", "Jinja2"),
    ("json", "JSON"),
    ("jsonl", "JSON"),
    ("julia", "Julia"),
    ("kotlin", "Kotlin"),
    ("latex", "LaTeX"),
    ("lisp", "Lisp"),
    ("lua", "Lua"),
    ("makefile", "Makefile"),
    ("markdown", "Markdown"),
    ("matlab", "MATLAB"),
    ("objectivec", "Objective-C"),
    ("ocaml", "OCaml"),
    ("pascal", "Pascal"),
    ("perl", "Perl"),
    ("php", "PHP"),
    ("proto", "Protocol Buffer"),
    ("python", "Python"),
    ("r", "R"),
    ("rdf", "XML"),
    ("rst", "reStructuredText"),
    ("ruby", "Ruby"),
    ("rust", "Rust"),
    ("scala", "Scala"),
    ("scss", "SCSS"),
    ("shell", "Bourne Again Shell (bash)"),
    ("solidity", "Solidity"),
    ("sql", "SQL"),
    ("svg", "XML"),
    ("swift", "Swift"),
    ("tcl", "Tcl"),
    ("textproto", "Protocol Buffer (TEXT)"),
    ("toml", "TOML"),
    ("twig", "HTML (Twig)"),
    ("typescript", "TypeScript"),
    ("vcxproj", "XML"),
    ("verilog", "Verilog"),
    ("vhdl", "VHDL"),
    ("vue", "Vue Component"),
    ("xml", "XML"),
    ("yaml", "YAML"),
    ("zig", "Zig"),
];

/// Returns a language only when the snippet is code and the model is confident.
///
/// Like Magika, only the first and last `block_size` bytes are examined, so the
/// cost is bounded for large inputs. The model loads once, on first use.
pub fn detect(text: &str) -> Option<Detection> {
    let prediction = magika::predict(text.as_bytes())?;
    // Fish markers corroborate a low-confidence `shell` verdict: Magika has no fish
    // class, so fish snippets split their probability between shell and others.
    let label = if prediction.label == "shell" && fish::is_fish(head(text)) {
        "fish"
    } else if prediction.confident {
        prediction.label
    } else {
        return None;
    };
    let &(label, syntax) = CLASSES.iter().find(|(class, _)| *class == label)?;
    Some(Detection {
        label,
        syntax,
        confidence: prediction.score,
    })
}

/// The syntax name for text already known to be shell: fish when it uses a
/// fish-only construct, otherwise bash (plain commands read the same in both).
pub fn shell_syntax(text: &str) -> &'static str {
    if fish::is_fish(head(text)) {
        "Fish"
    } else {
        "Bourne Again Shell (bash)"
    }
}

fn head(text: &str) -> &str {
    &text[..text.floor_char_boundary(magika::config().block_size)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(text: &str) -> Option<&'static str> {
        detect(text).map(|detection| detection.label)
    }

    #[test]
    fn detects_python() {
        let text = "def fibonacci(n):\n    \"\"\"Return the nth Fibonacci number.\"\"\"\n    a, b = 0, 1\n    for _ in range(n):\n        a, b = b, a + b\n    return a\n\n\nif __name__ == \"__main__\":\n    print(fibonacci(10))\n";
        assert_eq!(label(text), Some("python"));
    }

    #[test]
    fn detects_rust() {
        let text = "impl Counter {\n    fn tick(&mut self) -> Option<u32> {\n        let mut next = self.count.checked_add(1)?;\n        if next >= 60 { next = 0; }\n        self.count = next;\n        Some(next)\n    }\n}\n";
        assert_eq!(label(text), Some("rust"));
    }

    #[test]
    fn detects_fish_and_bash() {
        let fish = "function fish_greeting\n    set -l name (whoami)\n    echo \"hi $name\"\nend\n";
        let detection = detect(fish).unwrap();
        assert_eq!((detection.label, detection.syntax), ("fish", "Fish"));
        let bash = "#!/bin/bash\nfish_greeting() {\n    local name=$(whoami)\n    echo \"hi $name\"\n}\nfish_greeting\n";
        let detection = detect(bash).unwrap();
        assert_eq!(
            (detection.label, detection.syntax),
            ("shell", "Bourne Again Shell (bash)")
        );
    }

    #[test]
    fn shell_commands_pick_fish_or_bash() {
        assert_eq!(
            shell_syntax("sudo pacman -S imagemagick"),
            "Bourne Again Shell (bash)"
        );
        assert_eq!(
            shell_syntax("export PATH=$HOME/bin:$PATH"),
            "Bourne Again Shell (bash)"
        );
        assert_eq!(shell_syntax("set -gx PATH $HOME/bin $PATH"), "Fish");
        assert_eq!(shell_syntax("make; and make install"), "Fish");
    }

    #[test]
    fn detects_json() {
        let text = "{\n  \"name\": \"remya\",\n  \"version\": 3,\n  \"features\": [\"bar\", \"settings\"],\n  \"enabled\": true\n}\n";
        assert_eq!(label(text), Some("json"));
    }

    #[test]
    fn rejects_prose_and_tiny_text() {
        let prose = "The meeting has been moved to Thursday afternoon because several people are travelling this week. Please bring the quarterly figures and any questions you have about the new schedule, and let me know if the time does not work for you.";
        assert_eq!(label(prose), None);
        assert_eq!(label("x = 1"), None);
        assert_eq!(label("   \n\t  "), None);
    }

    #[test]
    fn classes_resolve_in_two_face() {
        let syntaxes = two_face::syntax::extra_newlines();
        for (class, syntax) in CLASSES {
            assert!(
                syntaxes.find_syntax_by_name(syntax).is_some(),
                "{class}: {syntax}"
            );
        }
        let config = magika::config();
        for (class, _) in CLASSES.iter().filter(|(class, _)| *class != "fish") {
            assert!(
                config
                    .target_labels_space
                    .iter()
                    .any(|label| label == class),
                "{class}"
            );
        }
    }
}
