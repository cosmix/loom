#!/usr/bin/env bash
# A merge resolver's reviewer stops while the stage record still names the
# finished worker. SubagentStop must record the stop, harvest the round and
# refresh the resolver's own heartbeat, and must do none of it for a session
# that is not the live resolver of that stage's unresolved merge.
set -euo pipefail

unset LOOM_STAGE_ID LOOM_SESSION_ID LOOM_WORK_DIR LOOM_SESSION_TYPE LOOM_HOOK_PATH \
	LOOM_HOOK_DEBUG LOOM_HOOK_CONTEXT
HOOK="$(cd "$(dirname "$0")/.." && pwd)/subagent-stop.sh"
TMP=""
TMP=$(mktemp -d "${TMPDIR:-/tmp}/subagent-stop-merge.XXXXXX") && [[ -n "$TMP" ]] || {
	echo "FAIL: could not create scratch directory"
	exit 1
}
trap '[[ -n "${TMP:-}" ]] && rm -rf -- "$TMP"' EXIT
# The hook refuses paths that cross a symlink, so use the physical path.
TMP=$(cd "$TMP" && pwd -P)

fail() {
	echo "FAIL: $*"
	exit 1
}

STAGE="test-stage" WORKER="finished-worker" RESOLVER="resolver-1" PARENT="parent-uuid"
WORK="$TMP/work" PROJECT="$TMP/claude-project" CALLS="$TMP/harvest-calls"
JOURNAL="$WORK/subagents/$STAGE/lifecycle.jsonl"
TRANSCRIPT="$PROJECT/$PARENT/subagents/agent-reviewer-1.jsonl"
mkdir -p "$TMP/bin" "${TRANSCRIPT%/*}"
printf '%s\n' '{"type":"parent"}' >"$PROJECT/$PARENT.jsonl"
printf '%s\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"done"}]}}' >"$TRANSCRIPT"
printf '%s\n' '#!/usr/bin/env bash' 'cat >/dev/null' 'printf "%s\n" "$*" >>"$HARVEST_CALLS"' >"$TMP/bin/loom"
chmod +x "$TMP/bin/loom"

# run_stop <session-type> <record-status> <source-branch> <stage-status>: one
# reviewer stop in a session with that record, over a fresh state directory.
run_stop() {
	rm -rf "$WORK" "$CALLS"
	mkdir -p "$WORK/stages" "$WORK/sessions" "$WORK/subagents/$STAGE"
	printf '%s\n' '---' "id: $STAGE" "status: $4" "session: $WORKER" '---' >"$WORK/stages/01-$STAGE.md"
	printf '%s\n' '---' "id: $RESOLVER" "stage_id: $STAGE" "status: $2" "session_type: $1" \
		"merge_source_branch: $3" '---' >"$WORK/sessions/$RESOLVER.md"
	jq -nc --arg stage "$STAGE" --arg parent "$PARENT" --arg session "$RESOLVER" \
		'{agent_id:"reviewer-1",agent_type:"loom-code-reviewer",stage_id:$stage,
		  parent_session_id:$parent,loom_session_id:$session,ts:"2000-01-01T00:00:00.000Z"}' \
		>"$WORK/subagents/$STAGE/starts.jsonl"
	jq -nc --arg parent "$PARENT" --arg transcript "$PROJECT/$PARENT.jsonl" --arg worker "$TRANSCRIPT" \
		'{session_id:$parent,hook_event_name:"SubagentStop",agent_id:"reviewer-1",
		  agent_type:"loom-code-reviewer",transcript_path:$transcript,agent_transcript_path:$worker}' |
		env LOOM_WORK_DIR="$WORK" LOOM_STAGE_ID="$STAGE" LOOM_SESSION_ID="$RESOLVER" \
			LOOM_SESSION_TYPE="$1" LOOM_BIN="$TMP/bin/loom" HARVEST_CALLS="$CALLS" \
			bash "$HOOK" || fail "the hook exited nonzero"
}

for status in merge-conflict merge-blocked; do
	run_stop merge running "loom/$STAGE" "$status"
	jq -e --arg session "$RESOLVER" '.identity.loom_session_id == $session' "$JOURNAL" >/dev/null 2>&1 ||
		fail "$status: the resolver's reviewer stop was not recorded"
	[[ $(cat "$CALLS" 2>/dev/null) == "hook review-harvest" ]] || fail "$status: the round was not harvested"
	jq -e --arg session "$RESOLVER" '.session_id == $session' "$WORK/heartbeat/$STAGE.merge.json" >/dev/null 2>&1 ||
		fail "$status: the resolver's own heartbeat was not refreshed"
	[[ ! -e "$WORK/heartbeat/$STAGE.json" ]] || fail "$status: the stage session's heartbeat was written"
done

assert_refused() {
	local label="$1"
	shift
	run_stop "$@"
	[[ ! -e "$JOURNAL" && ! -e "$CALLS" ]] || fail "$label recorded a stop"
}
assert_refused "a resolver of another stage" merge running "loom/other-stage" merge-conflict
assert_refused "a finished resolver" merge completed "loom/$STAGE" merge-conflict
assert_refused "a resolver of a settled merge" merge running "loom/$STAGE" completed
assert_refused "a stage session that lost the stage" stage running "loom/$STAGE" merge-conflict

echo "PASS"
