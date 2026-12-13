//! `\"` inside backquotes: bash removes the backslash when the backquotes
//! stand directly in a double-quoted string and keeps it outside quotes.
//! Inside `${..}` or arithmetic with double quotes around them it does
//! either, so those are refused.

use super::conditional_tests::never_hides;
use super::{parse, ParseError};

/// Whether the lexer sees `echo M1` in `src`.
fn sees(src: &str) -> bool {
    parse(src).is_ok_and(|p| {
        p.commands.iter().any(|command| {
            let words = command.words.iter().map(|word| word.value.as_str());
            words.eq(["echo", "M1"])
        })
    })
}

#[test]
fn an_escaped_quote_in_double_quoted_backquotes_is_a_quote() {
    for src in [
        r##"echo "`echo \" #\"; echo M1`""##,
        r##"echo "`echo \"it's\"; echo M1; echo \"'\"`""##,
        r##"x="`echo \" #\"; echo M1`"; echo "$x""##,
        r##"echo "$(:)`echo \" #\"; echo M1`""##,
        r##"echo "`echo \"\`echo \\\" #\\\"; echo M1\`\"`""##,
    ] {
        never_hides(src);
        assert!(sees(src), "{src:?}");
    }
}

#[test]
fn an_escaped_quote_in_bare_backquotes_stays_escaped() {
    for src in [
        r##"exec 3>&1; : `echo \"; echo M1 >&3; echo \"`"##,
        r##"exec 3>&1; : ${x:-`echo \"; echo M1 >&3; echo \"`}"##,
        r##"exec 3>&1; : "$(: `echo \"; echo M1 >&3; echo \"`)""##,
    ] {
        never_hides(src);
        assert!(sees(src), "{src:?}");
    }
}

#[test]
fn an_escaped_quote_in_mixed_quoting_is_refused() {
    for src in [
        r##"exec 3>&1; : "${x:-`echo \"; echo M1 >&3; echo \"`}""##,
        r##"exec 3>&1; : ${x:-"`echo \" #\" >/dev/null; echo M1 >&3`"}"##,
        r##"exec 3>&1; : "${x:-"`echo \"; echo M1 >&3; echo \"`"}""##,
        r##"exec 3>&1; : "$[`echo \" #\" >/dev/null; echo M1 >&3`0]""##,
        r##"exec 3>&1; : "$((`echo \"; echo M1 >&3; echo \"`0))""##,
    ] {
        never_hides(src);
        assert_eq!(parse(src), Err(ParseError::Ambiguous), "{src:?}");
    }
}

/// Without a `\"` the readings agree, so nothing is refused.
#[test]
fn mixed_quoting_without_an_escaped_quote_still_parses() {
    for src in [
        r##"echo "${x:-`echo M1`}""##,
        r##"echo ${x:-"`echo M1`"}"##,
        r##"echo "$((`echo 1`+0))" `echo M1`"##,
    ] {
        never_hides(src);
        assert!(sees(src), "{src:?}");
    }
}

/// A `"` or `)` inside backquotes ends neither the string nor the arithmetic
/// around them, so the `((` probe steps over the backquotes.
#[test]
fn the_arithmetic_probe_steps_over_backquotes() {
    for src in [
        "exec 3>&1; : $((\"`echo \\\\\\\"'\\\\\\\"; echo M1 >&3\n echo '; \\\"\"`\"+0))\necho M9 >&3",
        r##"exec 3>&1; : $(("`echo \\\"'"""; echo M1 >&3 #; echo """'\\\$`"+0))"##,
    ] {
        never_hides(src);
    }
}
