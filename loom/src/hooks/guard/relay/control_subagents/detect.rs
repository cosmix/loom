//! Distinguish worker command attempts from quoted mentions.

use std::sync::LazyLock;

use regex::Regex;

use crate::hooks::guard::context::Context;
use crate::hooks::guard::verdict::Unparsed;
use crate::parser::shell_lex::{Command, Parsed, Terminator};

pub(super) struct Attempt {
    binary: String,
    prefix: Option<String>,
    assignment: bool,
    shell_wrapper: bool,
    separator: bool,
}

pub(super) fn worker_command(ctx: &Context, raw: &str) -> Result<Option<Attempt>, Unparsed> {
    // `Context::parse` drops NUL, so a NUL inside the spelling still reads as
    // a worker attempt. The exact grammar sees the original bytes and
    // refuses them.
    match ctx.parse() {
        Ok(parsed) => Ok(find_worker(parsed, raw)),
        Err(error) => {
            let lower = raw.replace('\0', "").to_ascii_lowercase();
            if lower.contains("loom") && lower.contains("subagents") && is_worker_verb(&lower) {
                Err(error)
            } else {
                Ok(None)
            }
        }
    }
}

fn find_worker(parsed: &Parsed, raw: &str) -> Option<Attempt> {
    let mut shell_wrapper = false;
    for command in &parsed.commands {
        shell_wrapper |= is_shell_wrapper(command);
        let effective = command.effective();
        let [binary, subagents, verb, ..] = effective else {
            continue;
        };
        // The raw grammar checks the binary spelling after detection, so
        // variable, relative and alternate binary paths still reach the guard.
        if subagents.value.eq_ignore_ascii_case("subagents") && is_worker_verb(&verb.value) {
            let prefix = command.words[..command.words.len() - effective.len()]
                .iter()
                .find(|word| word.assignment_name().is_none());
            return Some(Attempt {
                binary: binary.value.clone(),
                prefix: prefix.map(|word| word.value.clone()),
                assignment: command.words[0].assignment_name().is_some(),
                shell_wrapper,
                separator: parsed
                    .commands
                    .iter()
                    .any(|command| has_separator(command, raw)),
            });
        }
    }
    None
}

fn is_worker_verb(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    ["start", "message", "cancel"]
        .iter()
        .any(|verb| value.contains(verb))
}

fn is_shell_wrapper(command: &Command) -> bool {
    matches!(
        command.program(),
        Some("sh" | "bash" | "zsh" | "dash" | "ksh")
    ) && command.args().iter().any(|word| {
        word.value
            .strip_prefix('-')
            .and_then(|rest| rest.strip_suffix('c'))
            .is_some_and(|flags| flags.bytes().all(|byte| byte.is_ascii_alphabetic()))
    })
}

fn has_separator(command: &Command, raw: &str) -> bool {
    command.terminator != Terminator::End
        || command.depth > 0
        || match command.redirects.as_slice() {
            [] => false,
            [redirect] => {
                !raw.ends_with(" 2>&1")
                    || redirect.op != ">&"
                    || redirect.fd != Some(2)
                    || !redirect.target.as_ref().is_some_and(|word| word.raw == "1")
            }
            _ => true,
        }
}

impl Attempt {
    pub(super) fn rejection_reason(&self, raw: &str, trusted: &str) -> Option<String> {
        static HEREDOC: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(^|[^<])<<-?[[:space:]]*[A-Za-z_]").unwrap());
        let reason = if HEREDOC.is_match(raw) {
            "a heredoc is not allowed"
        } else if self.shell_wrapper {
            "a shell -c wrapper is not allowed"
        } else if self.prefix.as_deref().is_some_and(|prefix| {
            prefix
                .rsplit('/')
                .next()
                .is_some_and(|base| base.eq_ignore_ascii_case("env"))
        }) {
            "an env wrapper is not allowed"
        } else if self.assignment {
            "a NAME=value prefix is not allowed"
        } else if let Some(prefix) = &self.prefix {
            return Some(format!(
                "a wrapper or shell keyword ({prefix}) before loom is not allowed"
            ));
        } else if self.separator {
            "pipelines, separators, redirections other than one trailing 2>&1, backgrounding, and newlines are not allowed"
        } else if self.binary.contains('$') {
            "a variable binary path is not allowed"
        } else if self.binary != "loom" && !self.binary.starts_with('/') {
            "a relative loom path is not allowed"
        } else if self.binary.starts_with('/') && self.binary != trusted {
            "a symlink or other binary is not allowed"
        } else {
            return None;
        };
        Some(reason.into())
    }
}
