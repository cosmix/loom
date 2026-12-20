#!/usr/bin/env bash
# A resumed subagent starts again under the same agent_id: starts.jsonl then
# holds several rows for it. loom_lifecycle_resolve_start picks the latest
# start not after the observed stop and still refuses a conflicting agent_type
# or a start that lies after the stop.
set -euo pipefail

HOOKS_DIR="$(cd "$(dirname "$0")/.." && pwd)"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/lifecycle-resume.XXXXXX") && [[ -n "$TMP" ]] || {
	echo "FAIL: could not create scratch directory"
	exit 1
}
trap '[[ -n "${TMP:-}" ]] && rm -rf -- "$TMP"' EXIT
TMP=$(cd "$TMP" && pwd -P)
source "$HOOKS_DIR/_lifecycle.sh"

STAGE_ID="test-stage"
WORKDIR="$TMP/work"
LEDGER="$WORKDIR/subagents/$STAGE_ID/starts.jsonl"
mkdir -p "$(dirname "$LEDGER")"

row() { # agent_type ts
	jq -nc --arg t "$1" --arg ts "$2" --arg s "$STAGE_ID" \
		'{agent_id:"agent-1",agent_type:$t,stage_id:$s,parent_session_id:"parent",
		  loom_session_id:"session",ts:$ts}'
}

resolves() { # observed; rows on stdin
	cat >"$LEDGER"
	loom_lifecycle_resolve_start "$WORKDIR" "$STAGE_ID" parent session agent-1 \
		loom-software-engineer "$1" test
}

expect() { # want name observed; rows on stdin
	local want="$1" name="$2" got=0
	resolves "$3" || got=$?
	[[ "$got" == "$want" ]] || { echo "FAIL: $name: want exit $want, got $got"; exit 1; }
}

T1=2026-01-01T11:04:46.000Z
T2=2026-01-01T11:25:38.000Z
STOP=2026-01-01T11:30:00.000Z

{ row loom-software-engineer "$T1"; row loom-software-engineer "$T2"; } |
	expect 0 "two rows, stop after both" "$STOP"
{ row loom-software-engineer "$T1"; row loom-software-engineer "$T2"; } |
	expect 0 "later row after the stop is ignored" 2026-01-01T11:12:34.000Z
{ row loom-software-engineer "$T1"; row loom-code-reviewer "$T2"; } |
	expect 1 "conflicting agent_type" "$STOP"
row loom-software-engineer "$T2" | expect 1 "single start after the stop" 2026-01-01T11:12:34.000Z
{ row loom-software-engineer "$T2"; row loom-software-engineer "$STOP"; } |
	expect 1 "every row after the stop" "$T1"
row loom-software-engineer "$T1" | expect 0 "single row before the stop" "$STOP"
row loom-software-engineer 2026-01-01T11:30:00.000Z | expect 0 "equal second, zero fraction" "$STOP"
row loom-software-engineer 2026-01-01T11:30:00.500Z | expect 1 "equal second, nonzero fraction" "$STOP"

echo "PASS"
