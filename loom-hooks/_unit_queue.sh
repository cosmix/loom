#!/usr/bin/env bash
# _unit_queue.sh - spawn-guard's unit-queue check (decision D4.2). Inside a
# daemon-run stage the main agent spawns only units the daemon admitted; the
# claim itself and every comparison run in `loom hook unit-claim`. Never
# rewrites a call: it only sets LOOM_UNIT_QUEUE_DENY.
if [[ "${_LOOM_UNIT_QUEUE_LOADED:-}" == 1 ]]; then return 0; fi
_LOOM_UNIT_QUEUE_LOADED=1
source "$(dirname "${BASH_SOURCE[0]}")/_lifecycle.sh" || return 1

# Agent types that read and never write: they are no units and pass, whoever
# spawns them (loom-advisor sends Explore). One line per type. The contract
# writer is a companion session, never a subagent of the stage session, so it
# needs no line here.
LOOM_UNIT_QUEUE_EXEMPT_TYPES=(
	Explore
	loom-logic-prober
	loom-advisor
)

# `loom hook unit-claim` states the same rule in its own denials.
LOOM_UNIT_QUEUE_RULE="Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents, and every writing worker is a unit of the queue."
LOOM_UNIT_QUEUE_FALLBACK="this stage runs a unit queue and the unit check could not run (\`loom hook unit-claim\` is missing, failed, timed out or answered malformed output), so the spawn is refused. ${LOOM_UNIT_QUEUE_RULE} Run \`loom subagents watch --queue\` and spawn each unit it names exactly as listed."

LOOM_UNIT_QUEUE_DENY=""
LOOM_UNIT_QUEUE_WORK=""

# loom_unit_queue_applies GATE_PASSED - True inside a daemon-run stage: a live
# stage session, bound to its stage, whose queue path exists. A symlink or a
# directory there counts, so a planted one never switches the check off: the
# command refuses it. Sets LOOM_UNIT_QUEUE_WORK to the resolved work root.
loom_unit_queue_applies() {
	local work="" stage="${LOOM_STAGE_ID:-}" queue=""
	[[ "${1:-0}" == 1 ]] || return 1
	[[ "${LOOM_SESSION_TYPE:-}" == stage ]] || return 1
	work=$(loom_lifecycle_resolve_work_root "${LOOM_WORK_DIR:-}") || return 1
	loom_lifecycle_safe_id "$stage" || return 1
	loom_lifecycle_stage_binding "$work" "$stage" "${LOOM_SESSION_ID:-}" || return 1
	queue="$work/units/$stage/queue.json"
	[[ -e "$queue" || -L "$queue" ]] || return 1
	LOOM_UNIT_QUEUE_WORK="$work"
}

# _loom_unit_queue_ask INPUT_JSON - Put the call to `loom hook unit-claim` and
# set LOOM_UNIT_QUEUE_DENY unless it answers allow or pass.
_loom_unit_queue_ask() {
	local bin="${LOOM_BIN:-loom}" envelope="" verdict="" reason=""
	LOOM_UNIT_QUEUE_DENY="$LOOM_UNIT_QUEUE_FALLBACK"
	if ! command -v "$bin" &>/dev/null; then return 0; fi
	envelope=$(printf '%s' "$1" | LOOM_WORK_DIR="$LOOM_UNIT_QUEUE_WORK" LOOM_HOOK_CONTEXT=1 loom_run_bounded 5 "$bin" hook unit-claim 2>/dev/null) || envelope=""
	if [[ -z "$envelope" || "$envelope" == *$'\n'* ]]; then return 0; fi
	# Slurped, so a second document on the line is malformed too.
	verdict=$(printf '%s' "$envelope" | jq -rs 'if length == 1 and (.[0] | type) == "object" then .[0].verdict | strings else empty end' 2>/dev/null) || verdict=""
	case "$verdict" in
	allow | pass) LOOM_UNIT_QUEUE_DENY="" ;;
	deny)
		reason=$(printf '%s' "$envelope" | jq -r '.reason | strings' 2>/dev/null) || reason=""
		if [[ -n "$reason" ]]; then LOOM_UNIT_QUEUE_DENY="$reason"; fi
		;;
	esac
	return 0
}

# loom_unit_queue_check INPUT_JSON AGENT_TYPE_REQ GATE_PASSED - Set
# LOOM_UNIT_QUEUE_DENY to the refusal, or to empty when the spawn may go ahead.
# Returns 0 on every path: under the caller's `set -e` a non-zero return would
# end the hook with exit 1, and Claude Code lets the call through on that.
loom_unit_queue_check() {
	local exempt="" caller=""
	LOOM_UNIT_QUEUE_DENY=""
	if ! loom_unit_queue_applies "$3"; then return 0; fi
	for exempt in "${LOOM_UNIT_QUEUE_EXEMPT_TYPES[@]}"; do
		if [[ "$2" == "$exempt" ]]; then return 0; fi
	done
	caller=$(printf '%s' "$1" | jq -r '.agent_type // empty' 2>/dev/null) || caller=""
	# A lead's team works inside the lead's unit.
	if [[ "$caller" == loom-lead-engineer ]]; then return 0; fi
	if [[ -n "$caller" || "$(loom_payload_agent_verdict "$1")" == subagent ]]; then
		LOOM_UNIT_QUEUE_DENY="${LOOM_UNIT_QUEUE_RULE} A ${caller:-subagent} worker reports the need to its orchestrator."
		return 0
	fi
	# The main agent, or a payload of unknown shape: checked, never waved through.
	_loom_unit_queue_ask "$1"
	return 0
}
