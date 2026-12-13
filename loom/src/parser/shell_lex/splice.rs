//! The scripts a command runs from its own words: `env -S` strings and the
//! script word of a shell's `-c` flag.

use super::{Command, Word};

const SHELLS: &[&str] = &["sh", "bash", "zsh", "dash", "ksh"];

/// The scripts a command runs from its own words, each with the index of the
/// word holding it, in source order: every `env -S` string, and the script
/// word of a shell's first `-c` flag.
pub(super) fn splice_payloads(command: &Command) -> Vec<(usize, String)> {
    let mut payloads: Vec<(usize, String)> = command
        .split_strings()
        .into_iter()
        .map(|(index, script)| (index, script.to_string()))
        .collect();
    payloads.extend(shell_payload(command).map(|(index, word)| (index, word.value.clone())));
    payloads.sort_by_key(|(index, _)| *index);
    payloads
}

/// The script word of a shell's first `-c` flag (`-c`, `-lc`, `-xc`), with
/// its index in the command's words.
fn shell_payload(command: &Command) -> Option<(usize, &Word)> {
    let effective = command.effective();
    if !SHELLS.contains(&effective.first()?.command_name()) {
        return None;
    }
    let flag = effective
        .iter()
        .skip(1)
        .position(|word| is_c_flag(&word.value))?;
    let index = command.words.len() - effective.len() + 1 + flag + 1;
    command.words.get(index).map(|word| (index, word))
}

fn is_c_flag(value: &str) -> bool {
    value
        .strip_prefix('-')
        .and_then(|rest| rest.strip_suffix('c'))
        .is_some_and(|middle| middle.chars().all(|c| c.is_ascii_alphabetic()))
}
