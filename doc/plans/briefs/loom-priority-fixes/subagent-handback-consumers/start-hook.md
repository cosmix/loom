# Brief: start-hook

Stage `subagent-handback-consumers` of PLAN-loom-priority-fixes. Worker: `loom-software-engineer` (sonnet, effort medium). Off Codex because the proof is running the hook test under Bash 3.2 rules. Siblings run beside you and own Rust files only.

## Files you own (write)

- `loom-hooks/subagent-start.sh`
- `loom-hooks/tests/subagent-start-ledger.sh`

## Read-only

Everything else. Read `loom-hooks/subagent-stop.sh` lines 136 to 152 (the layout rule you mirror), `loom-hooks/_common.sh`, and `doc/loom/knowledge/mistakes/hooks-macos-and-bash32.md` before writing.

## Interfaces pinned

The start row written to `$LOOM_WORK_DIR/subagents/<stage>/starts.jsonl` has today six keys in this order: `agent_id, agent_type, stage_id, parent_session_id, loom_session_id, ts`. It gains a seventh key, `worker_transcript_path`, only when the payload's `transcript_path` passes these checks: it is an absolute path (starts with `/`), contains no `..` path component, and its last component is `<PARENT_SESSION_ID>.jsonl` where `PARENT_SESSION_ID` is the payload's `session_id` (already validated by the script). The value is the payload path with the trailing `.jsonl` removed, then `/subagents/agent-<AGENT_ID>.jsonl`. When any check fails the row keeps its six keys and the script still exits 0. The Rust reader (`claude_running.rs::started_workers`) re-validates the value; this hook is the first filter, not the only one.

## Steps

1. In `subagent-start.sh`, read `TRANSCRIPT_PATH` from the payload with the same `jq -r '.transcript_path // empty' ... || true` idiom as the other fields. Add a function `worker_transcript_for` (or inline block) that sets `WORKER_TRANSCRIPT` per the checks above using only Bash 3.2 features: `case`, `[[ ]]`, `${var%suffix}`, `${var##*/}`. No `${var,,}`, no `declare -A`, no `mapfile`, no `readarray`, no `[[ -v ]]`.
2. Extend the existing `jq -nc` that builds the row: add `--arg worker_transcript "$WORKER_TRANSCRIPT"` and add the key with `+ (if $worker_transcript == "" then {} else {worker_transcript_path:$worker_transcript} end)` so an empty value adds nothing and the key order stays as is. Read the current `jq` program first and keep its style.
3. Update the header comment: replace "Nothing here reads a transcript: the worker's file may not exist yet." with "Nothing here reads a transcript: the worker's file may not exist yet; the hook derives its path from the parent transcript path, using the same layout rule as subagent-stop.sh." Keep every other comment.
4. In `loom-hooks/tests/subagent-start-ledger.sh`: the first assertion (`keys_unsorted == [...]` at about line 28 to 34) runs on a payload whose `transcript_path` is `$TMP/project/claude-parent-uuid.jsonl`, absolute and ending in the parent session id. It must now expect seven keys ending `"ts", "worker_transcript_path"` or the key order your `jq` program produces (print the row once to see it), and assert `.worker_transcript_path == "<TMP>/project/claude-parent-uuid/subagents/agent-agent-1.jsonl"` (pass the expected path with `--arg`). Add three more cases after it, each a payload piped to the hook with a distinct `agent_id`, each asserting the row for that agent has exactly the six keys: a relative `transcript_path` (`project/claude-parent-uuid.jsonl`), one holding `..` (`$TMP/project/../project/claude-parent-uuid.jsonl`), and one whose file name is another session's (`$TMP/project/other-uuid.jsonl`). The existing reviewer case without a `transcript_path` stays as it is.
5. Keep the script `set -euo pipefail` clean: a failing check must not exit non-zero.

## Patterns

`loom-hooks/subagent-stop.sh` lines 142 to 150 for the layout rule; the stub `loom` in `$TMP/bin` and `PATH="$TMP/bin:/usr/bin:/bin"` in the test.

## Traps

- macOS ships Bash 3.2: write for it. `jq` is required and present.
- The hook must never block: every path ends in `exit 0`.
- Quote every expansion; a path may hold spaces.
- Do not read the worker file; it may not exist when the hook runs.

## Check commands

```text
bash loom-hooks/tests/subagent-start-ledger.sh
bash scripts/check-hook-syntax.sh
```

Both are read-only and need neither the loom binary nor the network; the test writes only under `${TMPDIR:-/tmp}`. The ledger test walks process ancestry through `/bin/ps`, so it is not an acceptance criterion (the confined criteria runner cannot execute `ps`); your run of it here, and the stage session's run before the final review, are its proof.

## Report

Under 100 words: the final key order of the row and anything you could not do.
