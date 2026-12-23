#!/usr/bin/env bash
# A merge resolver (LOOM_SESSION_TYPE=merge) works on a stage whose session:
# frontmatter still names the finished worker. Its tool calls write
# heartbeat/<stage>.merge.json and leave the worker's file alone.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
POST_HOOK="$SCRIPT_DIR/../post-tool-use.sh"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX")
trap 'rm -rf "$TMP"' EXIT

mkdir -p "$TMP/stages" "$TMP/heartbeat"
printf '%s\n' '---' 'session: finished-worker' 'description: test' '---' \
	'# Stage' >"$TMP/stages/01-test-stage.md"
printf '%s\n' '{"session_id":"finished-worker"}' >"$TMP/heartbeat/test-stage.json"

printf '%s' '{"tool_name":"Bash","tool_input":{"command":"echo resolver"}}' |
	env LOOM_SESSION_TYPE=merge LOOM_WORK_DIR="$TMP" LOOM_STAGE_ID=test-stage \
		LOOM_SESSION_ID=resolver-session bash "$POST_HOOK"

HEARTBEAT="$TMP/heartbeat/test-stage.merge.json"
if [[ ! -f "$HEARTBEAT" ]]; then
	echo "FAIL: the resolver's heartbeat file was not written"
	exit 1
fi
if [[ "$(jq -r '"\(.stage_id) \(.session_id)"' "$HEARTBEAT")" != "test-stage resolver-session" ]]; then
	echo "FAIL: the resolver's heartbeat names the wrong stage or session"
	exit 1
fi
if [[ "$(jq -r '.session_id' "$TMP/heartbeat/test-stage.json")" != finished-worker ]]; then
	echo "FAIL: the resolver replaced the worker's heartbeat"
	exit 1
fi

echo "PASS"
