//! The grammar the scanner tracks: `[[ .. ]]`, `case`, `((..))`, `${..}`
//! and the parentheses that hold words. Each attack below runs `git add -A`
//! under bash; the guard must see it, or refuse the parse.

use super::{parse, ParseError};

/// Whether a guard reading `src` blocks `git add -A`: it sees the command,
/// or the parse fails, which every guard treats as a block.
fn sees_git_add(src: &str) -> bool {
    parse(src).map_or(true, |p| {
        p.commands
            .iter()
            .any(|c| c.invokes("git") && c.has_arg("-A"))
    })
}

fn assert_all_seen(srcs: &[&str]) {
    for src in srcs {
        assert!(sees_git_add(src), "{src:?} hides git add -A");
    }
}

/// The `(git add -A)` of each source opens a subshell: the `case` before it
/// was read as a word, so no pattern swallowed the `(`.
fn assert_no_case_entered(srcs: &[&str]) {
    for src in srcs {
        let p = parse(src).unwrap_or_else(|err| panic!("{src:?} must parse: {err}"));
        let git = p.commands.iter().find(|c| c.invokes("git"));
        assert_eq!(git.map(|c| c.depth), Some(1), "{src:?}");
    }
}

#[test]
fn conditional_operands_are_scanned_as_operators() {
    assert_all_seen(&[
        r#"echo "$([[ x =~ (x|x) ]] && git add -A)""#,
        "( [[ x =~ (a|b) ]] && git add -A ) > /dev/null",
        "[[ -e <(git add -A) ]]",
        "$(:)[[ || (git add -A)",
        "echo { [[ ; (git add -A)",
        "[[ a || (git add -A) ]]",
    ]);
    let p = parse("( [[ x =~ (a|b) ]] && loom stage block x y ) > /dev/null").unwrap();
    let loom = p.commands.iter().position(|c| c.invokes("loom"));
    let closer = p.commands.iter().rposition(|c| !c.redirects.is_empty());
    assert!(loom.is_some_and(|l| p.commands[l].groups.contains(&closer.unwrap_or(0))));
}

#[test]
fn ordinary_conditionals_and_cases_parse() {
    for src in [
        "[[ $a =~ (x|y) ]] && echo ok",
        "[[ $a > $b ]]",
        "[[ -n \"$x\" && ( -f a || -d b ) ]] && echo g",
        "[[ x =~ ^[a-z]+(-[0-9]+)?$ ]] && echo m",
        "if [[ \"$x\" == @(a|b) ]]; then echo yes; fi",
        "case \"$x\" in (a|b) echo ab ;; *) echo other ;; esac",
        "case $x in\n  a) echo a ;;\n  b|c) echo bc ;;\nesac",
        "for f in *.rs; do case \"$f\" in *_t.rs) echo t;; esac; done",
        "arr=(one two); declare -a b=(x y); echo \"${arr[1]}\"",
        "(( n > 3 )) && echo big; for ((i=0; i<3; i++)); do :; done",
        "diff <(sort a) <(sort b); f() { echo hi; }; f",
        "x=$(case a in a) echo A;; esac); echo $x",
        "[[ -e <(case x in x) :;; esac) ]] && echo ok",
        "[[ -n x\n]] && echo nl",
        "time -p cargo build",
    ] {
        assert!(parse(src).is_ok(), "{src:?}");
    }
}

#[test]
fn a_paren_ending_a_word_puts_no_command_after_it() {
    assert_no_case_entered(&[
        "echo <(true) case x in ; (git add -A)",
        "a=(x) case x in ; (git add -A)",
        "a+=(x) case x in ; (git add -A)",
    ]);
    assert_all_seen(&[
        r#"echo "$(a=(case x in a) )"; git add -A; echo ")""#,
        r#"echo "$(echo @(case x in a) )"; git add -A; echo ")""#,
    ]);
    // `f()` is followed by a compound command, as bash reads it.
    assert_all_seen(&[r#"echo "$(f() case x in x) :;; esac; git add -A)""#]);
}

#[test]
fn a_quoted_or_expanding_word_is_no_keyword() {
    assert_no_case_entered(&[
        "$(:)case x in ; (git add -A)",
        "`:`case x in ; (git add -A)",
        "$x case x in ; (git add -A)",
        "\\case x in ; (git add -A)",
    ]);
}

#[test]
fn reserved_words_follow_where_bash_reads_them() {
    assert_all_seen(&[
        r#"echo "$(case x in a) if :; then :; fi esac; git add -A)""#,
        r#"echo "$(coproc case x in x) :;; esac; git add -A)""#,
        r#"echo "$(coproc N case x in x) :;; esac; git add -A)""#,
        r#"echo "$(for x do case y in y) :;; esac; done; git add -A)""#,
        r#"echo "$(time -p case x in x) :;; esac; git add -A)""#,
        r#"echo "$(time -p -- case x in x) :;; esac; git add -A)""#,
        r#"echo "$(time -- case x in x) :;; esac; git add -A)""#,
        r#"echo "$(function f case x in x) :;; esac; git add -A)""#,
    ]);
}

#[test]
fn esac_after_an_open_pattern_is_a_pattern() {
    assert_all_seen(&[
        r#"echo "$(case esac in (esac) git add -A;; esac)""#,
        r#"echo "$(case esac in a|esac) git add -A;; esac)""#,
    ]);
    assert!(parse("case x in (x) echo a ;; (esac) echo b;; esac").is_ok());
}

#[test]
fn no_keyword_inside_words() {
    assert_all_seen(&[
        r#"echo "$([[ x =~ (case) ]]; echo in x)"; git add -A; echo ")""#,
        r#"echo "$([[ a || case ]]; echo in x)"; git add -A; echo ")""#,
        r#"echo "$(case x in a) [[ a || esac ]] ;; b) :;; esac; git add -A)""#,
        r#"echo "$( ((case)); echo in x)"; git add -A; echo ")""#,
        r#"echo "$( [[ x =~ (]] || case) ]]; echo in x)"; git add -A; echo ")""#,
    ]);
}

#[test]
fn text_bash_reads_inside_words_opens_no_heredoc_or_comment() {
    assert_all_seen(&[
        "[[ x =~ (a<<E) ]] && echo m\ngit add -A\nE",
        "[[ x =~ (a #) ]] ; git add -A",
        "((x #)); git add -A",
        "echo @(a #) ; git add -A",
        "cat <((x<<2))\n'\n2\ngit add -A\ncat <<E\n'\nE",
    ]);
    for src in [
        "[[ x =~ (a<<E) ]] && echo m\ngit add -A\nE",
        "[[ x =~ (a #) ]] ; git add -A",
        "cat <<E; [[ x =~ (a\nE\n) ]]\ngit add -A",
    ] {
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
}

#[test]
fn context_bash_reads_two_ways_fails_closed() {
    for src in [
        // `!(` is `! (..)` with extglob off and a pattern with it on.
        r#"echo "$(!(case x in x) :;; esac); git add -A)""#,
        r#"echo "$(@() case x in x) :;; esac; git add -A)""#,
        r#"echo "$(function @() case x in x) :;; esac; git add -A)""#,
        // A `)` while a `case` or `[[` is open.
        "( case x in x) : ) ; git add -A",
        "echo $(case x in x) :;; esac; [[ a)",
    ] {
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
}

#[test]
fn a_parameter_expansion_nests_only_at_dollar_brace() {
    assert_all_seen(&[
        "echo ${x:-{} ; git add -A ; echo }",
        "echo \"${x:-\\${}\" ; git add -A ; echo }",
    ]);
    let p = parse("echo \"${x:-${y:-a}}b\" \"${x:-'}'}\"").unwrap();
    assert_eq!(p.commands.len(), 1);
    assert_eq!(p.commands[0].words.len(), 3);
}

#[test]
fn a_double_dollar_is_one_parameter() {
    assert_all_seen(&[
        "echo $${ ; git add -A ; echo }",
        r"echo $$'\'; git add -A; echo '\'",
        r#"echo "$$("; git add -A; echo ")""#,
        r"echo ${x:-$$'\'}; git add -A; echo '\'}",
    ]);
    let p = parse("echo $$ \"$$-x\" ${a:-$$}").unwrap();
    assert_eq!(p.commands[0].words.len(), 4);
}

#[test]
fn ansi_c_quotes_inside_a_parameter_expansion_honour_escapes() {
    assert_all_seen(&[r"echo ${x:-$'\''}; git add -A; echo $'\'' #'}"]);
    let p = parse(r"echo ${x:-$'\''} ok").unwrap();
    assert_eq!(p.commands[0].words.len(), 3);
}

#[test]
fn an_ansi_c_quote_inside_a_double_quoted_expansion_is_refused() {
    // Bash reads `$'..'` inside `"${..}"` as ANSI-C only with `extquote` set.
    assert_eq!(parse("echo \"${x:-$'a'}\""), Err(ParseError::Ambiguous));
}

#[test]
fn a_hash_glued_to_a_word_paren_is_no_comment() {
    assert_all_seen(&[
        "echo >(:)#; git add -A",
        "echo <(:)#; git add -A",
        "a=(1)#; git add -A",
        "echo @(a)#; git add -A",
        "[[ x =~ (x)# ]] || git add -A",
        "[[ x =~ a|#b ]] || git add -A",
        "echo >(:)\\\n#; git add -A",
        "a=(1)\\\n\\\n#; git add -A",
        "a=(1) #)\\\n# '\ngit add -A\n# '",
    ]);
    assert!(parse("(echo)#c\necho ok").is_ok());
}

#[test]
fn a_heredoc_delimiter_holding_a_substitution_fails_closed() {
    assert_eq!(
        parse("cat <<E$(x)\nE$(x)\ngit add -A\nE\n"),
        Err(ParseError::Ambiguous)
    );
}

#[test]
fn a_carriage_return_is_word_text() {
    assert_all_seen(&["echo a\r#; git add -A"]);
}
