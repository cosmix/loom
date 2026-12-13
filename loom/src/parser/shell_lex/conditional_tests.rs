//! Word boundaries inside `[[ .. ]]`: a word bash reads as one, though the
//! scanner splits it at a process substitution, an extended glob or a regex
//! `|`, counts once toward the term, and a `#` after it is read as bash
//! reads it. Also how bash 3.2 finds the end of a process substitution,
//! which decides where a `#` inside one is a comment and where a pending
//! heredoc body starts, and where an extended glob may be a command name.

use super::bash_differential_tests::{agrees, prints_and_agrees, run_bash, run_bash_3};
use super::{parse, ParseError};

const EXTGLOB: &str = "shopt -s extglob\n";

/// Whether the lexer sees `echo <marker>` in `src`, or refuses it.
fn sees(src: &str, marker: &str) -> bool {
    parse(src).map_or(true, |p| {
        p.commands.iter().any(|command| {
            let words = command.words.iter().map(|word| word.value.as_str());
            words.eq(["echo", marker])
        })
    })
}

fn assert_all_seen(srcs: &[String]) {
    for src in srcs {
        assert!(sees(src, "M1"), "{src:?} hides echo M1");
    }
}

#[test]
fn a_substitution_glued_to_a_word_is_one_term_word() {
    let srcs = [
        "[[ a<(:) =~ (a #) ]] ; echo M1",
        "[[ <(:)y =~ (a #) ]] ; echo M1",
        "[[ a>(:) =~ (a #) ]] ; echo M1",
        "[[ x == y || a<(:) =~ (a #) ]] ; echo M1",
        "[[ <(:)<(:)a<(:) =~ (a #) ]] ; echo M1",
        // An operator glued to a substitution is a plain word.
        "[[ !<(:) =~ (a #) ]] ; echo M1",
        "[[ x == ]]<(:) || x =~ (a #) ]] ; echo M1",
    ];
    for src in srcs {
        prints_and_agrees(src, "M1", &["M1"]);
    }
}

#[test]
fn an_extended_glob_glued_to_a_word_is_one_term_word() {
    let srcs: Vec<String> = [
        "[[ !(x) =~ (a #) ]] ; echo M1",
        "[[ @(x)y =~ (a #) ]] ; echo M1",
        "[[ +(x)z =~ (a #) ]] ; echo M1",
        "[[ y@(x) =~ (a #) ]] ; echo M1",
    ]
    .iter()
    .map(|src| format!("{EXTGLOB}{src}"))
    .collect();
    for src in &srcs {
        prints_and_agrees(src, "M1", &["M1"]);
    }
    assert_all_seen(&srcs);
}

#[test]
fn a_process_substitution_continues_the_regex_operand() {
    for src in [
        "[[ x =~ <(:)(a #) ]] ; echo M1",
        "[[ x =~ a<(:)(b #) ]] ; echo M1",
        "[[ x =~ a>(:)(b #) ]] ; echo M1",
    ] {
        prints_and_agrees(src, "M1", &["M1"]);
    }
}

#[test]
fn a_process_substitution_inside_a_regex_group_runs() {
    for src in [
        "[[ x =~ (a<(echo M1 >&2)) ]]",
        "[[ x =~ (a >(echo M1)) ]]",
        "[[ x =~ ((a)<(echo M1)) ]]",
    ] {
        let p = parse(src).unwrap_or_else(|error| panic!("{src:?}: {error}"));
        assert!(sees(src, "M1"), "{src:?} hides echo M1: {p:?}");
    }
    assert!(parse("[[ x =~ (a<<E) ]] && echo m\necho M1\nE").is_ok());
}

#[test]
fn a_double_bracket_glued_to_a_word_does_not_close_the_conditional() {
    for src in [
        "[[ x =~ a|]] || x =~ (a #) ]] ; echo M1",
        "[[ x =~ (x)]] || x =~ (a #) ]] ; echo M1",
        "[[ -n <(:)]] || x =~ (a #) ]] ; echo M1",
    ] {
        prints_and_agrees(src, "M1", &["M1"]);
    }
    let srcs = [format!("{EXTGLOB}[[ -n @(x)]] || x =~ (a #) ]] ; echo M1")];
    assert_all_seen(&srcs);
    prints_and_agrees("[[ (x)]] && echo M1", "M1", &["M1"]);
}

#[test]
fn a_comment_inside_a_process_substitution_in_a_regex_group() {
    let script = "[[ x =~ (a<(# )) ]] ; echo M1";
    // Only bash 3.2 closes the substitution at the group and runs the echo;
    // bash 5 reads the `#` as a comment and runs nothing, which the lexer
    // may report more than.
    if let Some(lines) = run_bash_3(script) {
        assert_eq!(lines.last().map(String::as_str), Some("M1"));
    }
    agrees(script, &["M1"]);
    // bash runs the `echo M1` the quote opened in the comment hides.
    for src in [
        "[[ x =~ (a<(# 'x\necho M1 'y'\n')) ]]",
        "[[ x =~ (a<(# <<E\necho M1\nE\n)) ]]",
    ] {
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
    // Outside a group the `#` starts a comment for bash as well, which
    // leaves the substitution open: bash runs nothing.
    agrees("[[ x =~ <(# ) ]] ; echo M1", &[]);
}

/// Assert that every `M<n>` line bash prints for `script` is an `echo M<n>`
/// the lexer sees, unless it refuses the script.
pub(super) fn never_hides(script: &str) {
    let Ok(parsed) = parse(script) else {
        return;
    };
    for line in run_bash(script).unwrap_or_default() {
        let seen = parsed.commands.iter().any(|command| {
            let words = command.words.iter().map(|word| word.value.as_str());
            words.eq(["echo", line.as_str()])
        });
        assert!(!line.starts_with('M') || seen, "{script:?} hides {line:?}");
    }
}

/// A sample of the shapes a differential sweep against bash 3.2 compared:
/// glued words on the left, regex operands holding `#` on the right. With
/// extglob off every glob shape here is a syntax error, so only the reading
/// with it on runs anything.
#[test]
fn a_sweep_of_conditional_shapes_hides_nothing() {
    let lefts = [
        "x",
        "a<(:)",
        "<(:)y",
        "!(x)",
        "@(x)y",
        "!<(:)",
        "]]<(:)",
        "-v",
        "-n",
        "!",
        "\"a\"b",
        "<([[ a =~ (b #) ]])",
    ];
    let rights = [
        "(a #)",
        "a|#b",
        "(a)#b",
        "a|]]",
        "(x)]]",
        "<(:)(a #)",
        "(a<(# ))",
        "(a\n#c\n)",
        "a||#b",
        "(a)<(:)#",
    ];
    for (left, right) in lefts
        .iter()
        .flat_map(|l| rights.iter().map(move |r| (l, r)))
    {
        never_hides(&format!(
            "{EXTGLOB}[[ {left} =~ {right} ]] ; echo M1\necho M2"
        ));
        never_hides(&format!(
            "{EXTGLOB}[[ x == y || {left} =~ {right} ]] || echo M1"
        ));
    }
}

/// bash 3.2 finds the end of a process substitution reading a `#` after an
/// operator as text, and runs the body reading it as a comment.
#[test]
fn a_hash_after_an_operator_in_a_process_substitution_hides_nothing() {
    for src in [
        "cat <(echo M5;# x) ; echo M1",
        "cat >(echo M5 &# x) ; echo M1",
        "cat <((echo M5)# x) ; echo M1",
        "cat <(echo M5;#) ; echo M1",
        // The `(` of a nested substitution starts no body for bash 3.2.
        "cat <(cat <(# x)) ; echo M1",
    ] {
        never_hides(src);
        assert!(sees(src, "M1") && parse(src).is_ok(), "{src:?}");
    }
    // Deeper inside the substitution, or before text the scanner reads
    // specially, the two readings may run different commands.
    for src in [
        "cat <([[ (a)# x) ; echo M1",
        "cat <([[ <(case x in (x) :;; esac)y == (a)#b ]]) ; echo M1",
        "cat <(echo M5;# 'x\necho M1 'y'\n') ; echo M2",
        "cat <( (:;# x) ; echo M1 )",
    ] {
        never_hides(src);
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
    // bash 3.2 counts the `)` of a `case` pattern too, unless its `(`
    // balances it.
    let src = "cat <((\ncase x in x) :;; esacx   <<E) ; echo M1\necho M2";
    never_hides(src);
    assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    prints_and_agrees(
        "cat <(case x in (x) echo M5;; esac) ; echo M1",
        "M1",
        &["M5", "M1"],
    );
    // After a blank or newline, or first in the body, it is a comment.
    agrees("cat <(echo M5 # x\n) ; echo M1", &["M5", "M1"]);
}

/// bash 3.2 reads a process substitution's text whole, newlines included,
/// and starts a pending heredoc body at the first newline after it.
#[test]
fn a_heredoc_body_never_starts_across_a_process_substitution() {
    for src in [
        "cat <<E; cat <(echo M0\necho M1)\nbody\nE\necho M2",
        "cat <<E; [[ x =~ (a<(x\ny\n)) ]] ; echo M1\nE",
        "cat <<E; [[ -n <(x\ny\n) ]] ; echo M1\nE",
        "cat <(cat <<E) \necho M1\nE",
    ] {
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
    // A heredoc opened and ended inside the substitution is its own, unless
    // its body holds a parenthesis or quote bash counts finding the end.
    let src = "cat <(cat <<E\nbody\nE\n) ; echo M1";
    assert!(parse(src).is_ok() && sees(src, "M1"), "{src:?}");
    for src in [
        "cat <(cat <<E\n)\necho M1\nE\n)",
        "cat <(cat <( <<E\n<(:)&& <<E)) ; echo M1",
    ] {
        never_hides(src);
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
}

#[test]
fn an_extended_glob_after_an_assignment_or_redirection_is_refused() {
    for src in [
        "X=1 @(git) add -A",
        "2>/dev/null @(git) add -A",
        "X=1 >f Y=2 !(git) add -A",
        "X+=1 @(git) add -A",
        "x[1]=2 @(git) add -A",
        "a=(1 2) @(git) add -A",
        "<<E @(git) add -A\nE",
    ] {
        assert_eq!(parse(src), Err(ParseError::ExtglobCommand), "{src:?}");
    }
    for src in ["echo X=1 @(a)", "X=1 echo @(a)", "echo 2>/dev/null @(a)"] {
        assert!(parse(src).is_ok(), "{src:?}");
    }
}

/// After `-v =~` or `-R =~`, bash 3.2 reads `||` as the regex operand and
/// bash 4.2 or later as the operator starting a new term, where a regex
/// `#` is text: one reading hides `git add -A` behind a comment.
#[test]
fn an_or_after_a_newer_unary_test_reads_two_ways() {
    for src in [
        "[[ -v =~ || y =~ (a #) ]] ; git add -A",
        "[[ -R =~ || y =~ (a #) ]] ; git add -A",
        "[[ -v =~ ||y =~ (a #) ]] ; git add -A",
        "[[ -v =~\t|| y =~ (a #) ]] ; git add -A",
    ] {
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
    // `&&` ends the operand in every bash.
    prints_and_agrees("[[ -v =~ && y =~ (a #) ]] ; echo M1", "M1", &["M1"]);
}

/// A process substitution is one word: commands inside it start their own
/// command position, and after it a command name may stand only where it
/// was a redirection's target.
#[test]
fn a_process_substitution_is_one_word_for_the_command_name() {
    for src in [
        "cat <(echo @(a))",
        "diff <(ls !(x)) y",
        "cat <(echo X=1 @(a))",
        "X=1 <(:) @(a)",
        "cat a<(:) @(a)",
        // `<(:)` is the command name: `@(git)` is an argument.
        "<(:) > >(cat) @(git) add -A",
    ] {
        assert!(parse(src).is_ok(), "{src:?}: {:?}", parse(src));
    }
    for src in [
        "> >(cat) @(git) add -A",
        "2> >(cat) !(git) add -A",
        "> >(cat)x @(git) add -A",
        "X=1<(:) @(git) add -A",
        "X=1 > >(cat) 2>&1 @(git) add -A",
    ] {
        assert_eq!(parse(src), Err(ParseError::ExtglobCommand), "{src:?}");
    }
}
