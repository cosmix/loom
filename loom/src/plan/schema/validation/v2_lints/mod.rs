//! `loom plan verify` lints (DESIGN D4): commands a stage runs that cannot mean
//! what they say. A finding reports as an error on a v2 plan when it sets
//! `error_in_v2`, and as a structural warning otherwise (so `--strict` fails
//! on it either way).
//!
//! Every lint reads the plan and the repository and writes nothing: no cache,
//! no index, no build. Commands are lexed with `shell_lex`, and the scripts
//! nested in command substitutions and `sh -c` are scanned the same way
//! `criterion_hazards` scans them.

use std::path::Path;

use crate::plan::schema::{LoomMetadata, StageDefinition};

use super::criterion_hazards::{command_start, nested_scripts, MAX_NESTING};
use crate::parser::shell_lex::{lex, simple_commands, Word};

mod bookends;
mod contracts;
mod js_provision;
mod knowledge_check;
pub(crate) mod loom_subcommands;
mod network_probe;
mod oversized_stage;
mod regex_patterns;
mod registry_domains;
mod repo_hooks;
mod rust_filters;
mod sandbox_capability;
mod wiring_definition;

pub(in crate::plan::schema) use contracts::runs_full_suite;

/// What the lints read: the parsed plan, and the repository it runs against
/// when one could be resolved.
pub(crate) struct LintContext<'a> {
    pub metadata: &'a LoomMetadata,
    pub repo_root: Option<&'a Path>,
}

/// One lint result. `stage_id` is `None` for a plan-wide finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LintFinding {
    pub stage_id: Option<String>,
    pub message: String,
    /// `false` keeps the finding a warning in both plan versions.
    pub error_in_v2: bool,
}

impl LintFinding {
    fn in_stage(stage: &StageDefinition, message: String, error_in_v2: bool) -> Self {
        Self {
            stage_id: Some(stage.id.clone()),
            message,
            error_in_v2,
        }
    }
}

/// Run every lint over the plan (DESIGN D4's entry point; a new lint registers
/// here).
///
/// `notes` carries D4's "no base layer" note: when the Rust-filter lint finds
/// filters but no source-graph base layer to check them against, it skips
/// them and says so there (`plan verify`'s notes, which never count as
/// warnings), since a `LintFinding` cannot express a skipped check.
/// `sandbox_capability` notes there what a grant of every Unix socket leaves
/// reachable, which must not fail `--strict` either.
pub(crate) fn run(ctx: &LintContext<'_>, notes: &mut Vec<String>) -> Vec<LintFinding> {
    let mut out = Vec::new();
    loom_subcommands::check(ctx, &mut out);
    regex_patterns::check(ctx, &mut out);
    wiring_definition::check_definition_shaped(ctx, &mut out);
    notes.extend(sandbox_capability::check(ctx, &mut out));
    knowledge_check::check(ctx, &mut out);
    contracts::check(ctx, &mut out);
    bookends::check(ctx, &mut out);
    oversized_stage::check(ctx, &mut out);
    notes.extend(rust_filters::check(ctx, &mut out));
    registry_domains::check(ctx, &mut out);
    repo_hooks::check(ctx, &mut out);
    notes.extend(js_provision::check(ctx, &mut out));
    out
}

/// One command a stage runs, with the label its findings name it by.
struct StageCommand<'a> {
    kind: CommandKind<'a>,
    text: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CommandKind<'a> {
    Acceptance(usize),
    Setup(usize),
    Wiring(usize, &'a str),
    Before(usize),
    After(usize),
    DeadCode,
}

impl CommandKind<'_> {
    fn label(self) -> String {
        match self {
            Self::Acceptance(i) => format!("Acceptance criterion #{}", i + 1),
            Self::Setup(i) => format!("Setup command #{}", i + 1),
            Self::Wiring(i, name) => format!("Wiring test #{} '{name}'", i + 1),
            Self::Before(i) => format!("before_stage check #{}", i + 1),
            Self::After(i) => format!("after_stage check #{}", i + 1),
            Self::DeadCode => "dead_code_check command".to_string(),
        }
    }
}

impl<'a> StageCommand<'a> {
    fn new(kind: CommandKind<'a>, text: &'a str) -> Self {
        Self { kind, text }
    }

    /// `<label> `<command>` <problem>`, the shape `criterion_hazards` uses.
    fn describe(&self, problem: &str) -> String {
        format!("{} `{}` {problem}", self.kind.label(), self.text)
    }
}

/// Every command D4 scans: acceptance, setup, wiring tests, before/after-stage
/// checks and the dead-code check.
fn stage_commands(stage: &StageDefinition) -> Vec<StageCommand<'_>> {
    let acceptance = stage.acceptance.iter().enumerate().map(|(idx, criterion)| {
        StageCommand::new(CommandKind::Acceptance(idx), criterion.command())
    });
    let setup = stage
        .setup
        .iter()
        .enumerate()
        .map(|(idx, command)| StageCommand::new(CommandKind::Setup(idx), command));
    let wiring =
        stage.wiring_tests.iter().enumerate().map(|(idx, test)| {
            StageCommand::new(CommandKind::Wiring(idx, &test.name), &test.command)
        });
    let before = stage
        .before_stage
        .iter()
        .enumerate()
        .map(|(idx, check)| StageCommand::new(CommandKind::Before(idx), &check.command));
    let after = stage
        .after_stage
        .iter()
        .enumerate()
        .map(|(idx, check)| StageCommand::new(CommandKind::After(idx), &check.command));
    let dead_code = stage
        .dead_code_check
        .iter()
        .map(|check| StageCommand::new(CommandKind::DeadCode, &check.command));
    acceptance
        .chain(setup)
        .chain(wiring)
        .chain(before)
        .chain(after)
        .chain(dead_code)
        .collect()
}

/// Which restrictions a stage command runs under, as far as the lints care.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CommandPolicy {
    /// `run_before_stage_checks` always uses the default confined runner on
    /// the pristine worktree, with the network denied and before any
    /// `provision` entry, whatever the stage's sandbox or confinement says.
    BeforeStage,
    /// `run_after_checks` at a resolved `confined`: the confined runner, with
    /// the network denied.
    AfterStageConfined,
    /// Not confined, with the stage's effective sandbox disabled.
    Unsandboxed,
    /// Governed by the stage's effective sandbox and its domains.
    Session,
    /// The confined completion runner, with no network whatever the session
    /// may reach, independent of the stage's sandbox.
    Confined,
}

impl CommandPolicy {
    /// Whether a registry or network command depends on the stage's domains
    /// or a confined runner; only an unsandboxed command depends on neither.
    fn lints_network(self) -> bool {
        self != Self::Unsandboxed
    }

    /// Whether the command runs in a confined runner, which denies the network.
    fn network_denied(self) -> bool {
        matches!(
            self,
            Self::BeforeStage | Self::AfterStageConfined | Self::Confined
        )
    }

    /// Whether a network command this policy cannot serve is an error, given
    /// whether the session rule alone refuses it. Plans that verified before
    /// these phases were modelled keep verifying, with a warning: every
    /// before-stage finding, and an after-stage one the session rule let through.
    fn network_refusal_is_error(self, session_refused: bool) -> bool {
        match self {
            Self::BeforeStage => false,
            Self::AfterStageConfined => session_refused,
            Self::Unsandboxed | Self::Session | Self::Confined => true,
        }
    }
}

fn command_policy(
    ctx: &LintContext<'_>,
    stage: &StageDefinition,
    command: &StageCommand<'_>,
) -> CommandPolicy {
    use crate::plan::schema::CommandConfinement;
    if matches!(command.kind, CommandKind::Before(_)) {
        return CommandPolicy::BeforeStage;
    }
    let confinement = stage
        .sandbox
        .command_confinement
        .unwrap_or(ctx.metadata.loom.sandbox.command_confinement);
    if confinement == CommandConfinement::Confined {
        return match command.kind {
            CommandKind::After(_) => CommandPolicy::AfterStageConfined,
            _ => CommandPolicy::Confined,
        };
    }
    if stage
        .sandbox
        .enabled
        .unwrap_or(ctx.metadata.loom.sandbox.enabled)
    {
        CommandPolicy::Session
    } else {
        CommandPolicy::Unsandboxed
    }
}

/// Call `visit` with each stage command and the argv (past assignments and
/// wrappers) of every simple command it runs.
fn visit_stage_argvs(stage: &StageDefinition, visit: &mut dyn FnMut(&StageCommand<'_>, &[&Word])) {
    for command in stage_commands(stage) {
        visit_argvs(command.text, 0, &mut |argv| visit(&command, argv));
    }
}

/// Call `visit` with the argv (past assignments and wrappers) of every simple
/// command `script` runs, nested `sh -c` scripts and substitutions included.
/// `v2_fields::provision_installs` reads provision commands through it too.
pub(super) fn visit_argvs(script: &str, depth: usize, visit: &mut dyn FnMut(&[&Word])) {
    let tokens = lex(script);
    for simple in simple_commands(&tokens) {
        let argv = &simple.words[command_start(&simple.words)..];
        if !argv.is_empty() {
            visit(argv);
        }
        if depth < MAX_NESTING {
            for nested in nested_scripts(&simple) {
                visit_argvs(&nested, depth + 1, visit);
            }
        }
    }
}

/// Whether `argv` runs `loom` (or a path ending in `/loom`).
fn runs_loom(argv: &[&Word]) -> bool {
    argv.first()
        .is_some_and(|word| word.command_name() == "loom")
}

/// Whether `stage` lists a `files`/`artifacts` entry that could create or
/// touch a path under `dir` (a `/`-separated path). Matched the same way
/// `rust_filters::stage_could_create` matches a Rust module's directory
/// against `files`/`artifacts` globs: a literal path at or under `dir`, or a
/// glob whose literal prefix reaches into (or past) it.
pub(super) fn stage_touches_dir(stage: &StageDefinition, dir: &str) -> bool {
    stage
        .files
        .iter()
        .chain(&stage.artifacts)
        .any(|entry| entry_touches_dir(&stage.working_dir, entry, dir))
}

fn entry_touches_dir(working_dir: &str, entry: &str, dir: &str) -> bool {
    let (entry, literal) = split_glob_entry(entry);
    let partial_component = literal.len() < entry.len() && !literal.ends_with('/');
    let path = std::path::Path::new(working_dir).join(literal);
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            std::path::Component::Normal(part) => {
                let Some(part) = part.to_str() else {
                    return false;
                };
                parts.push(part);
            }
            std::path::Component::CurDir => {}
            _ => return false,
        }
    }
    let literal = parts.join("/");
    // A glob with no literal prefix (`**`, `*`, `**/*.rs`) can create a path
    // anywhere, so it is an ancestor of every directory.
    if literal.is_empty() {
        return true;
    }
    literal == dir
        || literal.starts_with(&format!("{dir}/"))
        || dir.starts_with(&format!("{literal}/"))
        // The first wildcard may complete a directory component, as in
        // `src/cl*/**`. Conservatively count any compatible literal prefix.
        || (partial_component && dir.starts_with(&literal))
}

/// Split a `files:`/`artifacts:` entry into (the entry without a leading
/// `./`, its literal prefix before the first `*`, `?` or `[`).
pub(super) fn split_glob_entry(entry: &str) -> (&str, &str) {
    let entry = entry.trim_start_matches("./");
    let glob_start = entry.find(['*', '?', '[']).unwrap_or(entry.len());
    (entry, &entry[..glob_start])
}

/// Whether the literal (non-glob) part of a `files:`/`artifacts:` entry names
/// `dir` exactly, lies under it, or has `dir` as a trailing or interior path
/// component. Shared with `rust_filters::names_module_dir`'s module-file-shape
/// check; `entry_touches_dir` above adds one clause on top (the entry's
/// literal is a strict ancestor of `dir`) that `rust_filters` deliberately
/// omits — a bare literal path there names an exact file, not every module
/// nested arbitrarily far beneath it.
pub(super) fn literal_names_or_nests_under(literal: &str, dir: &str) -> bool {
    let boundary = format!("{dir}/");
    literal == dir
        || literal.starts_with(&boundary)
        || literal.ends_with(&format!("/{dir}"))
        || literal.contains(&format!("/{boundary}"))
}
