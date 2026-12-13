//! How bash 3.2 finds the end of a `$(..)`: counting every parenthesis
//! outside quotes, with no heredocs, and with a comment only first in the
//! body or after a blank or newline. Each attack below runs `git add -A`
//! under bash 3.2; the guard must see it, or refuse the parse. Commit
//! messages written through a quoted heredoc keep parsing wherever bash
//! 3.2 runs nothing the lexer reads as data.

use super::bash_differential_tests::run_bash_3;
use super::conditional_tests::never_hides;
use super::{parse, ParseError};

/// The attacks, each also run under bash with `git add -A` as `echo M1`.
/// `git $(# )` + newline + `add -A` runs `git add -A )` instead.
const HIDDEN_BY_BASH_3_2: &[&str] = &[
    // The `#` after `;` is text to bash 3.2, so the first `)` ends it.
    "echo $(:;# ) ; git add -A\n)",
    "echo \"$(:;# ) \" ; git add -A ; \"\n)\"",
    // bash 3.2 reads no heredoc: a body line's `)` ends the substitution.
    "echo $(cat <<E\n)\ngit add -A\nE\n)",
    "x=$(cat <<'EOF'\n1) x\ngit add -A\nEOF\n)",
    // In double quotes the rest is string text, until a backtick runs or
    // a quote ends the string.
    "echo \"$(cat <<'EOF'\n1) x `git add -A`\nEOF\n)\"",
    "echo \"$(cat <<'EOF'\n1) x $(git add -A)\nEOF\n)\"",
    "echo \"$(cat <<'EOF'\n1) x \" ; git add -A ; \"\nEOF\n)\"",
    // Expanding the word, bash 3.2 reads a `#` straight after `$(` as text:
    // the rest of the word splits into arguments.
    "git $(# )\nadd -A\n)",
    // bash 3.2 joins the comment line to the next before parsing the body.
    "echo $(: # x\\\ncat <<E\ngit add -A\nE\n)",
    // Inside double quotes bash 3.2 reads no comment in a `$(..)`.
    "false && echo \"$( : # )\" ; git add -A ; \"\n)\"",
    "false && echo \"$(# )\" ; git add -A ; \"\n)\"",
    "echo \"$(false && echo \"$(: # )\" ; git add -A ; \"\n)\")\"",
    // Inside backticks nothing nests: `$(` is text there.
    "echo $(echo `echo '$('` ; cat <<E\n)\ngit add -A\nE\n)",
    // bash 3.2 joins inside a quoted heredoc too: the terminator comes early.
    "echo $(cat <<'E'\nE\\\n\ngit add -A\nE\n)",
    // bash 3.2 joins a comment ending in an even run of backslashes as well.
    "echo $(: # x\\\\\ncat <<E\ngit add -A\nE\n)",
];

fn marked(src: &str) -> String {
    src.replace("git add -A", "echo M1")
        .replace("git $(# )\nadd -A", "echo $(# )\nM1")
}

#[test]
fn a_substitution_bash_3_2_ends_elsewhere_is_refused() {
    for src in HIDDEN_BY_BASH_3_2 {
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
        // Newer bash finds the end of a substitution by parsing it whole,
        // so only bash 3 runs the hidden command.
        let marked = marked(src);
        if let Some(lines) = run_bash_3(&marked) {
            let ran = lines
                .iter()
                .any(|line| line.split_whitespace().any(|w| w == "M1"));
            assert!(
                ran,
                "bash does not run the hidden command of {marked:?}: {lines:?}"
            );
        }
    }
}

/// Commit messages as agents write them, one line each.
const MESSAGES: &[&str] = &[
    "fix: don't break the build",
    "fix: don't break, it's fine",
    "feat(scope): add (optional) parts",
    "Steps:\n1) build\n2) test",
    "Uses $HOME and ${HOME}",
    "Run `cargo test` first",
    "Fixes #12 (partly)",
    "1) don't use $HOME\n2) it's done",
    "say \"hi\" (twice)",
    "case x in y) z;; esac",
    "fix: x\n\n  loom run \\\n    --foo",
];

fn commit(message: &str, quoted: bool) -> String {
    let delimiter = if quoted { "'EOF'" } else { "EOF" };
    format!("git commit -m \"$(cat <<{delimiter}\n{message}\nEOF\n)\"")
}

#[test]
fn a_commit_message_heredoc_keeps_parsing() {
    for message in MESSAGES {
        for src in [commit(message, true), commit(message, false)] {
            for src in [src.clone(), format!("{src} && git push")] {
                let parsed = parse(&src).unwrap_or_else(|err| panic!("{src:?}: {err}"));
                let commit = parsed.commands.iter().find(|c| c.invokes("git"));
                assert!(commit.is_some_and(|c| c.has_arg("commit")), "{src:?}");
            }
        }
    }
}

#[test]
fn a_commit_message_heredoc_hides_nothing_from_bash_3_2() {
    for message in MESSAGES {
        let src = commit(message, true).replace("git commit -m", "echo");
        for src in [format!("{src} ; echo M1"), format!("{src}\necho M2")] {
            never_hides(&src);
        }
    }
}

#[test]
fn a_substitution_bash_3_2_reads_alike_parses() {
    for src in [
        "x=$(foo;# note\n)",
        "x=$(# note\necho a)",
        "echo \"$(# x) ; echo M1\n)\"",
        "echo \"$(case x in x) echo M1;; esac)\"",
        "echo \"$(cat <<'EOF'\nx # y)\nEOF\n)\"",
        "echo $(echo a\\\nb)",
        "x=$(case a in a) echo M1;; esac)\necho M2",
        "x=$(case $y in\n  a) echo M1 ;;\nesac)",
    ] {
        assert!(parse(src).is_ok(), "{src:?}: {:?}", parse(src));
        never_hides(src);
    }
}

/// A backslash-newline that joins no comment and moves no heredoc
/// terminator changes nothing, whatever else the substitution holds.
#[test]
fn a_harmless_continuation_keeps_parsing() {
    for src in [
        "x=$(\n  # staged only\n  echo M1 \\\n    --name-only\n)",
        "x=$(cat <<'EOF'\n  loom run \\\n    --foo\nEOF\n)\necho M1",
        "x=$(cat <<-E\n\ta \\\n\tb\n\tE\n)\necho M1",
    ] {
        assert!(parse(src).is_ok(), "{src:?}: {:?}", parse(src));
        never_hides(src);
    }
}

/// A join that swallows or makes a terminator, or that can swallow a line of
/// a script held in the body, is still refused.
#[test]
fn a_continuation_that_changes_a_heredoc_body_is_refused() {
    for src in [
        "x=$(cat <<'EOF'\nx\\\nEOF\necho M1\nEOF\n)",
        "x=$(cat <<'EOF'\nEO\\\nF\necho M1\nEOF\n)",
        "x=$(cat <<'EOF'\nE\\\nO\\\nF\necho M1\nEOF\n)",
        "x=$(bash <<'EOF'\n# c \\\ncat <<E\necho M1\nE\nEOF\n)",
    ] {
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
}
