//! Single-quoted text bash expands anyway: in arithmetic, a substring offset
//! and `${..}` words between double quotes.

use super::bash_differential_tests::{agrees, run_bash_3};
use super::conditional_tests::never_hides;
use super::{parse, ParseError};

#[test]
fn a_substitution_in_quotes_bash_does_not_keep_is_a_command() {
    for src in [
        r#"exec 3>&1; : "${x:-'$(echo M1 >&3)'}""#,
        r#"exec 3>&1; : "${x-'$(echo M1 >&3)'}""#,
        r#"exec 3>&1; : "${x:='$(echo M1 >&3)'}""#,
        r#"exec 3>&1; x=a; : "${x:+'$(echo M1 >&3)'}""#,
        r#"exec 3>&1; x=a; : "${x/a/'$(echo M1 >&3)'}""#,
        r#"exec 3>&1; : "${x:-'`echo M1 >&3`'}""#,
        "exec 3>&1; x=a; : ${x:'$(echo M1 >&3)'}",
        "exec 3>&1; x=a; : ${x:0:'`echo M1 >&3`'}",
        "exec 3>&1; : $(( '$(echo M1 >&3)' ))",
        "exec 3>&1; : $[ '$(echo M1 >&3)' ]",
        "exec 3>&1; : $(( '`echo M1 >&3`' ))",
        "exec 3>&1; : $(( $'$(echo M1 >&3)' ))",
        "exec 3>&1; : $(( '$((echo M1 >&3) )' ))",
        r#"exec 3>&1; : "${x:-'$((0$(echo M1 >&3)))'}""#,
        r#"exec 3>&1; : "${x:-${y:-'$(echo M1 >&3)'}}""#,
        r#"exec 3>&1; : "${x:-'\\$(echo M1 >&3)'}""#,
        "exec 3>&1; : $(($((echo M1 >&3) )))",
        "exec 3>&1; x=a; : ${x/$((echo M1 >&3) )/b}",
    ] {
        never_hides(src);
        let sees = parse(src).is_ok_and(|p| {
            p.commands.iter().any(|command| {
                let words = command.words.iter().map(|word| word.value.as_str());
                words.eq(["echo", "M1"])
            })
        });
        assert!(sees, "{src:?}: {:?}", parse(src));
    }
}

#[test]
fn quoted_text_that_runs_nothing_still_parses() {
    for src in [
        r#"echo "${x:-'none'}""#,
        r#"echo "${x:-'$('}""#,
        r#"echo "${x:-'`'}""#,
        r#"echo "${x:-'$$(echo M9)'}""#,
        r#"echo "${x:-'\$(echo M9)'}""#,
        "echo ${x#'$('}; echo ${x%')'}",
        "echo ${x//'`'/}",
        r#"echo "${x:-$(printf '%s' $'\t')}" ${x:-$(echo $'a;b')}"#,
        r#"echo "$(( ${x:-')'} ))""#,
        "echo ${x:-'$(echo M9)'}",
        "echo ${x//$'\\x1b'/} ${x#$'\\n'} $(( $'\\x31' ))",
    ] {
        assert!(parse(src).is_ok(), "{src:?}: {:?}", parse(src));
    }
    agrees(r#"echo "${x:-'$(echo M1)'}" >/dev/null; echo M2"#, &["M2"]);
}

#[test]
fn text_bash_pairs_or_decodes_two_ways_is_refused() {
    for src in [
        r"echo $(( $'\x24(echo M1)' ))",
        r"echo $(( $'\044(echo M1)' ))",
        r"echo $[ $'\x60echo M1\x60' ]",
        r"echo $(( $'$\x28echo M1)' ))",
        r#"echo "$(( $'\x24(echo M1)' ))""#,
        r"x=a; : ${x:$'\x24(echo M1)'}",
        r"echo $(($$'$\x28echo M1)'))",
        r#"echo "${x:-'$(' ';echo M1)'}""#,
        "echo $(( '`' ';echo M1`' ))",
        r#"echo "${u:-'`' ';$(echo M1)'$(: '`' ';`echo M2`')}""#,
        r#"echo "$[$(: a$';echo M1')]""#,
        r#"echo "$[$'$'$'\x28echo M1)']""#,
        r#"echo $(( ${u:-"${u:?$(: a$'\x3becho' M1)}"} ))"#,
        r#"echo "${u:-$(: a$'\n'echo M1)}""#,
        r#"echo "${u:-$(: a$';echo M1')}""#,
        r#"echo "${u:-${v:-$(: $'`echo M1`')}}""#,
    ] {
        run_bash_3(src);
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
}

/// bash 3.2 ends a `$(..)` inside `${..}` or arithmetic at another `)` than
/// this scanner, so what follows that `)` may run.
#[test]
fn a_substitution_inside_a_construct_bash_3_2_ends_elsewhere_is_refused() {
    for src in [
        "exec 3>&1; : ${x:-$(:;# ) $(echo M1 >&3)\n)}",
        "exec 3>&1; : \"${x:-$(:;# ) $(echo M1 >&3)\n)}\"",
        "exec 3>&1; : $(( $(echo 1;# ) + 0$(echo M1 >&3; echo 0) + (0\n) ))",
        "exec 3>&1; : \"${x:-'$(:;# ) $(echo M1 >&3)\n)'}\"",
        "exec 3>&1; : $(( '$(echo 0;# ) $(echo M1 >&3)\n)' ))",
        ": ${x:-$(:;# )} ; echo M1\n)}",
        ": $[ $(:;# )] ; echo M1\n) ]",
        "exec 3>&1; : ${x:-${y:-$(:;# ) $(echo M1 >&3)\n)}}",
    ] {
        never_hides(src);
        run_bash_3(src);
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
}

#[test]
fn a_commit_message_heredoc_inside_a_construct_keeps_parsing() {
    for src in [
        "git commit -m \"${x:-$(cat <<'EOF'\nfix: don't break\nEOF\n)}\"",
        "git commit -m \"${x:-$(cat <<'EOF'\n1) build\n2) test } ]\nEOF\n)}\"",
        "echo ${x:-$(cat <<'EOF'\nfix: (optional) parts\nEOF\n)}",
        "echo $(( $(cat <<'EOF'\n1\nEOF\n) + 1 ))",
    ] {
        assert!(parse(src).is_ok(), "{src:?}: {:?}", parse(src));
    }
}

/// A `((..))` command expands an array subscript in it, quotes and all.
#[test]
fn a_substitution_in_quotes_in_an_arithmetic_command_is_a_command() {
    for src in [
        "exec 3>&1; (( a['$(echo M1 >&3)'] ))",
        "exec 3>&1; (( a['`echo M1 >&3`'] ))",
        "exec 3>&1; (( a[$'$(echo M1 >&3)'] ))",
        "exec 3>&1; (( a[$'\\x24(echo M1 >&3)'] ))",
        "exec 3>&1; (( x = a['$(echo M1 >&3)'] ))",
        "exec 3>&1; ((a['$(echo M1 >&3)']++))",
        "exec 3>&1; for (( a['$(echo M1 >&3)'] ; 0 ; )); do :; done",
        "exec 3>&1; for (( ; a['$(echo M1 >&3)'] ; )); do break; done",
        "exec 3>&1; if (( a['$(echo M1 >&3)'] )); then :; fi",
        "exec 3>&1; (( ${x:-a['$(echo M1 >&3)']} ))",
    ] {
        never_hides(src);
        let sees = parse(src).map_or(true, |p| {
            p.commands.iter().any(|command| {
                let words = command.words.iter().map(|word| word.value.as_str());
                words.eq(["echo", "M1"])
            })
        });
        assert!(sees, "{src:?}: {:?}", parse(src));
    }
    for src in [
        "(( x = 'a' ))",
        "(( a['b'] > 1 ))",
        "for (( '' ; ; )); do :; done",
    ] {
        assert!(parse(src).is_ok(), "{src:?}: {:?}", parse(src));
    }
}
