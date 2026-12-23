# Rebuild Cleanup Followups

> Cleanup leftovers

## Questions for the Operator

- **Rule 8's package-manager line** (`uv`, `bun`/`bunx`, never `npm`, `pip`) names tools only some projects use, on a surface every project loads.
- **Rule 1** names `./doc/plans/` and the template names `doc/loom/knowledge/`; a project may configure another docs root.
- **`loom-advisor`** sends an exploration need to its caller, yet its `tools:` line keeps `Agent` and `loom-hooks/_unit_queue.sh` still exempts it. Decide whether both go.
- **`loom-lead-engineer`** is limited to three subagents at once; the operator has not reviewed that bound.
- **`scripts/full-runs-field-check.py`** is marked TEMPORARY and searches for the mark of the removed subagent-verify guard. Decide whether its field check is finished.
- **Three agent bodies state loom's own test-file rule** (a `_test` name suffix does not count, three loom modules named) in text every project loads; Go names its test files with that suffix (`agents/loom-software-engineer.md`, the senior and lead bodies).

## Unread or Unused, Left in Place

- `HookEventPayload` fields no hook writes (`PreCompact.context_tokens` and `transcript_path`, `SessionEnd.exit_code`, the `Stop` and `Custom` payloads); the types are kept for the journal readers (`loom/src/hooks/events.rs`).
- `host_verify/test_jobs` `refusals.jsonl` is written and read only by contract tests; it serves as a diagnostic record.
- `spawn-guard.sh` and `_spawn_policy.sh` test `!= codex:*` after `spawn-guard.sh` has already exited for that case. The straggler sweep found a producer for every registered hook's event and matcher, so no hook is dead; not every arm of every script was read.
- `AskUserQuestion` lines in `.loom/work/hooks/events.jsonl` fail to parse and are dropped by `read_recent_events`, since `HookEventPayload` has no such variant; retry recovery then reports an older last event.

## Review and Gate Wording

- The daemon's queued review brief carries bare acceptance commands without `exit_code` or `stdout_contains` (`orchestrator/core/unit_dispatch/review_pass.rs`), so the session adds the expectations below the named prompt line; rendering them in the brief removes that duty. `v2_section_review.rs` and the orchestration skill say the brief carries the commands and description only, where it also carries the unit's files and open findings.
- `v2_section_review.rs` and the orchestration skill name `models.code_reviewer_model` for the first round; a standard stage uses `models.standard_code_reviewer_model` when set. Both surfaces send the reader to the pair `loom stage review status` prints.
- `v2_section_tests.rs::block_e_names_every_protected_markdown_location` checks a hand-written list, so a location added to `is_prose` does not fail it.
- The daemon starts an integration-verify gate after the session has been quiet for a quiet period (`orchestrator/core/gate_autorun.rs`); `bookend-stages.md` and the orchestration skill say it starts with the session.

## Small Cleanups

- `loom/src/context/resolve/impact.rs`: `walk` has one caller, `impact_from`, so the split can be folded back.
- `tests_size.rs`: `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` sits above the measured floor, so the floor can regrow unnoticed.

## Recorded Mistakes Tested as Checks

A recorded mistake becomes a check only when a rule detects it from the tree alone, in any project and language, with no false positive on a clean tree and no project-declared rule. No class of the mistakes files passed:

| Class | Why no check |
| --- | --- |
| A deleted path still named in a tracked file | no surviving line in source, configuration or scripts over 177 deleted paths; plan files name paths by design; `loom knowledge check` already reports the knowledge lines |
| A retired symbol or flag still named in docs | which names are retired is project knowledge, and a short name matches unrelated prose |
| A new file missing from a registry | which file is the registry is project knowledge |
| A file over a size limit | the limit is a number a project declares |
| A platform-gated helper called from ungated code | one language; a compiler on the other platform reports it |
| A test that cannot fail | text cannot tell weak assertions from strong ones |
| A file that depends on the host's layout | documentation examples and refusal tests name such paths on purpose |
| A wiring pattern that no longer matches after a rename | the goal-backward gate already reports a pattern with no match |

## What the Cleanup Deleted and Left Open

- The unread code deleted: the review `behaviour` digest and field, the hook-event log writer, the watch's `queued_after`, `UNIT_DEADLINE_MS`, `Implementers::is_mixed` and the web job phase `queued`. A review round recorded by an older binary carries `behaviour`, which `ReviewRound` refuses, so the binary is installed only while no plan runs.
- Lines in the plan, integration-verify included: outside tests 262 added and 465 deleted; tests 947 added and 570 deleted.
- The program leaves no further plan; the items above are what remains open.
