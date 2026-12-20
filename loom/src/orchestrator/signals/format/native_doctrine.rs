//! Lane-neutral native worker doctrine shared by the Codex and agy
//! Implementers sections. A [`NativeLane`] supplies the names and the pieces
//! that differ; everything else is rendered here from one text.
//!
//! The templates use `{name}`, `{upper}`, `{provider}`, `{effort}` and `{plugin_rule}` tokens,
//! replaced by [`subst`]; any other brace is literal.

use crate::models::stage::Implementers;

/// What differs between the native lanes.
pub(super) struct NativeLane {
    /// Prose name: "Codex" or "agy".
    pub(super) name: &'static str,
    /// Bullet-label name: "CODEX" or "AGY".
    pub(super) upper: &'static str,
    /// `--provider` value and worker selector prefix: "codex" or "agy".
    pub(super) provider: &'static str,
    /// Default `--effort` in the START line.
    pub(super) effort: &'static str,
    /// Text after the lane statement; Codex forbids the plugin's rescue agent, agy has "".
    pub(super) plugin_rule: &'static str,
    /// Mixed-list or single-lane routing text, after the licensed-lanes line.
    pub(super) push_intro: fn(&mut String, &Implementers),
    /// One `--model` line per tier, closing the START bullet.
    pub(super) push_model_lines: fn(&mut String),
    /// Unit sizing, starting mid-line and ending with a space before the deadline text.
    pub(super) push_unit_size: fn(&mut String),
    /// The navigation-kit bullet and the head of the blast-radius bullet.
    pub(super) push_kit_and_blast: fn(&mut String),
    /// The lane-scope bullet head, ending at a line break.
    pub(super) push_scope_head: fn(&mut String),
}

fn subst(template: &str, lane: &NativeLane) -> String {
    template
        .replace("{name}", lane.name)
        .replace("{upper}", lane.upper)
        .replace("{provider}", lane.provider)
        .replace("{effort}", lane.effort)
        .replace("{plugin_rule}", lane.plugin_rule)
}

fn push(content: &mut String, template: &str, lane: &NativeLane) {
    content.push_str(&subst(template, lane));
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
    (lane.push_intro)(content, implementers);
    push(content, EXPLORATION_AND_CLOSE, lane);
    push_start_bullets(content, lane);
    push_wait_bullet(content, lane);
    push(content, HARVEST_AND_STEER, lane);
    push_sizing_bullets(content, lane);
    push(content, BRIEF_BULLET, lane);
    (lane.push_kit_and_blast)(content);
    content.push_str(BLAST_TAIL);
    (lane.push_scope_head)(content);
    push(content, SCOPE_TAIL, lane);
    push(content, VERIFICATION_BULLET, lane);
}

/// Push the fallback doctrine used when a native lane is licensed but unavailable.
pub(super) fn push_unavailable_fallback(
    content: &mut String,
    provider: &str,
    light: &str,
    heavy: &str,
    reason: &str,
) {
    content.push_str(&format!(
        "This stage lists {provider} in `implementers`, but the lane is UNAVAILABLE on this machine.\n\
         Route {light}- and\n\
         {heavy}-tier work (implementation, integration tests, substantial units) to\n\
         sonnet (`loom-software-engineer`) and boilerplate, scaffolding and simple unit tests\n\
         to haiku (`loom-software-developer`).\n"
    ));
    if !reason.is_empty() {
        content.push_str(&format!("Reason: {reason}\n"));
    }
}

fn push_start_bullets(content: &mut String, lane: &NativeLane) {
    push(content, LANE_STATEMENT, lane);
    push(content, START_SKELETON, lane);
    (lane.push_model_lines)(content);
    push(content, VERDICT_CHAIN_AND_FIRST_ONLY, lane);
}

fn push_wait_bullet(content: &mut String, lane: &NativeLane) {
    push(content, WAIT_HEAD, lane);
    content.push_str(WATCH_EXIT_MEANINGS);
    content.push_str(WAIT_TAIL);
}

fn push_sizing_bullets(content: &mut String, lane: &NativeLane) {
    content.push_str(SIZING_HEAD);
    (lane.push_unit_size)(content);
    push(content, SIZING_TAIL, lane);
    push(content, FILL_AND_FAN_OUT, lane);
}

const EXPLORATION_AND_CLOSE: &str = "\
{name} may take a bounded exploratory piece: one that explores an unfamiliar path inside the\n\
files it owns, using the navigation kit, with pinned interfaces, an equivalent sandbox and\n\
mechanical acceptance. Open-ended exploration across modules, unknown-cause debugging,\n\
failing-test convergence, verification, review and planning stay with Claude.\n\
Regardless of the list: YOU, the stage's main agent, keep the decisions and route\n\
architecture implementation to opus, loom-advisor (fable) diagnoses after an opus failure at effort high,\n\
and verification never moves to {provider} - see below.\n\n";

const LANE_STATEMENT: &str = concat!(
    "- THIS STAGE'S {upper} LANE IS NATIVE. You start each {name} unit yourself with `loom subagents start`.\n",
    "  {plugin_rule}Only YOU, the stage's main agent, can run `loom subagents start`,\n",
    "  `loom subagents message` and `loom subagents cancel`: a ticket from a subagent is refused, so\n",
    "  never hand these commands to a coordinator.\n",
);

const START_SKELETON: &str = concat!(
    "- START each unit with `loom subagents start --provider {provider} --unit-id <unit-id> --brief <absolute brief path> --model <model> --effort {effort}`,\n",
    "  ALONE in its own Bash call: never chained, piped or backgrounded, because a hook pins the command\n",
    "  form. Give every logical {name} unit a stable unique id matching `[A-Za-z0-9][A-Za-z0-9_-]{0,63}`\n",
    "  (no dot). The brief is a file inside the stage worktree of at most 262144 bytes. State the model\n",
    "  in the command, one per tier:\n",
);

const VERDICT_CHAIN_AND_FIRST_ONLY: &str = concat!(
    "- The start command only writes a relay ticket and exits 0; its last output line names the request id.\n",
    "  Read the verdict in a SEPARATE Bash call: `loom request status <id> --wait 90`. It prints\n",
    "  `native worker <unit-id> admitted as <invocation id>` (keep that invocation id: message and cancel\n",
    "  need it) or `native worker <unit-id> already admitted as <invocation id>` when the identical start\n",
    "  was repeated. `refused: <reason>` means nothing started: fix the cause and start again. Repeating\n",
    "  a start for a unit that still runs with the same brief, model and effort is safe; a different\n",
    "  request for it is refused. The host admits at most 6 running workers per stage.\n",
    "- CHAIN a unit's ordered jobs up front: give each later job `--after {provider}:<earlier unit-id>`\n",
    "  (repeatable), and start it only after `loom request status` shows the earlier one admitted (a `--after`\n",
    "  naming a unit not yet admitted is refused). The host starts it when every predecessor ended in success\n",
    "  and cancels it, naming the predecessor, when one failed, timed out or was cancelled. A queued job holds\n",
    "  none of the 6 slots (a stage holds at most 32 queued) and has no stall clock, so one watch with a\n",
    "  `--worker {provider}:<unit-id>` per job covers the chain. Order work in a chain, never in a wave.\n",
    "- {upper} WRITES FIRST IMPLEMENTATIONS ONLY: once the stage has a full (unscoped) review round,\n",
    "  `loom subagents start --provider {provider}` is refused (exit 3). Fixes go to a Claude worker.\n",
);

const WAIT_HEAD: &str = concat!(
    "- WAIT with ONE background `loom subagents watch --worker {provider}:<unit-id> --timeout 3600` for the WHOLE\n",
    "  wave: start every unit first, then pass one `--worker {provider}:<unit-id>` per admitted unit (and one\n",
    "  `--worker claude:<agent-id>` per Claude subagent in the wave) through the Bash tool's\n",
    "  `run_in_background`. Never use a model-driven status loop and never re-arm the watch. The watch\n",
    "  binds those workers once, holds one lease for the parent session,\n",
    "  prints one initial record and one terminal record, then exits. Treat exits distinctly: 0 only\n",
);

/// The exit-code meanings of `loom subagents watch`.
const WATCH_EXIT_MEANINGS: &str = concat!(
    "  when every bound worker has fresh, correlated success evidence; 2 when the wait deadline\n",
    "  passed (not proof any worker died); 3 when a bound worker failed or was cancelled; 4 when a\n",
    "  wait for this parent session already exists (`AlreadyWaiting` for the same worker set or `Busy`\n",
    "  for a different set), with no second monitor started; 5 when worker identity or terminal\n",
    "  evidence is unknown, which is never success; 6 when a bound worker is hung. For a Claude\n",
    "  worker, 6 means no transcript growth past the stall budget (`--stall-secs`, default the\n",
    "  stage's `subagent_timeout_secs`, else 600 s). `TaskStop` the worker, confirm it stopped,\n",
    "  and re-delegate the remainder in a smaller brief.\n",
);

const WAIT_TAIL: &str = concat!(
    "  For a native worker, exit 6 means no event past the stall budget: cancel it yourself (below); it is\n",
    "  stopped only when its terminal record says so. Then re-split its remainder.\n",
);

const HARVEST_AND_STEER: &str = concat!(
    "- HARVEST each unit once: `loom subagents result --worker {provider}:<unit-id>` prints its final report\n",
    "  (`--full` for the whole text, `--json` for a record); `loom subagents status --worker {provider}:<unit-id>`\n",
    "  is a one-shot diagnostic. Accept a unit only after the watch reported it succeeded (exit 0). A worker\n",
    "  whose processes could not be proven stopped (exit 5) is NEVER success: it may still be writing. Do not\n",
    "  restart that unit; inspect the worktree and ask the operator to run `loom subagents release`. After\n",
    "  each unit run `git status --short`: anything touched outside its files is yours to catch.\n",
    "- STEER OR STOP a running worker by its invocation id, each command ALONE in its own Bash call, then\n",
    "  read the verdict with `loom request status <id> --wait 90` in another:\n",
    "  `loom subagents message --worker {provider}:<unit-id> --invocation <invocation id> --delivery steer|next-turn --message-id <message-id> --text <text>`\n",
    "  (`--file <path>` for a longer text; at most 16384 bytes; `steer` reaches the running turn, `next-turn`\n",
    "  waits for it to end; repeat a message only with the identical id and text; ledger line\n",
    "  `message <message-id> accepted for <invocation id>`), and\n",
    "  `loom subagents cancel --worker {provider}:<unit-id> --invocation <invocation id> --reason <text>`\n",
    "  (ledger line `cancel requested for <invocation id>`). Both are refused for an invocation that is\n",
    "  not the unit's running one.\n",
);

const SIZING_HEAD: &str = concat!(
    "- A unit is ONE CONCERN: code, consumers and tests together in dependency order, in one brief. It may\n",
    "  span several files; two units never write one file. ",
);

const SIZING_TAIL: &str = concat!(
    "At the deadline the host cancels the worker after one\n",
    "  hand-off turn and it ends timed out: the unit was too large. Its `report.md` (first line `TIMED OUT:\n",
    "  partial work`; `loom subagents result --worker {provider}:<unit-id>` prints it) says what is finished, what\n",
    "  remains in order and what a successor must know. A timed-out unit is NEVER restarted as is: re-split\n",
    "  against its partial tree and that report, giving each part its own unit id. A retry of the same logical\n",
    "  unit keeps the SAME unit id.\n",
);

const FILL_AND_FAN_OUT: &str = concat!(
    "- Fill only cohesive units: every turn re-reads the whole context, so cost grows with its length squared.\n",
    "  Never bundle unrelated concerns to reach a size. Waves follow real dependencies only: order work\n",
    "  inside a unit first; a later wave exists only when a unit needs another unit's result on disk. Never\n",
    "  slice units into waves by the cap of 6.\n",
    "- PARALLEL FAN-OUT: run up to 6 workers at once, each owning a DISJOINT file set, in the same\n",
    "  file-ownership table as any Claude subagents in the wave; {provider} and Claude units may share a wave.\n",
);

const BRIEF_BULLET: &str = concat!(
    "- WRITE THE BRIEF LIKE A SONNET ONE, PLUS ANCHORS: a file naming files owned/read, entry symbols, the\n",
    "  done condition and proof command, and traps; pass its absolute path to `--brief`. Loom copies the\n",
    "  file at admission and the worker reads that copy, so a later edit does not reach it. Declared skills\n",
    "  are for Claude workers: quote applicable rules in the brief; never prepend the Claude preamble.\n",
);

/// The blast-radius text every lane shares; the lane's own head ends with a space.
const BLAST_TAIL: &str = concat!(
    "It gets no git and no `.loom/`: NEVER give it a path\n",
    "  under `.loom/work/`, and tell it not to run git at all (the read-only `.git` enforces that; the\n",
    "  instruction is a second layer). While any worker of the stage runs, or its processes could not be proven stopped,\n",
    "  `loom stage reset`, `loom stage retry` (even with `--force`), `loom stage skip`, `loom stage commit`,\n",
    "  `loom check` and `loom stage complete` are refused, naming the worker: cancel it and wait for its\n",
    "  terminal record first.\n",
);

const SCOPE_TAIL: &str = "\
{name} takes these pieces when the stage licenses it, it is available and quota has room. Not\n\
opus work (architecture across modules, new algorithms, concurrency, security-sensitive\n\
code), fable work (visual/UI design, hard algorithmic design), or loom-advisor's\n\
role after an opus failure - route by what the task needs, not by what the stage lists.\n";

const VERIFICATION_BULLET: &str = "\
- VERIFICATION NEVER GOES TO {upper}: {provider} subagents implement and report, never verify,\n\
commit, or run `loom stage complete`. The gate is the orchestrator's\n\
single `loom check` (integration-verify keeps its own gate); YOU own the six-dimension review\n\
and commit at the end of the stage through `loom stage commit` - never take a {provider}\n\
agent's word its own work is correct, and never have {provider} review its own output.\n\n";
