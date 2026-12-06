//! Fish shell recognition on top of Magika's `shell` class, which has no fish label.
//!
//! shortcut: a few fish-only syntax markers instead of a trained class; replace it
//! if Magika gains a fish label or the markers misfire on real bash snippets.

/// Returns whether shell text uses a construct that only fish accepts.
pub(crate) fn is_fish(text: &str) -> bool {
    text.lines()
        .flat_map(|line| line.split(';'))
        .any(is_fish_statement)
}

fn is_fish_statement(line: &str) -> bool {
    let line = line.trim();
    if line.starts_with('#') {
        return false;
    }
    let first = line.split_whitespace().next().unwrap_or("");
    // `end` closes fish's function/if/for/while/switch/begin blocks; bash uses fi/done/esac/}.
    line == "end"
        || matches!(first, "and" | "or" | "not")
        || line.contains("$argv")
        || ["string match", "string replace", "string split"]
            .iter()
            .any(|s| line.contains(s))
        || has_set_scope_flag(line)
        || has_bare_substitution(line)
}

/// `set -l name`, `set -gx PATH`, … (bash `set -e` / `set -x` take no variable name,
/// so a following identifier is required).
fn has_set_scope_flag(line: &str) -> bool {
    let mut words = line.split_whitespace();
    while let Some(word) = words.next() {
        if word != "set" {
            continue;
        }
        let Some(flags) = words.next().and_then(|w| w.strip_prefix('-')) else {
            continue;
        };
        let name = words.next().unwrap_or("");
        if !flags.is_empty()
            && flags.chars().all(|c| "lgxUeqa".contains(c))
            && name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        {
            return true;
        }
    }
    false
}

/// `echo (whoami)`: a parenthesised command after a space, without bash's `$`,
/// outside quotes and comments.
fn has_bare_substitution(line: &str) -> bool {
    let line = unquoted(line);
    line.match_indices(" (").any(|(index, _)| {
        line[index + 2..].starts_with(|c: char| c.is_ascii_lowercase())
            && !line[..index].ends_with(['=', '$'])
    })
}

/// The line up to a ` #` comment, with quoted text blanked out.
fn unquoted(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut quote = None;
    for c in line.chars() {
        match (quote, c) {
            (None, '\'' | '"') => quote = Some(c),
            (None, '#') if out.ends_with(' ') => break,
            (None, _) => out.push(c),
            (Some(open), _) if c == open => quote = None,
            (Some(_), _) => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::is_fish;

    #[test]
    fn recognises_fish_constructs() {
        for fish in [
            "function greet\n    echo hi\nend",
            "set -gx PATH $HOME/bin $PATH",
            "echo $argv[1]",
            "test -f x; and echo yes",
            "echo (whoami)",
            "string match -r 'a.*' $x",
        ] {
            assert!(is_fish(fish), "{fish}");
        }
    }

    #[test]
    fn ignores_bash() {
        for bash in [
            "greet() {\n    local name=$(whoami)\n    echo \"hi $name\"\n}",
            "set -e\nset -x\nset -euo pipefail",
            "if [ -f x ]; then\n  echo yes\nfi",
            "arr=(one two)\nfor i in \"${arr[@]}\"; do echo $i; done",
            "( cd /tmp && ls )",
            "# Add to fallback list (all devices)\nset -e",
            "echo 'switch (id) {' > new.c  # keep (this) comment",
        ] {
            assert!(!is_fish(bash), "{bash}");
        }
    }
}
