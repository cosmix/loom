//! The capsule's settings document, built from already-resolved inputs.
//!
//! Nothing here writes. The reads are `sandbox::build_settings` resolving
//! `allow_write` entries against the session's cwd, and
//! `claude::auth::session_sign_in`, which probes the login at most once per
//! process when a sign-in variable is held. The document
//! is `sandbox::build_settings`'s for the session's location, plus the plans
//! read, the session's scratch grant, the approved-permissions list, the
//! location and control-surface write denies
//! (`doc/plans/PLAN-loom-state-confinement.md`, sections 10 and 11), the
//! kind's hooks and, when the session holds an API key, its `apiKeyHelper`.

use anyhow::{Context, Result};
use serde_json::{json, Value};
use shell_escape::escape;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

use crate::fs::permissions::is_loom_guard_command;
use crate::hooks::{session_event_rules, HookEvent};
use crate::models::session::SessionType;
use crate::sandbox::control_surfaces::SessionDenies;
use crate::sandbox::settings::emit::{abs_rule, command_hook, hook_entry};
use crate::sandbox::settings::policy::add_api_key_helper;
use crate::sandbox::{MergedSandboxConfig, SettingsTarget};

mod web_tools;
use web_tools::web_opt_ins;

/// The relay hook every kind registers (PostToolUse, matcher `Bash`).
const RELAY_SCRIPT: &str = "loom-relay.sh";
/// The completion pin guard (PreToolUse); only the kinds that complete through it keep it.
const CONTROL_COMPLETE_GUARD: &str = "loom-control-complete";
/// The native worker pin guard (PreToolUse); only a Stage session relays worker control.
const CONTROL_SUBAGENTS_GUARD: &str = "loom-control-subagents";
/// Tools that run in the Claude Code process, not under the Bash sandbox: the
/// LSP plugins' servers index the worktree and can run its build scripts and
/// proc macros; RemoteTrigger starts work off the machine; CronCreate and
/// PushNotification act outside the session. Monitor and PowerShell run a
/// command that skips every guard hook matched on `Bash`, and nothing a session
/// is told to do needs them. They are bare tool names in `permissions.deny`
/// because `--disallowedTools` is variadic and would consume the positional
/// prompt (`build_claude_command`). The web tools are denied separately by
/// [`SESSION_WEB_DENIES`] unless the plan opts in, because planner sessions
/// share this list and some of them use the web tools. `SendMessage` and
/// `ListAgents` stay allowed: the launch wrapper exports
/// `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1` for every kind. `Workflow` is
/// denied unless [`CapsuleInputs::workflow_licensed`].
pub(crate) const SESSION_TOOL_DENIES: [&str; 6] = [
    "LSP",
    "RemoteTrigger",
    "CronCreate",
    "PushNotification",
    "Monitor",
    "PowerShell",
];
/// The web tools, which run in the Claude Code process outside the Bash
/// sandbox: each is denied in a launched session unless the stage's network
/// section opts in (`web_tools::web_opt_ins`).
pub(crate) const SESSION_WEB_DENIES: [&str; 2] = ["WebFetch", "WebSearch"];
pub(crate) const WORKFLOW_TOOL: &str = "Workflow";

/// Everything [`capsule_settings`] reads.
pub(super) struct CapsuleInputs<'a> {
    pub kind: SessionType,
    /// The stage's merged, path-expanded sandbox config.
    pub sandbox: &'a MergedSandboxConfig,
    /// Whether the session runs in a stage worktree rather than the checkout.
    pub worktree_rooted: bool,
    /// The session's working directory, absolute: `allow_write` entries
    /// inside it are dropped (`sandbox::SettingsTarget::cwd`).
    pub cwd: &'a Path,
    /// The canonical state root (`.loom/work`).
    pub state_root: &'a Path,
    pub repo_root: &'a Path,
    /// The verified loom hooks directory every script registration runs from.
    pub hooks_dir: &'a Path,
    /// The accepted loom binary every built-in guard registration runs.
    pub loom_bin: &'a Path,
    /// `<scratch_root>/<session-id>`, absolute.
    pub scratch_dir: &'a Path,
    /// Approved rules, already filtered for control surfaces.
    pub approved: &'a [String],
    /// The checkout's `.claude/settings.local.json`, when it has one.
    pub checkout_settings: Option<&'a Value>,
    /// The location and control-surface write denies, both layers.
    pub denies: &'a SessionDenies,
    /// The first `python3` on the pinned hook PATH, the interpreter written
    /// for a Python hook command; `None` drops any such hook instead.
    pub python3: Option<&'a Path>,
    /// Every regular file directly in the hooks directory whose first line
    /// is a python shebang.
    pub python_hooks: &'a [PathBuf],
    /// The host's Unix sockets to hide, when the stage is granted every Unix
    /// socket (the `sandbox::host_sockets` scan); empty otherwise.
    pub hidden_sockets: &'a [String],
    /// Whether the session may use the Workflow tool: true only for the Stage
    /// session of an `ultracode: true` stage (`launch::workflow_licensed`).
    pub workflow_licensed: bool,
}

/// The `permissions.deny` entries: the Edit rules, then the tool-route denies,
/// then each web tool the stage did not opt in to.
fn capsule_deny_rules(inputs: &CapsuleInputs<'_>) -> Vec<String> {
    let mut rules = inputs.denies.edit.clone();
    rules.extend(SESSION_TOOL_DENIES.iter().map(|tool| (*tool).to_owned()));
    if !inputs.workflow_licensed {
        rules.push(WORKFLOW_TOOL.to_owned());
    }
    let [fetch, search] = SESSION_WEB_DENIES;
    let web = web_opt_ins(&inputs.sandbox.network);
    if web.fetch_rules.is_empty() {
        rules.push(fetch.to_owned());
    }
    if !web.search {
        rules.push(search.to_owned());
    }
    rules
}

/// Allow the web tools the stage opted in to: its covered `WebFetch` hosts,
/// and `WebSearch` when enabled.
fn add_web_allows(settings: &mut Value, inputs: &CapsuleInputs<'_>) {
    let web = web_opt_ins(&inputs.sandbox.network);
    let allow = ["permissions", "allow"];
    extend_strings(settings, &allow, &web.fetch_rules);
    if web.search {
        extend_strings(settings, &allow, &["WebSearch".to_owned()]);
    }
}

/// Build the session capsule from the stage's sandbox settings and the checkout's
/// deny rules. Add the plans read, scratch grant, approved permissions, write
/// and tool-route denies, hidden terminal histories and sockets, and kind-specific
/// hooks. The launch wrapper supplies the session environment.
pub(super) fn capsule_settings(inputs: &CapsuleInputs<'_>) -> Result<Value> {
    crate::sandbox::validate_config(inputs.sandbox)?;
    let no_checkout_settings = json!({});
    let mut settings = crate::sandbox::settings::build_settings(
        inputs.sandbox,
        &SettingsTarget {
            is_worktree: inputs.worktree_rooted,
            state_root: Some(utf8(inputs.state_root)?),
            existing: inputs.checkout_settings.unwrap_or(&no_checkout_settings),
            cwd: Some(inputs.cwd),
        },
    )?;
    // Every kind refuses bypass-permissions mode, whatever the stage's mode.
    let permissions = entry(&mut settings, "permissions", json!({}));
    *entry(permissions, "disableBypassPermissionsMode", Value::Null) = json!("disable");
    let plans = inputs
        .repo_root
        .join(crate::fs::docs_root::docs_root_for(inputs.repo_root)?.plans());
    let plans_read = abs_rule("Read", &plans, "/**")?;
    extend_strings(&mut settings, &["permissions", "allow"], &[plans_read]);
    add_scratch_grant(&mut settings, inputs.scratch_dir)?;
    extend_strings(&mut settings, &["permissions", "allow"], inputs.approved);
    add_web_allows(&mut settings, inputs);
    let denies = inputs.denies;
    let deny_write = ["sandbox", "filesystem", "denyWrite"];
    extend_strings(&mut settings, &deny_write, &denies.deny_write);
    let deny_rules = capsule_deny_rules(inputs);
    extend_strings(&mut settings, &["permissions", "deny"], &deny_rules);
    let deny_read = ["sandbox", "filesystem", "denyRead"];
    extend_strings(
        &mut settings,
        &deny_read,
        &[history_dir_denial(inputs.state_root)?],
    );
    extend_strings(&mut settings, &deny_read, inputs.hidden_sockets);
    settings["hooks"] = capsule_hooks(inputs);
    settings["hasTrustDialogAccepted"] = json!(true);
    add_api_key_helper(&mut settings, &crate::claude::auth::session_sign_in());
    Ok(settings)
}

/// The `denyRead` entry that hides the saved terminal histories
/// (`tmux::history_dir`) from the session's Bash. A history holds what some
/// stage's agent printed, and sessions share one user. The OS sandbox does not
/// bind the native Read, Grep and Glob tools; `loom-hooks/credential-guard.sh`
/// refuses those the directory for a session loom launched, and leaves the
/// operator's own session free to read a transcript. Spelled like the state-root
/// secrets beside it (`state_root::token_deny_paths`): the real state root, which
/// the worktree's `.loom/work` symlink resolves to, with the `//` of an absolute
/// path.
fn history_dir_denial(state_root: &Path) -> Result<String> {
    let dir = crate::orchestrator::terminal::tmux::history_dir(state_root);
    Ok(format!("/{}", utf8(&dir)?))
}

/// The session's own scratch directory, writable in both layers: the OS
/// sandbox takes the plain absolute path, the permission rule the `//`
/// absolute spelling (a single leading `/` is project-relative there).
fn add_scratch_grant(settings: &mut Value, scratch_dir: &Path) -> Result<()> {
    let dir = utf8(scratch_dir)?;
    let rule = abs_rule("Edit", scratch_dir, "/**")?;
    extend_strings(
        settings,
        &["sandbox", "filesystem", "allowWrite"],
        &[dir.to_string()],
    );
    extend_strings(settings, &["permissions", "allow"], &[rule]);
    Ok(())
}

/// The kind's `hooks` block: loom's global guard set for every kind (the
/// completion pin hook only for Stage, Contract and Knowledge, the native
/// worker pin hook only for Stage), every session hook event for those three,
/// the PostToolUse heartbeat for the others, SubagentStop for Merge (a
/// resolver's reviewer needs its round harvested), and the relay hook for
/// every kind.
fn capsule_hooks(inputs: &CapsuleInputs<'_>) -> Value {
    let (kind, hooks_dir) = (inputs.kind, inputs.hooks_dir);
    let completes_stages = matches!(
        kind,
        SessionType::Stage | SessionType::Contract | SessionType::Knowledge
    );
    let mut hooks = crate::fs::permissions::guard_hooks_config_with(
        &hooks_dir.display().to_string(),
        inputs.loom_bin,
    );
    if !completes_stages {
        drop_guard(&mut hooks, CONTROL_COMPLETE_GUARD);
    }
    if kind != SessionType::Stage {
        drop_guard(&mut hooks, CONTROL_SUBAGENTS_GUARD);
    }
    // SubagentStart comes with the global table above for every kind: a second
    // registration would write a second starts.jsonl row per agent id.
    let events: Vec<HookEvent> = if completes_stages {
        HookEvent::all()
            .iter()
            .copied()
            .filter(|event| *event != HookEvent::SubagentStart)
            .collect()
    } else if kind == SessionType::Merge {
        vec![HookEvent::PostToolUse, HookEvent::SubagentStop]
    } else {
        vec![HookEvent::PostToolUse]
    };
    for (event, rules) in session_event_rules(hooks_dir, &events) {
        if let Some(entries) = entry(&mut hooks, &event, json!([])).as_array_mut() {
            entries.extend(rules.into_iter().map(|rule| json!(rule)));
        }
    }
    let relay = hooks_dir.join(RELAY_SCRIPT);
    push_rule(
        &mut hooks,
        &HookEvent::PostToolUse.to_string(),
        "Bash",
        &relay,
    );
    with_interpreters(&mut hooks, inputs.python3, inputs.python_hooks);
    hooks
}

/// Remove every registration whose command runs the built-in guard `name`.
fn drop_guard(hooks: &mut Value, name: &str) {
    let tail = format!(" hook run {name}");
    let Some(events) = hooks.as_object_mut() else {
        return;
    };
    for entries in events.values_mut().filter_map(Value::as_array_mut) {
        entries.retain(|entry| {
            !entry["hooks"].as_array().is_some_and(|list| {
                list.iter()
                    .any(|hook| hook["command"].as_str().is_some_and(|c| c.ends_with(&tail)))
            })
        });
    }
}

fn push_rule(hooks: &mut Value, event: &str, matcher: &str, script: &Path) {
    let hook = command_hook(&escape(Cow::Owned(script.display().to_string())), None);
    if let Some(entries) = entry(hooks, event, json!([])).as_array_mut() {
        entries.push(hook_entry(Some(matcher), hook));
    }
}

/// Rewrite every hook script command, an already shell-quoted `<script>`, with the
/// interpreter that must run it, so no hook depends on a script's execute bit or its shebang's
/// interpreter lookup (a built-in guard runs the loom binary and stays as it is): `<python3> <script>` when `script` is one of
/// `python_hooks` and `python3` is `Some`, `/bin/bash <script>` for every
/// other hook. A python hook with no `python3` on the pinned hook PATH is
/// dropped instead of being run under the wrong interpreter, along with its
/// matcher entry once that entry's `hooks` array is left empty.
fn with_interpreters(hooks: &mut Value, python3: Option<&Path>, python_hooks: &[PathBuf]) {
    let Some(events) = hooks.as_object_mut() else {
        return;
    };
    for entries in events.values_mut().filter_map(Value::as_array_mut) {
        for entry in entries.iter_mut() {
            let Some(commands) = entry.get_mut("hooks").and_then(Value::as_array_mut) else {
                continue;
            };
            commands.retain_mut(|hook| rewrite_command(hook, python3, python_hooks));
        }
        entries.retain(|entry| {
            entry
                .get("hooks")
                .and_then(Value::as_array)
                .is_some_and(|list| !list.is_empty())
        });
    }
}

/// Rewrite one hook's `command` in place; `false` means drop it (an
/// unrecognized-interpreter python hook with no `python3` available).
fn rewrite_command(hook: &mut Value, python3: Option<&Path>, python_hooks: &[PathBuf]) -> bool {
    let Some(command) = hook["command"].as_str().map(str::to_owned) else {
        return true;
    };
    if is_loom_guard_command(&command) {
        return true;
    }
    if python_hooks
        .iter()
        .any(|script| escape(Cow::Owned(script.display().to_string())) == command)
    {
        return match python3 {
            Some(interpreter) => {
                hook["command"] = json!(format!(
                    "{} {command}",
                    escape(Cow::Owned(interpreter.display().to_string())),
                ));
                true
            }
            None => {
                tracing::warn!(
                    "dropping Python hook {command}: no python3 on the pinned hook PATH"
                );
                false
            }
        };
    }
    hook["command"] = json!(format!("/bin/bash {command}"));
    true
}

/// Append each of `items` not already present to the string array at `path`,
/// creating the objects and the array on the way.
fn extend_strings(settings: &mut Value, path: &[&str], items: &[String]) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };
    if items.is_empty() {
        return;
    }
    let mut node = settings;
    for key in parents {
        node = entry(node, key, json!({}));
    }
    let Some(array) = entry(node, last, json!([])).as_array_mut() else {
        return;
    };
    for item in items {
        if !array
            .iter()
            .any(|existing| existing.as_str() == Some(item.as_str()))
        {
            array.push(json!(item));
        }
    }
}

/// `node[key]`, inserting `default` when missing; `node` becomes an object
/// first if it is not one.
fn entry<'v>(node: &'v mut Value, key: &str, default: Value) -> &'v mut Value {
    if !node.is_object() {
        *node = json!({});
    }
    node.as_object_mut()
        .expect("just made an object")
        .entry(key)
        .or_insert(default)
}

fn utf8(path: &Path) -> Result<&str> {
    path.to_str()
        .with_context(|| format!("{} is not valid UTF-8", path.display()))
}
