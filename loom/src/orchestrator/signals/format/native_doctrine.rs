//! Lane-neutral native worker doctrine shared by the Codex and agy
//! Implementers sections. A [`NativeLane`] supplies the names and the pieces
//! that differ; everything else is rendered here from one text.
//!
//! The templates use `{name}`, `{upper}`, `{provider}` and `{plugin_rule}` tokens,
//! replaced by [`subst`]; any other brace is literal.

use crate::models::stage::Implementers;

/// What differs between the native lanes.
pub(super) struct NativeLane {
    /// Prose name: "Codex" or "agy".
    pub(super) name: &'static str,
    /// Bullet-label name: "CODEX" or "AGY".
    pub(super) upper: &'static str,
    /// The provider word of a worker selector: "codex" or "agy".
    pub(super) provider: &'static str,
    /// Text that follows the first sentence of the daemon bullet; Codex forbids the plugin's rescue agent, agy has "".
    pub(super) plugin_rule: &'static str,
}

fn subst(template: &str, lane: &NativeLane) -> String {
    template
        .replace("{name}", lane.name)
        .replace("{upper}", lane.upper)
        .replace("{provider}", lane.provider)
        .replace("{plugin_rule}", lane.plugin_rule)
}

/// Push the whole native-lane doctrine after the section heading.
pub(super) fn push_native_doctrine(
    content: &mut String,
    implementers: &Implementers,
    lane: &NativeLane,
) {
    content.push_str(&format!(
        "Implementation lanes licensed for this stage: {implementers}.\n"
    ));
    content.push_str(&subst(NATIVE_UNITS, lane));
}

/// Push the fallback doctrine used when a native lane is licensed but unavailable.
pub(super) fn push_unavailable_fallback(content: &mut String, provider: &str, reason: &str) {
    content.push_str(&format!(
        "This stage lists {provider} in `implementers`, but the lane is UNAVAILABLE on this machine.\n\
         The daemon starts a first attempt of each {provider} unit on another licensed provider that can take it, else on Claude at the equivalent rung; a retried unit goes straight to Claude. A unit waits while Claude has no room; you change nothing.\n"
    ));
    if !reason.is_empty() {
        content.push_str(&format!("Reason: {reason}\n"));
    }
}

const NATIVE_UNITS: &str = concat!(
    "- THE DAEMON STARTS EVERY {upper} UNIT. Each {name} unit of this stage starts from the stage's unit queue, on the lane its unit names. {plugin_rule}You never start one and never choose its model, effort or number of workers; `loom subagents watch --queue` names only the Claude units you spawn.\n",
    "- A unit whose own attempt fails its check is queued again one rung up on {name}'s own ladder. A first attempt moves to another licensed provider when {name} has no room or shows the shift signal; a later one waits for room there, and leaves only if the lane is unavailable. A failure at the top rung is queued by the daemon as a lead entry on Claude opus, and only if that fails does the watch report it exhausted (exit 8). A lead entry has no higher rung: its own failure exhausts it. A failing check that names another unit's file queues a lead.\n",
    "- A FIX OF {upper} WORK GOES TO A CLAUDE WORKER: a review finding or a gate failure in code a unit of {name} wrote is fixed by a Claude worker. Write one brief, a file inside the stage worktree of at most 262144 bytes, and run `loom subagents start --unit-id <unit-id> --brief <absolute brief path>` alone in its own Bash call (`--mechanical` when every finding is mechanical; `--check <command>` once per command that proves the fix).\n",
    "- INSPECT a unit with `loom subagents status --worker {provider}:<unit-id>` (a one-shot diagnostic) and `loom subagents result --worker {provider}:<unit-id>` (its final report; `--full` for the whole text, `--json` for a record). A worker whose processes could not be proven stopped is NEVER success: it may still be writing. Do not restart that unit; inspect the worktree and ask the operator to run `loom subagents release`.\n",
    "- STEER OR STOP a running worker by its invocation id, each command ALONE in its own Bash call, then read the verdict with `loom request status <id> --wait 90` in another:\n",
    "  `loom subagents message --worker {provider}:<unit-id> --invocation <invocation id> --delivery steer|next-turn --message-id <message-id> --text <text>`\n",
    "  (`--file <path>` for a longer text; at most 16384 bytes; `steer` reaches the running turn, `next-turn` waits for it to end; repeat a message only with the identical id and text; ledger line `message <message-id> accepted for <invocation id>`), and\n",
    "  `loom subagents cancel --worker {provider}:<unit-id> --invocation <invocation id> --reason <text>`\n",
    "  (ledger line `cancel requested for <invocation id>`). Both are refused for an invocation that is not the unit's running one.\n",
    "- SUBAGENTS OF A {name} WORKER are switched on only while a probe of {name} has passed on this installation (the daemon runs it at {name}'s first unit; the user can run it by hand outside a stage with `loom subagents probe --provider {provider}`): `loom subagents status --worker {provider}:<unit-id>` shows the state and, when off, the reason. A program that cannot switch its subagents off may still use them then, counted in the unit's total. What a worker's subagents wrote is reviewed with the unit, and their tokens are counted with its.\n",
    "- BLAST RADIUS: {name} workers get no git and no `.loom/`; the read-only `.git` enforces it. While any worker of the stage runs, or its processes could not be proven stopped, `loom stage reset`, `loom stage retry` (even with `--force`), `loom stage skip`, `loom stage commit`, `loom check` and `loom stage complete` are refused, naming the worker: cancel it and wait for its terminal record first.\n",
    "- VERIFICATION NEVER GOES TO {upper}: {provider} subagents implement and report, never verify, commit, or run `loom stage complete`. The gate is the stage's gate, which the daemon starts when the last worker returns (integration-verify keeps its own gate); YOU own the six-dimension review and commit at the end of the stage through `loom stage commit` - never take a {provider} agent's word its own work is correct, and never have {provider} review its own output.\n\n",
);
