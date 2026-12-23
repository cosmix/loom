#!/usr/bin/env bash
set -euo pipefail

# A loom session exports these, and either one would bypass the stub loom below.
unset LOOM_HOOK_PATH LOOM_BIN

# A live loom stage session: the kind the launcher exports, and this shell as the
# main agent every hook below descends from.
export LOOM_SESSION_TYPE=stage LOOM_MAIN_AGENT_PID=$$

HOOK="$(dirname "$0")/../subagent-start.sh"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX")
trap 'rm -rf "$TMP"' EXIT

mkdir -p "$TMP/work" "$TMP/bin" "$TMP/project/claude-parent-uuid/subagents"
LOOM_CALLS="$TMP/loom-calls"
cat >"$TMP/bin/loom" <<'SH'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$LOOM_CALLS"
if [[ "$*" == "hook review-start" ]]; then
	cat >"$LOOM_REVIEW_INPUT"
fi
# A failing, noisy sweep must neither fail the hook nor reach its output.
if [[ "$*" == "hook review-sweep" ]]; then
	printf '%s\n' "$LOOM_WORK_DIR $LOOM_STAGE_ID $LOOM_SESSION_ID" >>"$LOOM_CALLS.sweep-env"
	echo "sweep stdout"
	echo "sweep stderr" >&2
	exit 1
fi
exit 0
SH
chmod +x "$TMP/bin/loom"

# The Claude Code hooks reference's SubagentStart payload: transcript_path names
# the parent session's transcript, and the worker's own file does not exist yet.
PARENT_TRANSCRIPT="$TMP/project/claude-parent-uuid.jsonl"
INPUT=$(jq -nc --arg transcript "$PARENT_TRANSCRIPT" \
	'{agent_id:"agent-1",agent_type:"loom-software-engineer",session_id:"claude-parent-uuid",
	  transcript_path:$transcript,hook_event_name:"SubagentStart"}')
OUTPUT=$(printf '%s' "$INPUT" |
	env PATH="$TMP/bin:/usr/bin:/bin" LOOM_CALLS="$LOOM_CALLS" \
		LOOM_WORK_DIR="$TMP/work" LOOM_STAGE_ID="stage-a" LOOM_SESSION_ID="parent-session" \
		bash "$HOOK" 2>&1)

# A failing sweep reaches no output: stdout is the preamble object alone.
PREAMBLE_FILE="$(dirname "$HOOK")/_subagent-preamble.txt"
if ! printf '%s' "$OUTPUT" | jq -e --rawfile pre "$PREAMBLE_FILE" '
    . == {hookSpecificOutput: {hookEventName: "SubagentStart", additionalContext: ($pre | rtrimstr("\n"))}}
' >/dev/null; then
	echo "FAIL: a stage SubagentStart must print the preamble object alone: $OUTPUT"
	exit 1
fi
if [[ $(cat "$LOOM_CALLS.sweep-env" 2>/dev/null) != "$TMP/work stage-a parent-session" ]]; then
	echo "FAIL: SubagentStart did not run the review sweep once with the session environment"
	cat "$LOOM_CALLS.sweep-env" 2>/dev/null || true
	exit 1
fi

ROW="$TMP/work/subagents/stage-a/starts.jsonl"
if ! jq -e --arg worker "$TMP/project/claude-parent-uuid/subagents/agent-agent-1.jsonl" '
    .agent_id == "agent-1" and
    .agent_type == "loom-software-engineer" and
    .stage_id == "stage-a" and
    .parent_session_id == "claude-parent-uuid" and
    .loom_session_id == "parent-session" and
    .worker_transcript_path == $worker and
    (keys_unsorted == ["agent_id", "agent_type", "stage_id", "parent_session_id", "loom_session_id", "ts", "worker_transcript_path"])
' "$ROW" >/dev/null; then
	echo "FAIL: SubagentStart row confused the Claude transcript UUID with Loom ownership"
	cat "$ROW" 2>/dev/null || true
	exit 1
fi

if [[ -f "$LOOM_CALLS" ]] && grep -q 'worker-brief' "$LOOM_CALLS"; then
	echo "FAIL: SubagentStart called loom hook worker-brief"
	cat "$LOOM_CALLS"
	exit 1
fi

# A parent path that fails the layout checks yields a row without a worker path.
assert_no_worker_path() {
	local agent="$1" transcript="$2"
	jq -nc --arg agent "$agent" --arg transcript "$transcript" \
		'{agent_id:$agent,agent_type:"loom-software-engineer",session_id:"claude-parent-uuid",
		  transcript_path:$transcript,hook_event_name:"SubagentStart"}' |
		env PATH="$TMP/bin:/usr/bin:/bin" LOOM_CALLS="$LOOM_CALLS" \
			LOOM_WORK_DIR="$TMP/work" LOOM_STAGE_ID="stage-a" LOOM_SESSION_ID="parent-session" \
			bash "$HOOK" >/dev/null
	if ! jq -es --arg agent "$agent" '
	    map(select(.agent_id == $agent)) | length == 1 and
	    (.[0] | keys_unsorted == ["agent_id", "agent_type", "stage_id", "parent_session_id", "loom_session_id", "ts"])
	' "$ROW" >/dev/null; then
		echo "FAIL: SubagentStart derived a worker path from '$transcript'"
		cat "$ROW" 2>/dev/null || true
		exit 1
	fi
}
assert_no_worker_path agent-relative "project/claude-parent-uuid.jsonl"
assert_no_worker_path agent-dotdot "$TMP/project/../project/claude-parent-uuid.jsonl"
assert_no_worker_path agent-other "$TMP/project/other-uuid.jsonl"

REVIEW_INPUT_FILE="$TMP/review-input"
REVIEW_EVENT=$(jq -nc --arg transcript "$PARENT_TRANSCRIPT" \
	'{agent_id:"agent-1",agent_type:"loom-code-reviewer",
	  session_id:"claude-parent-uuid",transcript_path:$transcript,
	  hook_event_name:"SubagentStart"}')
printf '%s' "$REVIEW_EVENT" |
	env PATH="$TMP/bin:/usr/bin:/bin" LOOM_CALLS="$LOOM_CALLS" \
		LOOM_REVIEW_INPUT="$REVIEW_INPUT_FILE" LOOM_WORK_DIR="$TMP/work" \
		LOOM_STAGE_ID="stage-a" LOOM_SESSION_ID="parent-session" bash "$HOOK" >/dev/null
# Start evidence is keyed on the exact invocation: the transcript in this
# payload is the parent's, so it must not reach the delegate.
if ! jq -e '. == {stage_id:"stage-a",session_id:"claude-parent-uuid",agent_id:"agent-1"}' \
	"$REVIEW_INPUT_FILE" >/dev/null; then
	echo "FAIL: reviewer start did not capture the exact invocation"
	cat "$REVIEW_INPUT_FILE" 2>/dev/null || true
	exit 1
fi
if [[ $(grep -c '^hook review-start$' "$LOOM_CALLS") != 1 ]]; then
	echo "FAIL: reviewer start was not captured exactly once"
	exit 1
fi

# A payload with no transcript_path at all still captures a reviewer's start.
rm -f "$REVIEW_INPUT_FILE"
printf '%s' '{"agent_id":"agent-3","agent_type":"loom-code-reviewer","session_id":"claude-parent-uuid"}' |
	env PATH="$TMP/bin:/usr/bin:/bin" LOOM_CALLS="$LOOM_CALLS" \
		LOOM_REVIEW_INPUT="$REVIEW_INPUT_FILE" LOOM_WORK_DIR="$TMP/work" \
		LOOM_STAGE_ID="stage-a" LOOM_SESSION_ID="parent-session" bash "$HOOK" >/dev/null
if [[ ! -s "$REVIEW_INPUT_FILE" ]]; then
	echo "FAIL: reviewer start capture must not depend on transcript_path"
	exit 1
fi

# A payload or environment with no stage or session identity runs no sweep.
SWEEPS=$(grep -c '^hook review-sweep$' "$LOOM_CALLS")

# The Claude parent UUID is the usage join key. A Loom session id from the
# wrapper is independent and must not substitute for missing payload identity.
INPUT_NO_PARENT='{"agent_id":"agent-2","agent_type":"loom-software-engineer"}'
printf '%s' "$INPUT_NO_PARENT" |
	env PATH="$TMP/bin:/usr/bin:/bin" LOOM_CALLS="$LOOM_CALLS" \
		LOOM_WORK_DIR="$TMP/work" LOOM_STAGE_ID="stage-c" LOOM_SESSION_ID="loom-session" \
		bash "$HOOK" >/dev/null
if [[ -e "$TMP/work/subagents/stage-c/starts.jsonl" ]]; then
	echo "FAIL: SubagentStart row was written without the Claude parent UUID"
	exit 1
fi

# Missing parent identity must fail open without creating an unscoped row.
printf '%s' "$INPUT" |
	env -u LOOM_SESSION_ID PATH="$TMP/bin:/usr/bin:/bin" LOOM_CALLS="$LOOM_CALLS" \
		LOOM_WORK_DIR="$TMP/work" LOOM_STAGE_ID="stage-b" bash "$HOOK" >/dev/null
if [[ -e "$TMP/work/subagents/stage-b/starts.jsonl" ]]; then
	echo "FAIL: unscoped SubagentStart row was written without LOOM_SESSION_ID"
	exit 1
fi

if [[ $(grep -c '^hook review-sweep$' "$LOOM_CALLS") != "$SWEEPS" ]]; then
	echo "FAIL: SubagentStart ran the review sweep without a parent session or LOOM_SESSION_ID"
	exit 1
fi

# The ledger part needs a live loom session of a stage-like kind. Inherited
# variables without a live ancestor, and an adjudication session, write no row and
# run no sweep, yet each still prints the preamble.
SWEEPS=$(grep -c '^hook review-sweep$' "$LOOM_CALLS")
assert_no_ledger() {
	local label="$1" stage="$2"
	shift 2
	OUT=$(jq -nc '{agent_id:"agent-n",agent_type:"loom-software-engineer",session_id:"claude-parent-uuid"}' |
		env "$@" PATH="$TMP/bin:/usr/bin:/bin" LOOM_CALLS="$LOOM_CALLS" \
			LOOM_WORK_DIR="$TMP/work" LOOM_STAGE_ID="$stage" LOOM_SESSION_ID="parent-session" \
			bash "$HOOK")
	if ! printf '%s' "$OUT" | jq -e '.hookSpecificOutput.hookEventName == "SubagentStart"' >/dev/null; then
		echo "FAIL: $label printed no preamble: $OUT"
		exit 1
	fi
	if [[ -e "$TMP/work/subagents/$stage/starts.jsonl" ]]; then
		echo "FAIL: $label wrote a starts.jsonl row"
		exit 1
	fi
}
assert_no_ledger "inherited variables without a live ancestor" stage-d LOOM_MAIN_AGENT_PID=999999999
assert_no_ledger "inherited variables with no main agent pid" stage-e -u LOOM_MAIN_AGENT_PID
assert_no_ledger "an adjudication session" stage-g LOOM_SESSION_TYPE=adjudication
assert_no_ledger "a session with no kind" stage-h -u LOOM_SESSION_TYPE
if [[ $(grep -c '^hook review-sweep$' "$LOOM_CALLS") != "$SWEEPS" ]]; then
	echo "FAIL: a non-ledger session ran the review sweep"
	exit 1
fi

# A merge resolver's reviewer needs its start row and start snapshot: without
# them its round is never recorded and the landing's review gate cannot pass.
rm -f "$REVIEW_INPUT_FILE"
printf '%s' "$REVIEW_EVENT" |
	env LOOM_SESSION_TYPE=merge PATH="$TMP/bin:/usr/bin:/bin" LOOM_CALLS="$LOOM_CALLS" \
		LOOM_REVIEW_INPUT="$REVIEW_INPUT_FILE" LOOM_WORK_DIR="$TMP/work" \
		LOOM_STAGE_ID="stage-f" LOOM_SESSION_ID="resolver" bash "$HOOK" >/dev/null
if ! jq -e '.agent_type == "loom-code-reviewer" and .loom_session_id == "resolver"' \
	"$TMP/work/subagents/stage-f/starts.jsonl" >/dev/null; then
	echo "FAIL: a merge session's reviewer left no starts.jsonl row"
	exit 1
fi
if ! jq -e '.stage_id == "stage-f"' "$REVIEW_INPUT_FILE" >/dev/null; then
	echo "FAIL: a merge session's reviewer start was not captured"
	exit 1
fi

# The preamble reaches a typed agent in a plain session (no stage environment)
# and none of the agent types the guard used to skip.
plain_start() {
	jq -nc --arg t "$1" '{agent_id:"agent-p",agent_type:$t,session_id:"claude-parent-uuid"}' |
		env -i PATH="$TMP/bin:/usr/bin:/bin" bash "$HOOK"
}
OUT=$(plain_start loom-software-engineer)
if ! printf '%s' "$OUT" | jq -e '
    .hookSpecificOutput.hookEventName == "SubagentStart" and
    (.hookSpecificOutput.additionalContext | startswith("CLAUDE.md is already in your context"))
' >/dev/null; then
	echo "FAIL: a plain session's typed SubagentStart did not get the preamble: $OUT"
	exit 1
fi
OUT=$(plain_start Explore)
[[ -n "$OUT" ]] || { echo "FAIL: a built-in typed agent got no preamble"; exit 1; }
for skipped in codex:rescue general-purpose claude Plan ""; do
	OUT=$(plain_start "$skipped")
	if [[ -n "$OUT" ]]; then
		echo "FAIL: agent type '$skipped' must get no preamble: $OUT"
		exit 1
	fi
done

# An unreadable preamble prints nothing and the hook still exits 0.
mkdir -p "$TMP/nopre"
cp "$(dirname "$HOOK")"/*.sh "$TMP/nopre/"
OUT=$(jq -nc '{agent_id:"agent-q",agent_type:"loom-software-engineer",session_id:"claude-parent-uuid"}' |
	env -i PATH="$TMP/bin:/usr/bin:/bin" bash "$TMP/nopre/subagent-start.sh")
if [[ -n "$OUT" ]]; then
	echo "FAIL: a missing preamble file must print nothing: $OUT"
	exit 1
fi

echo "PASS"
