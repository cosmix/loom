# claude-units / d-unit-claim

Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `claude-units/skeleton-surface.md` first. Statements about the tree were read at 3d7d3271f; the stage base holds the skeleton and plans 1 to 3. Read every file named below again at the stage base and anchor edits by symbol name or by a sentinel for `rg -F`, never by line number.

Lane: opus (agent loom-senior-software-engineer). About 27 minutes. Wave 2: starts when a-token-claim returns, beside c, e and f.

## Goal

Items CU1 and CU2, the Rust side: `loom hook unit-claim` reads the Agent call the spawn guard pipes to it, finds the admitted token its description names, compares agent type, model, effort and the prompt's first line, claims the token by rename, and prints one verdict envelope the shell maps to exit 0 or exit 2. It fails closed: inside a daemon-run stage every failure is a denial. Two calls pass without a claim: any call in a stage with no queue file, and a `loom-code-reviewer` spawn once the queue has drained.

## Files owned

- `loom/src/commands/hook/unit_claim.rs` (created by the skeleton with `ClaimVerdict` and the stubs `unit_claim`, `decide` and `envelope`; delete its `#![allow(dead_code)]` line when the bodies are written)
- `loom/src/commands/hook/unit_claim_tests.rs` (new; `#[cfg(test)] #[path = "unit_claim_tests.rs"] mod tests;`)

The clap entry `HookCommands::UnitClaim` and its dispatch arm come from the skeleton.

## Read first

- `loom/src/commands/hook/worker_brief.rs` (read at 3d7d3271f): `Config::from_env` resolves `LOOM_STAGE_ID` (`validate_id`) and `LOOM_WORK_DIR` (`WorkDir::new(..).root()`) through `context::hook_target::non_empty_env`.
- `loom/src/plan_session/spool.rs::try_read_payload(stdin) -> Result<Value, String>`: reads at most 1 MiB and parses JSON, with the reason on refusal. Use it for stdin.
- `loom/src/commands/hook/reviewer_model.rs::resolve_for(Some(work_dir), Some(stage)) -> Result<(String, String)>` (made `pub(crate)` by the skeleton).
- `units::queue::load(work_dir, stage_id) -> Result<Option<UnitQueue>>` (an error for a symlink, a file over 1 MiB or an unreadable document); the unit id validator.
- `units::token`: `admitted`, `claim`, `give_back`, `admitted_lines`, `ClaimToken`, `UnitKind`.

## The change

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ClaimVerdict {
    /// The call names an admitted unit exactly; its token is claimed.
    Allow { unit_id: String },
    /// Refused, with the text the guard prints after "BLOCKED: ".
    Deny(String),
    /// No claim is asked for: the stage has no unit queue, or the queue has
    /// drained and the call spawns a reviewer.
    Pass,
}

/// Every check, in order, for one PreToolUse payload.
pub(crate) fn decide(work_dir: &Path, stage_id: &str, payload: &Value) -> ClaimVerdict;

/// One line: {"verdict":"allow","unit":"<id>"}, {"verdict":"deny","reason":"<text>"} or {"verdict":"pass"}.
pub(crate) fn envelope(verdict: &ClaimVerdict) -> String;

pub fn unit_claim() -> Result<()>;
```

`unit_claim`: resolve `LOOM_STAGE_ID` and `LOOM_WORK_DIR` as `worker_brief.rs` does; a missing or invalid one is `Deny("LOOM_STAGE_ID and LOOM_WORK_DIR must name the stage and its work directory inside a daemon-run stage")`. Read stdin with `try_read_payload(std::io::stdin().lock())`; a refusal is `Deny` naming the reason. Print `envelope` with `println!` and return `Ok(())` in every case: the shell reads a non-zero exit as a failure and denies anyway, and a printed denial carries the reason.

`decide`, in order (helpers keep each function under 50 lines):

1. `queue::load`: `Ok(None)` is `Pass`; `Err(e)` is `Deny("the stage's unit queue cannot be read ({e:#}); no unit can be claimed until it can")`.
2. The call: `tool_input.subagent_type`, `tool_input.description` and `tool_input.prompt` must be strings; `tool_input.model` and `tool_input.effort` are strings or absent. Anything else: deny "the Agent call is malformed".
3. A review after the drain: `subagent_type` is `loom-code-reviewer`, `queue.drained_at` is `Some` and `token::admitted` holds no token of kind `Review`: `Pass`. A reviewer has no write tool, and after the drain re-reviews are the session's; the reviewer pin of the guard, which ran before, sets the model and effort. An error from `token::admitted` denies. With `drained_at` `None` (a fix request clears it) the call goes on to the next steps like any other.
4. The unit id: the text of `description` before its first `:`, taken as is (no trimming), validated with `units::queue::is_unit_id`. No colon or an invalid id: deny "the description must start with the unit id and a colon".
5. `token::admitted`: an error denies. No token with that `unit_id`: deny "unit <id> is not admitted: another spawn claimed it, or the daemon has not admitted it".
6. Agent type equal, else deny "unit <id> runs as <token type>, not <call type>". For a token whose kind is not `Review`: `model` equal to the token's (`Option<&str>` equality, so an omitted model against a token model is a difference), else deny naming both; `effort` the same. A review token's model and effort are left to the reviewer pin, which ran before this check.
7. The prompt's first line (the text before the first `\n`, the whole prompt when it has none) equal byte for byte to `prompt_head`, else deny "the prompt's first line must be the unit's prompt head".
8. `token::claim`: `Ok(Some(claimed))` equal to the token compared in steps 6 and 7 is `Allow`; `Ok(Some(other))` (the daemon rewrote it meanwhile) gives it back with `token::give_back` and denies "unit <id> changed while it was claimed; spawn it again"; `Ok(None)` denies "unit <id> was claimed by another spawn"; `Err` denies with the error.

Every denial text is: the reason sentence, then a newline and `This stage runs a unit queue: spawn only the admitted units below, each exactly as listed, all in one message, in the background. Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents, and every writing worker is a unit of the queue. A teammate of an agent team is a spawn like any other and is refused here unless the queue names it. A Workflow script may read and review, never write. Until the queue has drained the daemon queues every review: spawn loom-code-reviewer only when it is listed below. Explore, loom-logic-prober and loom-advisor may be spawned at any time; for a writer the queue does not hold, run loom subagents start --unit-id <id> --brief <path>.`, then one line per `token::admitted_lines(work_dir, stage_id, resolve_for(Some(work_dir), Some(stage_id)).ok().as_ref())`, or, when that list is empty or unreadable, `No unit is admitted now: run \`loom subagents watch --queue\` and spawn what it names.` The list is read at the time of the denial, so a unit just taken by another spawn is not offered.

The rule sentence states CU2 as the operator gave it; worker b's fallback text carries the same sentence word for word. Nothing in this stage gives a Claude worker a spawn: developer, engineer and senior engineer workers stay leaves with no spawn tool, as at 62beb743c, and the guard never calls this command for a subagent's payload, so a lead engineer's own spawns never reach it.

## Tests (`unit_claim_tests.rs`)

A temp work dir; a queue written with `units::queue::update`; tokens with `token::write`; payloads built with `serde_json::json!`. Use one helper that builds the matching call for a token.

- `a_stage_without_a_queue_passes`.
- `an_unreadable_queue_denies`: `queue.json` a symlink to a valid queue file elsewhere: `Deny`. Rejects a fail-open read.
- `the_matching_call_is_allowed_and_claims_the_token`: `Allow { unit_id }`; the token is in `claimed/`.
- `a_spawn_the_queue_does_not_name_is_denied`: description `w9: x` with w1 admitted: `Deny` whose text holds w1's `spawn_line` exactly and the sentences `Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents`, `A teammate of an agent team is a spawn like any other` and `loom subagents start --unit-id`. The plan's acceptance.
- `a_description_without_a_unit_is_denied` and `a_path_in_the_description_is_denied` (`../w1: x`, `W1: x`): nothing moves in `admitted/` or `claimed/`.
- `each_difference_is_denied_and_keeps_the_token`: agent type, model, model omitted, effort, effort omitted, prompt head with a trailing space, prompt head of attempt 2: each `Deny`, the token still admitted.
- `a_review_token_compares_the_agent_type_only`: a `Review` token, a call with any model and effort: `Allow`.
- `a_reviewer_passes_once_the_queue_has_drained`: `drained_at` set, no token: a `loom-code-reviewer` call with any description is `Pass`; the same call for `loom-software-engineer` is `Deny`. Rejects a guard that leaves a re-review after the drain with no way to start.
- `a_reviewer_the_queue_does_not_name_is_denied_before_the_drain`: `drained_at` `None`, w1 admitted: `Deny` whose text holds `Until the queue has drained the daemon queues every review`.
- `an_admitted_review_token_is_claimed_after_the_drain_too`: `drained_at` set and a `Review` token admitted: a call that does not match it is `Deny`, the matching one is `Allow`.
- `a_second_identical_call_is_denied`.
- `concurrent_identical_calls_admit_one`: eight threads behind a `Barrier` call `decide` on one admitted unit: exactly one `Allow`. Rejects a compare-then-claim without the rename's decision.
- `a_malformed_call_is_denied`: `tool_input` missing, `prompt` a number.
- `the_envelope_is_one_line_with_exact_keys`: the three verdicts give `{"verdict":"allow","unit":"w1"}`, `{"verdict":"pass"}`, and an object with exactly the keys `verdict` and `reason`, no newline outside the JSON string. The shell side (worker b) parses this literal.
- `a_denial_with_nothing_admitted_names_the_watch`.

## Check

```bash
cargo test --manifest-path loom/Cargo.toml --lib commands::hook::unit_claim
cargo test --manifest-path loom/Cargo.toml --lib commands::hook::tests_cli_surface
rustfmt --edition 2021 --check loom/src/commands/hook/unit_claim.rs loom/src/commands/hook/unit_claim_tests.rs
wc -l loom/src/commands/hook/unit_claim.rs
```

## Traps

- The values in the payload are written by a model and the hook runs outside the session's sandbox: the unit id is validated before any path is built, and every file access goes through `units::token` and `units::queue`, which open beneath the work directory without following a symlink.
- Never print anything but the envelope on stdout; diagnostics go nowhere (the shell discards stderr).
- No pass on any error: `Pass` only for `Ok(None)` from `queue::load` and for step 3.
- The model and effort compare as given; no tier aliasing (`haiku` against `claude-haiku-5` is a difference).

## Report

Files changed with line counts, each check and its result, any statement here the tree contradicted, lines added and deleted outside tests.
