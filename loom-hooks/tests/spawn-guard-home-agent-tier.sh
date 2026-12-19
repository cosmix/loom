#!/usr/bin/env bash
# spawn-guard.sh resolves an agent's model tier from <cwd>/.claude/agents/<type>.md
# first, then falls back to ~/.claude/agents/<type>.md. The tier lands in the
# spawns.jsonl row; the call itself is not rewritten.
set -euo pipefail

unset LOOM_STAGE_ID LOOM_SESSION_ID LOOM_WORK_DIR LOOM_SESSION_TYPE LOOM_MAIN_AGENT_PID
d=$(mktemp -d "${TMPDIR:-/tmp}/spawn-tier.XXXXXX") && [[ -n "$d" ]]
d=$(cd "$d" && pwd -P)
trap 'rm -rf "$d"' EXIT

HOOK="$(cd "$(dirname "$0")/.." && pwd)/spawn-guard.sh"
HOME_DIR="$d/home"
CWD="$d/cwd"

fail() {
	echo "FAIL: $*" >&2
	exit 1
}

WORK="$d/work"
LEDGER="$WORK/subagents/test-stage/spawns.jsonl"
mkdir -p "$HOME_DIR/.claude/agents" "$CWD/.claude/agents" "$WORK"
printf -- '---\nname: probe-agent\nmodel: opus\n---\n' >"$HOME_DIR/.claude/agents/probe-agent.md"

# spawn_model - the model recorded in the ledger row for a probe-agent spawn from
# $CWD with the ledger environment only (no LOOM_MAIN_AGENT_PID, so the stage gate
# stays closed and no host `loom` is called); fails when the hook rewrote the call.
spawn_model() {
	local payload out
	payload=$(jq -nc '{tool_name:"Task",tool_input:{subagent_type:"probe-agent",description:"d",prompt:"p"}}')
	rm -f "$LEDGER"
	out=$(cd "$CWD" && printf '%s' "$payload" | env -i PATH="$PATH" HOME="$HOME_DIR" TMPDIR="$d" \
		LOOM_STAGE_ID=test-stage LOOM_WORK_DIR="$WORK" LOOM_SESSION_ID=test-session \
		bash "$HOOK" 2>/dev/null) || true
	if jq -e '.hookSpecificOutput.updatedInput' <<<"${out:-null}" >/dev/null 2>&1; then
		fail "spawn-guard rewrote the call"
	fi
	[[ -f "$LEDGER" ]] || fail "no ledger row written"
	jq -r '.model + "/" + .model_source' "$LEDGER"
}

[[ $(spawn_model) == opus/definition ]] || fail "spawn-guard did not fall back to ~/.claude/agents"

printf -- '---\nname: probe-agent\nmodel: haiku\n---\n' >"$CWD/.claude/agents/probe-agent.md"
[[ $(spawn_model) == haiku/definition ]] || fail "spawn-guard did not prefer the project agent definition"

echo "PASS"
