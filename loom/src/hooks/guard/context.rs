//! What a guard sees: the payload, the environment, the parsed command and
//! who is calling.

use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Stdio};

use serde_json::Value;

use super::identity;
use super::verdict::Unparsed;
use crate::parser::shell_lex::{parse, ParseError, Parsed};

/// Who the payload says is calling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AgentVerdict {
    Main,
    Subagent,
    Unknown,
}

/// Whether `LOOM_MAIN_AGENT_PID` is an ancestor of the hook process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ancestry {
    Yes,
    No,
    /// No process information exists here.
    Unknown,
}

type EnvLookup<'e> = Box<dyn Fn(&str) -> Option<String> + 'e>;

/// One hook call.
pub(crate) struct Context<'e> {
    env: EnvLookup<'e>,
    payload: Value,
    command: Option<String>,
    process_dir: Option<PathBuf>,
    parsed: OnceCell<Result<Parsed, ParseError>>,
    ancestry: OnceCell<Ancestry>,
    live_session: OnceCell<bool>,
    subagent: OnceCell<bool>,
}

impl<'e> Context<'e> {
    pub(super) fn new(env: EnvLookup<'e>, payload: Value, process_dir: Option<PathBuf>) -> Self {
        // Bash drops NUL bytes when it reads a script, so `lo\0om` runs
        // `loom`: every guard, raw-text prefilters included, reads the
        // command without them.
        let command = payload["tool_input"]["command"]
            .as_str()
            .map(|text| text.replace('\0', ""))
            .filter(|text| !text.is_empty());
        Context {
            env,
            payload,
            command,
            process_dir,
            parsed: OnceCell::new(),
            ancestry: OnceCell::new(),
            live_session: OnceCell::new(),
            subagent: OnceCell::new(),
        }
    }

    /// The environment variable `name`; unset or empty is `None`.
    pub(crate) fn var(&self, name: &str) -> Option<String> {
        (self.env)(name).filter(|value| !value.is_empty())
    }

    pub(crate) fn tool_name(&self) -> &str {
        self.payload_str("tool_name").unwrap_or("")
    }

    /// `tool_input.command` without NUL bytes, when a non-empty string.
    pub(crate) fn command(&self) -> Option<&str> {
        self.command.as_deref()
    }

    /// `tool_input.command` exactly as sent, NUL bytes included, when a
    /// non-empty string: only for an exact-spelling check that refuses
    /// them. Every other reader takes `Context::command`.
    pub(crate) fn raw_command(&self) -> Option<&str> {
        self.tool_input()["command"]
            .as_str()
            .filter(|s| !s.is_empty())
    }

    /// The Grep tool's `tool_input.pattern`, when the call is a Grep call
    /// with a non-empty string pattern.
    pub(crate) fn grep_pattern(&self) -> Option<&str> {
        if self.tool_name() != "Grep" {
            return None;
        }
        self.tool_input()["pattern"]
            .as_str()
            .filter(|s| !s.is_empty())
    }

    /// The payload's `cwd` text, unnormalised.
    pub(crate) fn cwd(&self) -> Option<&str> {
        self.payload_str("cwd")
    }

    /// The hook process's working directory, physical.
    pub(crate) fn process_dir(&self) -> Option<&Path> {
        self.process_dir.as_deref()
    }

    pub(crate) fn session_id(&self) -> Option<&str> {
        self.payload_str("session_id")
    }

    pub(crate) fn tool_use_id(&self) -> Option<&str> {
        self.payload_str("tool_use_id")
    }

    pub(crate) fn tool_input(&self) -> &Value {
        &self.payload["tool_input"]
    }

    pub(crate) fn payload(&self) -> &Value {
        &self.payload
    }

    pub(crate) fn run_in_background(&self) -> bool {
        self.tool_input()["run_in_background"].as_bool() == Some(true)
    }

    /// `Context::command`, parsed once. Call it after the guard's activity
    /// gates: an error blocks the call as unparsed.
    pub(crate) fn parse(&self) -> Result<&Parsed, Unparsed> {
        self.parsed
            .get_or_init(|| parse(self.command().unwrap_or("")))
            .as_ref()
            .map_err(|_| Unparsed)
    }

    /// Why `Context::parse` failed, once it has.
    pub(super) fn parse_error(&self) -> Option<&ParseError> {
        self.parsed.get()?.as_ref().err()
    }

    pub(crate) fn agent_verdict(&self) -> AgentVerdict {
        identity::payload_verdict(&self.payload)
    }

    pub(crate) fn main_agent_ancestry(&self) -> Ancestry {
        *self
            .ancestry
            .get_or_init(|| identity::main_agent_ancestry(self))
    }

    /// Whether the hook runs inside a live loom session: the main agent pid is
    /// an ancestor, or ancestry is unknowable and the pid is signalable.
    pub(crate) fn in_live_session(&self) -> bool {
        *self
            .live_session
            .get_or_init(|| match self.main_agent_ancestry() {
                Ancestry::Yes => true,
                Ancestry::No => false,
                Ancestry::Unknown => identity::main_pid_signalable(self),
            })
    }

    /// Whether a subagent is calling, inside a live loom session.
    pub(crate) fn is_subagent(&self) -> bool {
        *self.subagent.get_or_init(|| {
            self.in_live_session()
                && match self.agent_verdict() {
                    AgentVerdict::Subagent => true,
                    AgentVerdict::Main => false,
                    AgentVerdict::Unknown => identity::process_tree_says_subagent(self),
                }
        })
    }

    /// The PATH hooks resolve programs on: `LOOM_HOOK_PATH`, else `PATH`.
    /// Hooks run outside the sandbox, so a directory the session planted on
    /// its own PATH must not supply a program when loom pinned one.
    pub(crate) fn hook_path(&self) -> String {
        self.var("LOOM_HOOK_PATH")
            .or_else(|| self.var("PATH"))
            .unwrap_or_default()
    }

    /// `name` resolved on `Context::hook_path`'s absolute entries; a name
    /// holding `/` only when it is an absolute executable file.
    pub(crate) fn find_program(&self, name: &str) -> Option<PathBuf> {
        if name.contains('/') {
            let path = Path::new(name);
            return (path.is_absolute() && is_executable_file(path)).then(|| path.to_path_buf());
        }
        let hook_path = self.hook_path();
        let absolute = std::env::split_paths(&hook_path).filter(|dir| dir.is_absolute());
        let search = std::env::join_paths(absolute).ok()?;
        if search.is_empty() {
            return None;
        }
        which::which_in(name, Some(search), "/").ok()
    }

    /// A process for `Context::find_program(name)` with `PATH` set to the
    /// hook PATH and stdin null.
    pub(crate) fn command_for(&self, name: &str) -> Option<Process> {
        let program = self.find_program(name)?;
        let mut process = Process::new(program);
        process.env("PATH", self.hook_path()).stdin(Stdio::null());
        Some(process)
    }

    fn payload_str(&self, key: &str) -> Option<&str> {
        self.payload[key].as_str().filter(|s| !s.is_empty())
    }
}

fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
impl Context<'static> {
    /// A context over a fixed environment; nothing reads the process's own.
    pub(crate) fn for_test(env: &[(&str, &str)], payload: Value) -> Self {
        let vars: std::collections::HashMap<String, String> = env
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect();
        Context::new(Box::new(move |key| vars.get(key).cloned()), payload, None)
    }

    pub(crate) fn with_subagent(mut self, subagent: bool) -> Self {
        self.subagent = OnceCell::from(subagent);
        self
    }

    /// Fix the live-session answer; the ancestry follows it unless
    /// `Context::with_ancestry` fixed it.
    pub(crate) fn with_live_session(mut self, live: bool) -> Self {
        self.live_session = OnceCell::from(live);
        if self.ancestry.get().is_none() {
            self.ancestry = OnceCell::from(if live { Ancestry::Yes } else { Ancestry::No });
        }
        self
    }

    pub(crate) fn with_ancestry(mut self, ancestry: Ancestry) -> Self {
        self.ancestry = OnceCell::from(ancestry);
        self
    }

    pub(crate) fn with_process_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.process_dir = Some(dir.into());
        self
    }
}
