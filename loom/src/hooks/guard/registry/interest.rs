//! What each guard does with a command the shell lexer cannot parse.
//!
//! With no parse tree the raw text is all a rule can read, so a blocking guard
//! refuses only when that text names a word its parsed check needs.

/// A guard's reading of an unparsable command.
#[derive(Clone, Copy)]
pub(crate) enum ParseInterest {
    /// A parse failure never blocks the call for this guard.
    Never,
    /// A parse failure blocks when a shared needle holds, when every word of `also_all` is present
    /// (an empty `also_all` adds nothing), or when any word of `also_any` is present.
    Blocking {
        also_all: &'static [&'static str],
        also_any: &'static [&'static str],
    },
    /// A parse failure blocks when any of these words is present; the shared
    /// needles do not count.
    Named(&'static [&'static str]),
}

/// Words that make every `Blocking` guard refuse an unparsable command.
pub(crate) const UNPARSED_NEEDLES: &[&str] = &["loom", "relay_v1", "git"];

/// A blocking row that adds no words to [`UNPARSED_NEEDLES`].
const SHARED_ONLY: ParseInterest = ParseInterest::Blocking {
    also_all: &[],
    also_any: &[],
};

/// One row per registered guard. Why a command that fails the needle test
/// cannot reach that guard's block:
///
/// - `git-add-guard`: it blocks only a `git` command with an `add` subcommand.
/// - `commit-filter`: it blocks `git` commits and adds, `loom stage commit|complete`,
///   `unset LOOM_MAIN_AGENT_PID`, an `eval` of text naming `git`, and an assignment
///   `x=git` or `x=commit` used through `$`.
/// - `loom-relay-guard`: it allows before parsing unless the text holds `loom`,
///   `LOOM_R` or `RELAY_V1`.
/// - `loom-control-complete`: it matches any binary followed by `stage` and a verb
///   containing `complete`.
/// - `loom-control-subagents`: it fails on a parse only when the text holds `loom`,
///   `subagents` and a worker verb.
/// - `worktree-isolation`: it judges paths, which no word list covers, and the
///   session sandbox backs it.
/// - `poll-guard`: it blocks only retriable nudges.
/// - `prefer-modern-tools`: it only advises.
/// - `graph-answer`: it only advises.
/// - `sensitive-files`: it blocks a command that opens a file with a sensitive name, or
///   one that touches the user's guard settings or the files that hold and register the
///   guards. The words are the names an agent meets in a project, and paths spelled far
///   enough to tell the guards' files from a project's own; the rarer ones pass, since
///   this guard is a guardrail.
const INTERESTS: &[(&str, ParseInterest)] = &[
    ("git-add-guard", SHARED_ONLY),
    ("loom-relay-guard", SHARED_ONLY),
    ("loom-control-subagents", SHARED_ONLY),
    (
        "commit-filter",
        ParseInterest::Blocking {
            also_all: &[],
            also_any: &["commit"],
        },
    ),
    (
        "loom-control-complete",
        ParseInterest::Blocking {
            also_all: &["stage", "complete"],
            also_any: &[],
        },
    ),
    ("worktree-isolation", ParseInterest::Never),
    ("poll-guard", ParseInterest::Never),
    ("prefer-modern-tools", ParseInterest::Never),
    ("graph-answer", ParseInterest::Never),
    (
        "sensitive-files",
        ParseInterest::Named(&[
            ".env",
            "id_rsa",
            "id_ed25519",
            ".pem",
            "sensitive_files",
            ".loom/config.toml",
            ".claude/hooks/loom",
            ".codex/hooks/loom",
            ".gemini/config/hooks",
            ".claude/settings",
            "disableallhooks",
            // A project may keep a `.codex` of its own.
            "~/.codex/hooks.json",
            "$home/.codex/hooks.json",
            "~/.codex/config.toml",
            "$home/.codex/config.toml",
        ]),
    ),
];

/// The row of the guard `name`; a name without one never blocks.
pub(crate) fn parse_interest(name: &str) -> ParseInterest {
    INTERESTS
        .iter()
        .find(|(row, _)| *row == name)
        .map_or(ParseInterest::Never, |(_, interest)| *interest)
}

/// Whether the guard `name` refuses the unparsable command `text`.
pub(crate) fn blocks_on_unparsed(name: &str, text: &str) -> bool {
    match parse_interest(name) {
        ParseInterest::Never => false,
        ParseInterest::Named(words) => mentions_any(text, words),
        ParseInterest::Blocking { also_all, also_any } => {
            mentions_any(text, UNPARSED_NEEDLES)
                || (!also_all.is_empty() && mentions_all(text, also_all))
                || (!also_any.is_empty() && mentions_any(text, also_any))
        }
    }
}

/// `text` without line continuations, quotes and backslashes, lowercased, so
/// that a word spelled through them reads as bash reads it.
pub(crate) fn normalized(text: &str) -> String {
    // The `$` of `$".."` goes with its quote, as the lexer drops it.
    text.replace("\\\n", "")
        .replace("$\"", "\"")
        .chars()
        .filter(|c| !matches!(c, '\'' | '"' | '\\'))
        .collect::<String>()
        .to_ascii_lowercase()
}

/// Whether `text` can spell every one of `needles`, which are lowercase.
pub(crate) fn mentions_all(text: &str, needles: &[&str]) -> bool {
    if spells_any_byte(text) {
        return true;
    }
    let text = normalized(text);
    !needles.is_empty() && needles.iter().all(|needle| text.contains(needle))
}

/// Whether `text` can spell one of `needles`, which are lowercase.
pub(crate) fn mentions_any(text: &str, needles: &[&str]) -> bool {
    if spells_any_byte(text) {
        return true;
    }
    let text = normalized(text);
    needles.iter().any(|needle| text.contains(needle))
}

/// ANSI-C quoting (`$'..'`) can spell any byte, so no word list can clear it.
fn spells_any_byte(text: &str) -> bool {
    text.contains("$'")
}

/// The names that have a row.
#[cfg(test)]
pub(crate) fn interest_names() -> impl Iterator<Item = &'static str> {
    INTERESTS.iter().map(|(name, _)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocking_guards(text: &str) -> Vec<&'static str> {
        interest_names()
            .filter(|name| blocks_on_unparsed(name, text))
            .collect()
    }

    #[test]
    fn normalized_undoes_continuations_quotes_escapes_and_case() {
        for (text, expected) in [
            (r"g\it", "git"),
            (r#"a"d"d"#, "add"),
            ("gi\\\nt", "git"),
            ("GIT", "git"),
            (r#"gi$"t""#, "git"),
        ] {
            assert_eq!(normalized(text), expected, "{text:?}");
        }
    }

    #[test]
    fn an_empty_needle_list_matches_only_ansi_c_quoting() {
        assert!(!mentions_all("git", &[]));
        assert!(!mentions_any("git", &[]));
        assert!(mentions_all("$'x'", &[]));
        assert!(mentions_any("$'x'", &[]));
    }

    #[test]
    fn git_add_guard_blocks_a_git_word_spelled_through_quoting() {
        for text in [r#"git add -A "oops"#, r#"g\it a"d"d"#] {
            assert!(blocks_on_unparsed("git-add-guard", text), "{text:?}");
        }
    }

    #[test]
    fn text_naming_no_needle_blocks_no_guard() {
        assert_eq!(blocking_guards(r#"echo "oops"#), Vec::<&str>::new());
    }

    #[test]
    fn ansi_c_quoting_blocks_every_blocking_row_only() {
        for name in interest_names() {
            let blocking = !matches!(parse_interest(name), ParseInterest::Never);
            assert_eq!(blocks_on_unparsed(name, "$'x' \"oops"), blocking, "{name}");
        }
    }

    #[test]
    fn extra_words_block_only_their_own_guard() {
        assert_eq!(
            blocking_guards("x stage complete s1"),
            ["loom-control-complete"]
        );
        let indirect = r#"c=commit; $G $c -m x "oops"#;
        assert!(blocks_on_unparsed("commit-filter", indirect));
        assert!(!blocks_on_unparsed("git-add-guard", indirect));
        assert!(blocks_on_unparsed(
            "loom-relay-guard",
            r#"LOOM_R=1 true "oops"#
        ));
    }

    #[test]
    fn sensitive_files_blocks_on_its_own_words_only() {
        for text in [
            r#"cat .env "oops"#,
            r#"cat .e"n"v 'oops"#,
            r#"cat ~/.ssh/id_rsa "oops"#,
            r#"cat ID_ED25519 "oops"#,
            r#"cat server.pem "oops"#,
            r#"loom config -k guard.sensitive_files_allow "oops"#,
            r#"loom config -k guard.sensitive_files_extra "oops"#,
            r#"rm ~/.loom/config.toml "oops"#,
            r#"rm -r ~/.claude/hooks/loom "oops"#,
            r#"tee /home/user/.gemini/config/hooks.json "oops"#,
            r#"sed -i x .claude/settings.local.json "oops"#,
            r#"rm "$HOME/.codex/hooks.json" "oops"#,
        ] {
            assert!(blocks_on_unparsed("sensitive-files", text), "{text:?}");
        }
        for text in [
            r#"git add x "oops"#,
            r#"loom status "oops"#,
            r#"vim .cargo/config.toml "oops"#,
            r#"cat .loom/work/config.toml "oops"#,
            r#"rm .codex/hooks.json "oops"#,
            r#"cp x .git/hooks/pre-commit "oops"#,
            r#"rg hook loom-hooks/session-start.sh "oops"#,
        ] {
            assert!(!blocks_on_unparsed("sensitive-files", text), "{text:?}");
        }
    }

    #[test]
    fn fail_open_and_unknown_guards_allow() {
        for (name, text) in [
            ("worktree-isolation", r#"cd .. && ls "oops"#),
            ("prefer-modern-tools", r#"grep -rn "oops"#),
            ("poll-guard", "pwd '"),
            ("no-such-guard", r#"git add -A "oops"#),
        ] {
            assert!(!blocks_on_unparsed(name, text), "{name}: {text:?}");
        }
    }
}
