#!/usr/bin/env bash
# spawn-guard.sh denies a Task/Agent spawn under the live-stage gate when the
# prompt names the brief path of a held unit in unit-claims/<stage>/state.json,
# allows spawns outside the gate, allows resolved units, and never reads a
# symlinked state.json.
set -euo pipefail

unset LOOM_STAGE_ID LOOM_SESSION_ID LOOM_WORK_DIR LOOM_SESSION_TYPE LOOM_MAIN_AGENT_PID
d=$(mktemp -d "${TMPDIR:-/tmp}/spawn-held-unit.XXXXXX") && [[ -n "$d" ]]
d=$(cd "$d" && pwd -P)
trap 'rm -rf "$d"' EXIT

HOOK="$(cd "$(dirname "$0")/.." && pwd)/spawn-guard.sh"
HOME_DIR="$d/home"
CWD="$d/cwd"
WORK="$d/work"
STATE_DIR="$WORK/unit-claims/stage-x"
STATE_FILE="$STATE_DIR/state.json"

fail() {
	echo "FAIL: $*" >&2
	exit 1
}

mkdir -p "$HOME_DIR/.claude/agents" "$CWD/.claude/agents" "$STATE_DIR" "$d/tmpdir"
printf -- '---\nname: loom-software-developer\nmodel: haiku\n---\n' >"$HOME_DIR/.claude/agents/loom-software-developer.md"

cat >"$STATE_FILE" <<'JSON_EOF'
{"stage_id":"stage-x","units":{"u-py":{"state":"held","failures":["symbol parse_args not found"],"amended":null,"brief":"doc/plans/briefs/p/s/w2-py.md"},"u-rust":{"state":"resolved","failures":[],"amended":null,"brief":"doc/plans/briefs/p/s/w1-rust.md"}},"notes":[]}
JSON_EOF

# run_spawn <gated: 1|0> <prompt> - runs spawn-guard.sh and echoes its exit code.
run_spawn() {
	local gated="$1" prompt="$2" payload rc=0
	payload=$(jq -nc --arg p "$prompt" \
		'{tool_name:"Task",tool_input:{subagent_type:"loom-software-developer",model:"haiku",description:"d",prompt:$p}}')
	if [[ "$gated" -eq 1 ]]; then
		(cd "$CWD" && printf '%s' "$payload" | env -i PATH="$PATH" HOME="$HOME_DIR" \
			TMPDIR="$d/tmpdir" LOOM_WORK_DIR="$WORK" LOOM_STAGE_ID=stage-x LOOM_MAIN_AGENT_PID=$$ \
			bash "$HOOK" 2>"$d/stderr") >"$d/stdout" || rc=$?
	else
		(cd "$CWD" && printf '%s' "$payload" | env -i PATH="$PATH" HOME="$HOME_DIR" \
			TMPDIR="$d/tmpdir" LOOM_WORK_DIR="$WORK" \
			bash "$HOOK" 2>"$d/stderr") >"$d/stdout" || rc=$?
	fi
	printf '%s\n' "$rc"
}

HELD_PROMPT="Read doc/plans/briefs/p/s/w2-py.md and implement it"
RESOLVED_PROMPT="Read doc/plans/briefs/p/s/w1-rust.md and implement it"

# (a) Held unit under the gate exits 2 with the refusal and amend command.
rc=$(run_spawn 1 "$HELD_PROMPT")
[[ "$rc" == 2 ]] || fail "(a) held unit under gate exited $rc, expected 2; stderr=$(cat "$d/stderr")"
grep -q "is held:" "$d/stderr" || fail "(a) stderr missing 'is held:': $(cat "$d/stderr")"
grep -q "loom stage units amend stage-x u-py" "$d/stderr" || fail "(a) stderr missing amend command: $(cat "$d/stderr")"

# (b) Same payload without LOOM_STAGE_ID and LOOM_MAIN_AGENT_PID does not exit 2.
rc=$(run_spawn 0 "$HELD_PROMPT")
[[ "$rc" != 2 ]] || fail "(b) ungated spawn was refused (exit 2); stderr=$(cat "$d/stderr")"

# (c) Prompt naming a resolved unit under the gate does not exit 2.
rc=$(run_spawn 1 "$RESOLVED_PROMPT")
[[ "$rc" != 2 ]] || fail "(c) resolved unit under gate was refused (exit 2); stderr=$(cat "$d/stderr")"

# (d) Symlinked state.json is never read and does not exit 2.
cp "$STATE_FILE" "$d/state-copy.json"
rm -f "$STATE_FILE"
ln -s "$d/state-copy.json" "$STATE_FILE"
rc=$(run_spawn 1 "$HELD_PROMPT")
[[ "$rc" != 2 ]] || fail "(d) symlinked state.json refused the spawn (exit 2); stderr=$(cat "$d/stderr")"

echo "PASS"
