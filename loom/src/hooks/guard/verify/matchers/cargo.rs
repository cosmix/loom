use super::{first, has_option, scoped, Role};
use crate::parser::shell_lex::Word;

pub(super) fn blocks(role: Role, args: &[Word]) -> bool {
    let Some(index) = args
        .iter()
        .position(|word| !word.value.starts_with(['+', '-']))
    else {
        return false;
    };
    let rest = &args[index + 1..];
    match args[index].value.as_str() {
        "clippy" | "fmt" => role == Role::Subagent,
        "test" => {
            let compile_only = rest
                .iter()
                .take_while(|word| word.value != "--")
                .any(|word| word.value == "--no-run");
            !compile_only && !scoped(rest)
        }
        "nextest" if matches!(first(rest), "run" | "r") => {
            let options = &rest[1..];
            !has_option(
                options,
                &["-E", "--filterset*", "--filter-expr*", "--partition*"],
            ) && !scoped(options)
        }
        _ => false,
    }
}
