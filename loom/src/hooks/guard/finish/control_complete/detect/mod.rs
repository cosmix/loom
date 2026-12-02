use std::sync::LazyLock;

use regex::Regex;

use crate::parser::shell_lex::{Parsed, Terminator, Word};

#[derive(Default)]
pub(super) struct Attempt {
    binary: String,
    id: String,
    argc: usize,
    pub(super) shell: bool,
    pub(super) separator: bool,
    env: bool,
    assignment: bool,
}

impl Attempt {
    pub(super) fn interpreter() -> Self {
        Self {
            shell: true,
            ..Self::default()
        }
    }

    pub(super) fn rejection_reason(&self, raw: &str, trusted: &str, stage: &str) -> &'static str {
        static UNQUOTED: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(^|[^<])<<-?[[:space:]]*[A-Za-z_]").expect("unquoted heredoc opener")
        });
        if UNQUOTED.is_match(raw) {
            "an unquoted heredoc delimiter expands $(...) in its body; quote the delimiter: <<'EOF'"
        } else if self.shell {
            "a shell -c wrapper is not allowed"
        } else if self.env {
            "an env wrapper is not allowed"
        } else if self.assignment {
            "a NAME=value prefix is not allowed"
        } else if self.separator {
            "pipelines, separators, redirections, backgrounding, and newlines are not allowed"
        } else if self.binary.contains('$') {
            "a variable binary path is not allowed"
        } else if !self.binary.starts_with('/') {
            "a relative loom path is not allowed"
        } else if self.binary != trusted {
            "a symlink or other binary is not allowed"
        } else if self.argc != 4 || self.id != stage {
            "extra flags, arguments, or a different stage id are not allowed"
        } else {
            "quoted, concatenated, escaped, or line-spliced command bytes are not allowed"
        }
    }
}

pub(super) fn after_assignments(words: &[Word]) -> &[Word] {
    words
        .iter()
        .position(|word| word.assignment_name().is_none())
        .map_or(&[], |first| &words[first..])
}

fn after_env_options(mut words: &[Word]) -> &[Word] {
    while let Some(word) = words.first() {
        let count = match word.value.as_str() {
            "-u" | "--unset" => 2,
            "-i" | "--ignore-environment" | "--" => 1,
            option if option.starts_with("--unset=") || word.assignment_name().is_some() => 1,
            _ => break,
        };
        words = words.get(count..).unwrap_or_default();
    }
    words
}

pub(super) fn completion(parsed: &Parsed) -> Option<Attempt> {
    let separator = parsed.commands.len() > 1
        || parsed
            .commands
            .iter()
            .any(|command| !command.redirects.is_empty() || command.terminator != Terminator::End);
    let mut shell = false;
    for command in &parsed.commands {
        let words = after_assignments(&command.words);
        let Some((first, rest)) = words.split_first() else {
            continue;
        };
        let base = first.command_name().to_ascii_lowercase();
        if matches!(base.as_str(), "sh" | "bash" | "zsh")
            && rest
                .iter()
                .any(|word| matches!(word.value.as_str(), "-c" | "-lc" | "-cl"))
        {
            shell = true;
        }
        let env = base == "env";
        let args = if env { after_env_options(rest) } else { words };
        if let [binary, stage, verb, extra @ ..] = args {
            if stage.value.eq_ignore_ascii_case("stage")
                && verb.value.to_ascii_lowercase().contains("complete")
            {
                return Some(Attempt {
                    binary: binary.raw.clone(),
                    id: extra
                        .first()
                        .map_or_else(String::new, |word| word.value.clone()),
                    argc: args.len(),
                    shell,
                    separator,
                    env,
                    assignment: words.len() != command.words.len(),
                });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests;
