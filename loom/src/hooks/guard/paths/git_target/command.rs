use crate::parser::shell_lex::{Parsed, Word};

pub(crate) fn runs_commit(parsed: &Parsed) -> bool {
    parsed.commands.iter().any(|command| {
        command.invokes("git")
            && git_options(command.args())
                .is_some_and(|(_, args)| args.first().is_some_and(|word| word.value == "commit"))
    })
}

/// The `-C` directory and the words from the subcommand on, past git's global
/// options; `None` when an option lacks its value.
pub(crate) fn git_options(mut args: &[Word]) -> Option<(Option<&str>, &[Word])> {
    let mut directory = None;
    while let Some((flag, rest)) = args.split_first() {
        let flag = flag.value.as_str();
        if !flag.starts_with('-') {
            break;
        }
        args = rest;
        if matches!(
            flag,
            "-C" | "-c"
                | "--git-dir"
                | "--work-tree"
                | "--namespace"
                | "--attr-source"
                | "--config-env"
                | "--super-prefix"
        ) {
            let (value, rest) = args.split_first()?;
            if flag == "-C" {
                directory = Some(value.value.as_str());
            }
            args = rest;
        }
    }
    Some((directory, args))
}
