//! Nesting and size bounds, and the expansions that hide commands.
//!
//! The deep inputs stay small: a group-assignment cost that grows with the
//! square or the power of the depth shows here as a slow test, never as a
//! machine out of memory.

use super::groups::MAX_GROUP_NESTING;
use super::{parse, ParseError, Parsed};

fn parsed(src: &str) -> Parsed {
    parse(src).unwrap_or_else(|err| panic!("{src:?} must parse: {err}"))
}

fn runs(src: &str, program: &str, arg: &str) -> bool {
    parsed(src)
        .commands
        .iter()
        .any(|c| c.invokes(program) && c.has_arg(arg))
}

fn nested_subshells(depth: usize) -> String {
    format!(
        "{}true{}",
        "( ".repeat(depth),
        " ) >/dev/null".repeat(depth)
    )
}

#[test]
fn nested_subshells_list_each_enclosing_closer_once() {
    // Every closer carries a redirect, so all of them stay: `true` sits in
    // 18 subshells, the closer of level k in 18 - 1 - k.
    let depth = 18;
    let p = parsed(&nested_subshells(depth));
    assert_eq!(p.commands.len(), depth + 1);
    let closers: Vec<usize> = (1..=depth).collect();
    assert_eq!(p.commands[0].groups, closers);
    for (k, closer) in p.commands[1..].iter().enumerate() {
        assert_eq!(closer.groups, closers[k + 1..], "closer {k}");
    }
}

#[test]
fn thirty_levels_of_every_nesting_form_parse() {
    let depth = 30;
    for (open, close) in [
        ("( ", " )"),
        ("{ ", "; }"),
        ("if a; then ", "; fi"),
        ("while a; do ", "; done"),
        ("case x in x) ", ";; esac"),
        ("$(", ")"),
        ("<(", ")"),
        ("echo $((1 + $(", ")))"),
        ("echo ${x:-$(", ")}"),
    ] {
        let src = format!("{}git add -A{}", open.repeat(depth), close.repeat(depth));
        let p = parsed(&src);
        assert!(runs(&src, "git", "-A"), "{open:?}");
        assert!(
            p.commands.len() <= 3 * depth + 2,
            "{open:?}: {}",
            p.commands.len()
        );
        let widest = p.commands.iter().map(|c| c.groups.len()).max();
        assert!(widest.unwrap_or(0) <= depth, "{open:?}: {widest:?}");
    }
}

#[test]
fn nesting_past_the_limit_fails_closed() {
    let too_deep = MAX_GROUP_NESTING + 1;
    for (open, close) in [("( ", " )"), ("{ ", "; }"), ("if a; then ", "; fi")] {
        let src = format!("{}true{}", open.repeat(too_deep), close.repeat(too_deep));
        assert_eq!(parse(&src), Err(ParseError::NestedTooDeep), "{open:?}");
    }
    // Groups and subshells add up within one script.
    let mixed = format!("{}true{}", "{ ( ".repeat(33), " ) ; }".repeat(33));
    assert_eq!(parse(&mixed), Err(ParseError::NestedTooDeep));
    assert!(parse(&nested_subshells(MAX_GROUP_NESTING)).is_ok());
}

#[test]
fn too_many_commands_fail_closed() {
    assert!(parse(&"a;".repeat(16384)).is_ok());
    assert_eq!(parse(&"a;".repeat(16385)), Err(ParseError::TooLarge));
    assert_eq!(parse(&"a|".repeat(20000)), Err(ParseError::TooLarge));
}

#[test]
fn rescanning_nested_scripts_is_bounded() {
    let wrapped = |levels: usize| {
        format!(
            "{}{}{}",
            "$(".repeat(levels),
            "x".repeat(500_000),
            ")".repeat(levels)
        )
    };
    assert!(parse(&wrapped(4)).is_ok());
    assert_eq!(parse(&wrapped(20)), Err(ParseError::TooLarge));
}

#[test]
fn substitutions_inside_parameter_and_arithmetic_expansions_run() {
    for src in [
        "echo ${x:-$(git commit -m x)}",
        "echo \"${x:-$(git commit -m x)}\"",
        "echo ${x:-`git commit -m x`}",
        "echo $(( $(git commit -m x) ))",
        "echo $[ $(git commit -m x) ]",
        "x=$((git commit -m x) )",
    ] {
        assert!(runs(src, "git", "commit"), "{src:?}");
    }
    assert!(parsed("echo $((1 + (2 * 3)))").commands.len() == 1);
}

#[test]
fn arithmetic_and_conditional_shifts_open_no_heredoc() {
    for src in [
        "((x<<2))\ngit commit -m x",
        "echo $((1<<2))\ngit commit -m x",
        "echo $[1<<2]\ngit commit -m x",
        "[[ a < b ]]\ngit commit -m x",
        "if [[ a<b ]]; then :; fi\ngit commit -m x",
        "x=$([[ a < b ]])\ngit commit -m x",
        "x=$(case a in a) :;; esac)\ngit commit -m x",
    ] {
        assert!(runs(src, "git", "commit"), "{src:?}");
        assert!(parsed(src).commands.iter().all(|c| c.heredocs.is_empty()));
    }
    // `((..))` still scans as two subshells, so the commands inside are seen.
    let p = parsed("((x<<2)) && ls");
    assert_eq!(p.commands[0].words[0].value, "x<<2");
    assert!(runs("((grep -v x))", "grep", "-v"));
}

#[test]
fn a_case_pattern_paren_closes_no_substitution_or_subshell() {
    for src in [
        "echo $(case a in a) git commit -m x;; esac)",
        "echo $(case a in (a) git commit -m x;; esac)",
        "echo $(case a in a) true;; b) git commit -m x;; esac)",
        "( case a in a) git commit -m x;; esac )",
    ] {
        assert!(runs(src, "git", "commit"), "{src:?}");
    }
    let p = parsed("( case a in a) true;; esac ) | cat");
    assert!(p
        .commands
        .iter()
        .any(|c| c.words.is_empty() && c.depth == 0));
}

#[test]
fn every_leading_opener_opens_a_group() {
    let p = parsed("{ { loom x; }; } > /dev/null");
    let closers: Vec<usize> = p
        .commands
        .iter()
        .enumerate()
        .filter(|(_, c)| c.words.first().is_some_and(|w| w.value == "}"))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(p.commands[0].groups, closers);
    let p = parsed("{ if true; then loom x; fi; } > /dev/null");
    let loom = p.commands.iter().position(|c| c.invokes("loom"));
    assert_eq!(p.commands[loom.unwrap_or(0)].groups.len(), 2);
}

#[test]
fn keywords_in_argument_position_hide_no_command() {
    for src in [
        "echo { [[ ; (git add -A)",
        "echo { [[ x || (git add -A)",
        "echo if then do [[ x ; (git add -A)",
        "echo ! [[ && (git add -A)",
        "echo time [[ || (git add -A)",
        ">f [[ x ]] || (git add -A)",
        "A=1 [[ x ]] || (git add -A)",
        "echo { case x in (git add -A)",
        "echo case x in a) ;; esac; git add -A",
        "echo ;; [[ x ; (git add -A)",
        "case x in a ) [[ ;; esac ; (git add -A)",
        "echo # [[\n(git add -A)",
        "cat <<'[[' ; (git add -A)\n[[",
    ] {
        assert!(runs(src, "git", "-A"), "{src:?}");
    }
}

#[test]
fn a_conditional_ends_at_a_separator_bash_rejects_inside_it() {
    for src in [
        "[[ a ; (git add -A)",
        "[[ a | (git add -A)",
        "[[ a & (git add -A)",
        "[[ a\n(git add -A)",
    ] {
        assert!(runs(src, "git", "-A"), "{src:?}");
    }
}

#[test]
fn a_real_conditional_scans_its_operators_as_shell_operators() {
    // Inside `[[ .. ]]` a `(` or `<` is an ordinary operator: a guard sees
    // extra commands and redirections there, never fewer.
    for src in [
        "[[ a || b && (c) ]]",
        "! [[ a < b ]]",
        "if [[ (a) ]]; then :; fi",
        "{ [[ a > b ]]; }",
        "f() { [[ a < b ]]; }",
        "case x in a) [[ (b) ]];; esac",
    ] {
        let p = parsed(src);
        assert!(p.commands.iter().all(|c| c.heredocs.is_empty()), "{src:?}");
    }
    assert!(runs("[[ a || (git add -A) ]]", "git", "-A"));
}

#[test]
fn arithmetic_probes_the_scanner_disagrees_with_are_bounded() {
    // For the probe the `'` in each comment opens a quote, so every `((`
    // walks to the end of the input; the scanner skips the comments.
    let small = "((#'\n))#'\n".repeat(8);
    assert!(runs(&format!("git add -A\n{small}"), "git", "-A"));
    for unit in ["((#'\n))#'\n", "$((#'\n))#'\n", "echo $((#'\n))#'\n"] {
        let src = format!("git add -A\n{}", unit.repeat(100_000));
        let started = std::time::Instant::now();
        assert_eq!(parse(&src), Err(ParseError::TooLarge), "{unit:?}");
        let took = started.elapsed();
        assert!(
            took < std::time::Duration::from_secs(5),
            "{unit:?}: {took:?}"
        );
    }
}

#[test]
fn nested_counts_the_commands_from_a_commands_own_words() {
    let p = parsed("a $(b; c) `d` | (e)");
    assert_eq!(p.commands[0].nested, 3);
    assert!(p.commands[4].invokes("e"));
    // A closer dropped inside a substitution is not counted.
    let p = parsed("a $( (b) ; c) | d");
    assert_eq!(p.commands[0].nested, 2);
    assert!(p.commands[3].invokes("d"));
    let p = parsed("sh -c 'x | y' | (z)");
    assert_eq!(p.commands[0].nested, 2);
    assert!(p.commands[3].invokes("z"));
}
