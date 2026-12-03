use super::{first, has_goal, positional, scoped, Role};
use crate::parser::shell_lex::Word;

pub(super) fn package_script(args: &[Word]) -> &[Word] {
    match first(args) {
        "run" | "run-script" | "exec" | "dlx" => &args[1..],
        _ => args,
    }
}

pub(super) fn package_blocks(role: Role, script: &[Word]) -> bool {
    match first(script) {
        "test" => !scoped(&script[1..]),
        "lint" | "typecheck" => role == Role::Subagent && !scoped(&script[1..]),
        _ => false,
    }
}

pub(super) fn tsc_blocks(args: &[Word]) -> bool {
    const PROJECT_OPTIONS: &[&str] = &["-p", "--project", "-b", "--build", "-w", "--watch"];
    const VALUE_OPTIONS: &[&str] = &[
        "--outDir",
        "--outFile",
        "--target",
        "-t",
        "--module",
        "--lib",
        "--rootDir",
    ];
    if tsc_compile_only(args) {
        return false;
    }
    has_goal(args, PROJECT_OPTIONS) || positional(args, VALUE_OPTIONS).is_empty()
}

fn tsc_compile_only(args: &[Word]) -> bool {
    args.iter()
        .any(|word| word.value.eq_ignore_ascii_case("--noEmit"))
        && !args.iter().any(|word| {
            word.value == "false"
                || word.value.eq_ignore_ascii_case("-w")
                || word.value.to_ascii_lowercase().starts_with("--watch")
        })
}

pub(super) fn eslint_blocks(args: &[Word]) -> bool {
    const VALUE_OPTIONS: &[&str] = &[
        "--ext",
        "--config",
        "-c",
        "--format",
        "-f",
        "--rulesdir",
        "--resolve-plugins-relative-to",
    ];
    matches!(
        positional(args, VALUE_OPTIONS),
        "" | "." | "./" | "*" | "**" | "**/*"
    )
}
