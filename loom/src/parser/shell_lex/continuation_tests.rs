//! Backslash-newline outside single quotes, comments and quoted heredoc
//! bodies: bash removes the pair before it reads tokens, so it joins the
//! characters around it into one operator or opener, and in an unquoted
//! heredoc body it joins two lines before comparing them with the
//! terminator. Every case reads alike in bash 3.2 and bash 5.

use super::bash_differential_tests::{agrees, run_bash_3};
use super::conditional_tests::never_hides;
use super::{parse, ParseError};

/// Whether the lexer sees `echo <marker>` in `src`.
fn sees(src: &str, marker: &str) -> bool {
    parse(src).is_ok_and(|p| {
        p.commands.iter().any(|command| {
            let words = command.words.iter().map(|word| word.value.as_str());
            words.eq(["echo", marker])
        })
    })
}

#[test]
fn an_operator_split_by_a_continuation_is_one_operator() {
    agrees("[[ x &\\\n& y =~ (a #) ]] ; echo M1", &["M1"]);
    agrees("[[ x == y |\\\n| y =~ (a #) ]] ; echo M1", &["M1"]);
    agrees("case x in x) echo M0;\\\n; esac ; echo M1", &["M0", "M1"]);
    agrees(
        "case x in x) echo M0;\\\n\\\n; esac ; echo M1",
        &["M0", "M1"],
    );
    agrees(": <\\\n<E\nx\nE\necho M1", &["M1"]);
    agrees(": <\\\n<\\\n-E\n\tx\n\tE\necho M1", &["M1"]);
    agrees(": &\\\n> /dev/null ; echo M1", &["M1"]);
}

#[test]
fn an_or_split_after_a_newer_unary_test_reads_two_ways() {
    for src in [
        "[[ -v =~ |\\\n| y =~ (a #) ]] ; git add -A",
        "[[ -R =~ |\\\n|y =~ (a #) ]] ; git add -A",
    ] {
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
}

#[test]
fn a_process_substitution_split_by_a_continuation_opens() {
    agrees("cat <\\\n(echo M1)", &["M1"]);
    agrees("[[ x =~ (a<\\\n(# )) ]] ; echo M1", &["M1"]);
    for src in [
        "cat <\\\n(cat <<E) \necho M1\nE",
        "cat <\\\n(echo M5;# 'x\necho M1 'y'\n') ; echo M2",
    ] {
        never_hides(src);
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
}

#[test]
fn arithmetic_split_by_a_continuation_opens_no_heredoc() {
    agrees("(\\\n(x=1<<2)) ; echo M0\necho M1", &["M0", "M1"]);
    assert!(sees("(\\\n(x=1<<2)) ; echo M0\necho M1", "M1"));
}

/// A `$` and the opener after it: bash reads `$(`, `${`, `$[`, `$'` or
/// `$"`, the scanner a literal `$`, so the parse is refused.
#[test]
fn a_dollar_split_from_its_opener_is_refused() {
    for src in [
        "echo $\\\n(git add -A)",
        "echo \"a$\\\n(git add -A)\"",
        "echo ${x:-$\\\n(git add -A)}",
        "echo $\\\n{x:-'}'$(:)}",
        "echo $\\\n[1]",
        "$\\\n'git' add -A",
        "$\\\n\"git\" add -A",
        "$\\\n\\\n(git add -A)",
        "echo $\\\n${ ; git add -A ; echo }",
        "\"$\\\n${\" ; git add -A ; echo \"}\"",
    ] {
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
    agrees("echo $\\\nHOME$\\\n1 > /dev/null ; echo M1", &["M1"]);
}

/// Each shape with one backslash-newline put between two of its characters,
/// at every place in turn.
#[test]
fn a_continuation_anywhere_hides_nothing() {
    for shape in [
        "[[ x && y =~ (a #) ]] ; echo M1",
        "[[ x == y || y =~ (a #) ]] ; echo M1",
        "[[ -v =~ || y =~ (a #) ]] ; echo M1",
        "case x in x) echo M0;; esac ; echo M1",
        ": <<-E\nE\necho M1",
        // `cat` is not given the `>(..)` file: on Linux it opens the write end
        // of the pipe for reading and waits for a writer that never comes.
        "cat <(echo M1) ; : >(:)",
        "((x=1<<2)) ; echo M0\necho M1",
        "echo \"$(echo M1)\"",
        "echo \"${x:-$(echo M2)}\"",
        "[[ x =~ (a<(# )) ]] ; echo M1",
        "x=$(: # )\necho M1\n)",
    ] {
        let chars: Vec<char> = shape.chars().collect();
        for at in 1..chars.len() {
            let (head, tail) = chars.split_at(at);
            let src: String = head.iter().chain(['\\', '\n'].iter()).chain(tail).collect();
            never_hides(&src);
        }
    }
}

#[test]
fn an_unquoted_heredoc_line_joined_to_the_next_can_end_the_body() {
    agrees(": <<E\nE\\\n\necho M1\nE", &["M1"]);
    agrees(": <<E\nx\\\\\nE\necho M1\nE", &["M1"]);
    agrees(": <<E\n\\\nE\necho M1\nE", &["M1"]);
    agrees(": <<-E\n\tE\\\n\necho M1\nE", &["M1"]);
    // An escaped backslash before the newline joins nothing.
    agrees(": <<E\nE\\\\\\\n\necho M1\nE", &[]);
    // A quoted delimiter keeps every line apart.
    agrees(": <<'E'\nE\\\n\necho M1\nE\necho M2", &["M2"]);
    let p = parse(": <<E\na\\\nb\nE").unwrap();
    assert_eq!(p.commands[0].heredocs[0].body, "ab");
}

/// bash removes backslash-newlines while it reads backquoted text, before it
/// sees the comments, quotes and heredoc bodies inside.
#[test]
fn a_continuation_inside_backquotes_is_removed() {
    for src in [
        "echo `: # x \\\ncat <<E\necho M1\nE`",
        "echo \"`: # x \\\ncat <<E\necho M1\nE`\"",
        "echo ${y:-`: # x \\\ncat <<E\necho M1\nE`}",
        "echo `echo $(: # x \\\ncat <<E\necho M1\nE\n)`",
        "echo `echo 'M\\\n1'`",
        "echo `cat <<'E'\nE\\\n\necho M1\nE`",
    ] {
        never_hides(src);
        assert!(sees(src, "M1"), "{src:?}");
    }
}

/// bash 3.2 reads the text of a `<(..)` or `>(..)` the same way, newer bash
/// does not, so the two readings are refused.
#[test]
fn a_continuation_inside_a_process_substitution_is_refused() {
    for src in [
        "cat <(: # x \\\ncat <<E\necho M1\nE\n)",
        ": > >(: # x \\\ncat <<E\necho M1\nE\n)",
        "cat <(echo $(: # x \\\ncat <<E\necho M1\nE\n))",
        "cat <(echo `: # x \\\ncat <<E\necho M1\nE`)",
        "echo \"$(cat <(: # x \\\ncat <<E\necho M1\nE\n))\"",
        "cat <(cat <<E\nE\\\n\necho M1\nE\n)",
    ] {
        if let Some(lines) = run_bash_3(src) {
            assert!(lines.iter().any(|line| line == "M1"), "{src:?}: {lines:?}");
        }
        never_hides(src);
    }
    for src in [
        "cat <(: # x \\\ncat <<E\necho M1\nE\n)",
        ": > >(: # x \\\ncat <<E\necho M1\nE\n)",
        "echo \"$(cat <(: # x \\\ncat <<E\necho M1\nE\n))\"",
        "cat <(cat <<E\nE\\\n\necho M1\nE\n)",
    ] {
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
}
