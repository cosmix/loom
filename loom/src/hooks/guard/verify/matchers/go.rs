use super::{has_goal, has_option, positional, Role};
use crate::parser::shell_lex::Word;

const ALL_PACKAGES: &[&str] = &["./...", "...", "all"];
const FILTERS: &[&str] = &[
    "-run",
    "-run=*",
    "-skip",
    "-skip=*",
    "-fuzz",
    "-fuzz=*",
    "-list",
    "-list=*",
    "-test.run",
    "-test.run=*",
    "-test.skip",
    "-test.skip=*",
];
const VALUE_OPTIONS: &[&str] = &[
    "-run",
    "-skip",
    "-bench",
    "-benchtime",
    "-test.bench",
    "-test.benchtime",
    "-fuzz",
    "-list",
    "-count",
    "-timeout",
    "-parallel",
    "-cpu",
    "-tags",
    "-mod",
    "-modfile",
    "-vet",
    "-exec",
    "-coverprofile",
    "-coverpkg",
    "-covermode",
    "-coverdir",
    "-gcflags",
    "-ldflags",
];

pub(super) fn blocks(role: Role, args: &[Word]) -> bool {
    let Some((verb, args)) = args.split_first() else {
        return false;
    };
    match verb.value.as_str() {
        "test" => {
            !has_option(args, FILTERS)
                && (has_goal(args, ALL_PACKAGES)
                    || matches!(positional(args, VALUE_OPTIONS), "" | "." | "./"))
        }
        "build" | "vet" => role == Role::Subagent && has_goal(args, ALL_PACKAGES),
        _ => false,
    }
}
