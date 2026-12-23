#!/usr/bin/env bash
# spawn-guard.sh - PreToolUse hook (matchers: Task, Agent) that makes subagent
# model selection visible and explicit.
#
# Claude Code's auto permission mode refused Agent calls whose input a
# PreToolUse hook had rewritten, so this hook never rewrites a call: it denies,
# warns, hands a brief over or writes a ledger row. The Rule 5 preamble and the
# briefs reach typed subagents through subagent-start.sh.
#
# An untyped Task/Agent spawn (no subagent_type, or a generic placeholder type)
# inherits the SPAWNING session's model. On an opus stage session that silently
# makes every worker opus, defeating CLAUDE.md Rule 7/hard-stop-6's cheapest-
# capable-tier delegation. This hook:
#   1. ADVISES, on the first spawn of a session, loading the
#      loom-orchestration skill.
#   2. DENIES an untyped spawn with no `model` anywhere, and any untyped spawn
#      in a live loom stage session; with an explicit `model` elsewhere it only
#      warns. Denies a codex:* spawn inside a live loom stage.
#   3. RESOLVES the model of a typed spawn from the agent's own definition (or
#      a built-in table) for the ledger row only; the call is not changed.
#   4. WARNS (never denies) when an explicit `model` escalates above the
#      agent's defined tier. DENIES a loom-code-reviewer spawn whose model or
#      effort differs from the configured ones, naming the values to re-issue with.
#   4c. Inside a daemon-run stage (the stage's unit queue exists, _unit_queue.sh),
#      DENIES a spawn by the main agent that is no admitted unit, naming the
#      units to spawn, and a spawn by a subagent that is no lead engineer; the
#      claim is a rename in `loom hook unit-claim`. Explore, loom-logic-prober
#      and loom-advisor pass.
#   5. Inside a live stage, contract, knowledge or merge session (GATE_PASSED and
#      LOOM_SESSION_TYPE, the kinds subagent-start.sh delivers briefs in)
#      COMPUTES the worker brief of a typed spawn (only this event sees the
#      prompt) and leaves an entry in the brief handoff (_spawn_policy.sh): the
#      brief, or a marker when there is none. subagent-start.sh claims it.
#      Codex plugin agents and loom-code-reviewer get no entry.
#   6. RECORDS every typed spawn to $LOOM_WORK_DIR/subagents/<stage-id>/spawns.jsonl
#      (.loom/work) for `loom subagents` model reports.
#
# Input: JSON from stdin - {"tool_name": "Task"|"Agent", "tool_input": {...},
#        "agent_id": ..., "agent_type": ..., "session_id": ...}
# Exit codes: 0 = allow (optionally with a warning), 1 = jq not
# installed (non-blocking error), 2 = block. Where the unit-queue check (4c)
# applies, a missing jq, an unreadable payload and every other failure are 2.
#
# Output (allow, no issue): nothing on stdout.
# Output (allow, a warning or advisory): one JSON object -
#   {"hookSpecificOutput": {"hookEventName": "PreToolUse",
#     "additionalContext": "LOOM_HOOK_WARN: ..."}}
#   The call's input is never rewritten and no permission decision is set.
# Output (block): human-readable reason on stderr.

# Resolve commands through loom's pinned hook PATH when set (LOOM_HOOK_PATH):
# inherited PATH directories can be writable from a sandboxed session.
PATH="${LOOM_HOOK_PATH:-$PATH}"

set -euo pipefail

source "$(dirname "$0")/_common.sh"
source "$(dirname "$0")/_spawn_policy.sh"
source "$(dirname "$0")/_read_discipline.sh"
source "$(dirname "$0")/_unit_queue.sh"
# --- THE ENFORCEMENT GATE ---------------------------------------------------
# This hook runs in every Claude Code session, loom or not, and LOOM_STAGE_ID
# leaks into plain sessions from the shell a prior loom run exported it into
# (doc/loom/knowledge/mistakes/session-identity-env.md). Gated on it alone, an
# untyped spawn would be hard-blocked with no orchestrator anywhere to fix it.
# LOOM_MAIN_AGENT_PID must ALSO be a live ancestor of this process
# (is_ancestor, _common.sh): only then does anything below deny; everywhere
# else each would-be denial degrades to a LOOM_HOOK_WARN and the call proceeds.
GATE_PASSED=0
if [[ -n "${LOOM_STAGE_ID:-}" && -n "${LOOM_MAIN_AGENT_PID:-}" ]] && is_ancestor "$LOOM_MAIN_AGENT_PID"; then
	GATE_PASSED=1
fi

# Under the unit-queue check (4c) the hook fails closed: a missing jq or an
# unreadable payload refuses, and no other failure may end it with a status
# Claude Code lets the call through on. Everywhere else it fails open.
QUEUE_APPLIES=0
if loom_unit_queue_applies "$GATE_PASSED"; then
	QUEUE_APPLIES=1
	trap 'rc=$?; if [[ $rc -ne 0 && $rc -ne 2 ]]; then exit 2; fi' EXIT
	loom_read_payload_or_block 1 "spawn-guard.sh"
else
	loom_warn_no_jq "spawn-guard.sh"
	INPUT_JSON=$(loom_read_input 1 2>/dev/null || true)
fi

TOOL_NAME=$(printf '%s' "$INPUT_JSON" | jq -r '.tool_name // empty' 2>/dev/null || true)
# Two JSON documents on stdin give a name of two lines, which matches no arm below.
if [[ $QUEUE_APPLIES -eq 1 && (-z "$TOOL_NAME" || "$TOOL_NAME" == *$'\n'*) ]]; then
	echo "⛔ BLOCKED: this stage runs a unit queue and the payload's tool name is not one line, so the call is refused." >&2
	exit 2
fi
case "$TOOL_NAME" in
Task | Agent) ;;
*) exit 0 ;;
esac

AGENT_TYPE_REQ=$(printf '%s' "$INPUT_JSON" | jq -r '.tool_input.subagent_type // empty' 2>/dev/null || true)
MODEL_REQ=$(printf '%s' "$INPUT_JSON" | jq -r '.tool_input.model // empty' 2>/dev/null || true)
DESCRIPTION=$(printf '%s' "$INPUT_JSON" | jq -r '.tool_input.description // empty' 2>/dev/null || true)
EFFORT_REQ=$(printf '%s' "$INPUT_JSON" | jq -r '.tool_input.effort | strings' 2>/dev/null || true)
TOOL_INPUT=$(printf '%s' "$INPUT_JSON" | jq -c '.tool_input // null' 2>/dev/null || true)
[[ -n "$TOOL_INPUT" ]] || TOOL_INPUT="null"

RAW_AGENT_ID=$(printf '%s' "$INPUT_JSON" | jq -r '.agent_id // empty' 2>/dev/null || true)
PAYLOAD_SID=$(printf '%s' "$INPUT_JSON" | jq -r '.session_id // empty' 2>/dev/null || true)
PROMPT_ID=$(printf '%s' "$INPUT_JSON" | jq -r '.prompt_id // empty' 2>/dev/null || true)
CALLER="$RAW_AGENT_ID"
if [[ -z "$CALLER" ]]; then
	CALLER=$(printf '%s' "$INPUT_JSON" | jq -r '.agent_type // empty' 2>/dev/null || true)
fi
[[ -n "$CALLER" ]] || CALLER="main"

# --- 1. ADVISE ONCE PER SESSION (per agent, ledger kind `spawns`) -----------
# Shown only once its ledger row is written: an unwritable ledger stays silent.
ADVISORY=""
note_first_spawn() {
	local ledger
	ledger=$(_loom_ledger_file "spawns" "$(_loom_sanitize_agent_id "$RAW_AGENT_ID")" "${PAYLOAD_SID:-unknown}")
	if [[ -s "$ledger" ]]; then return 0; fi
	_loom_ledger_append "$ledger" "advised"
	if [[ -s "$ledger" ]]; then
		ADVISORY='Load the `loom-orchestration` skill before delegating if it is not loaded yet.'
	fi
	return 0
}
note_first_spawn

# hook_context <warn-text> - Echo the additionalContext body: the warning as a
# LOOM_HOOK_WARN line, then the advisory line; either may be absent.
hook_context() {
	local out="" nl=$'\n'
	if [[ -n "$1" ]]; then out="LOOM_HOOK_WARN: $1"; fi
	if [[ -n "$ADVISORY" ]]; then out="${out:+${out}${nl}}${ADVISORY}"; fi
	printf '%s' "$out"
}

if loom_native_lane_spawn "$AGENT_TYPE_REQ" "$GATE_PASSED"; then exit 2; fi # header item 2

# --- 2. DENY: UNTYPED SPAWN --------------------------------------------------
# ENFORCEMENT GATE passes: deny. Elsewhere deny when no `model` is requested (the
# spawn would inherit the spawning session's model); with an explicit `model` only warn.
TYPED_AGENTS='loom-software-engineer (sonnet, default) / loom-senior-software-engineer (opus) / loom-lead-engineer (opus, leads a sub-system team of at most 3) / loom-software-developer (haiku) / loom-code-reviewer / loom-logic-prober (opus, scratch probes) / loom-advisor (fable, read-only) / Explore (haiku; sonnet to read behaviour)'
if [[ -z "$MODEL_REQ" ]]; then
	if [[ $GATE_PASSED -eq 1 ]]; then
		UNTYPED_MSG="Untyped spawn inherits the model of the spawning session. Use ${TYPED_AGENTS}. Pass \`model\` only to escalate, and record why."
	else
		UNTYPED_MSG="Untyped spawn with no \`model\` inherits the model of the spawning session. Spawn by agent type: ${TYPED_AGENTS}; or pass \`model\` (sonnet is the usual choice)."
	fi
else
	UNTYPED_MSG="Generic agent type '${AGENT_TYPE_REQ:-none}' spawned with explicit model '${MODEL_REQ}'. Spawn by agent type instead: ${TYPED_AGENTS}; pass \`model\` to a typed agent only to escalate, and record why."
fi

case "$AGENT_TYPE_REQ" in
"" | general-purpose | claude | Plan)
	if [[ $GATE_PASSED -eq 1 || -z "$MODEL_REQ" ]]; then
		loom_debug "DEBUG: BLOCKED untyped spawn agent_type='${AGENT_TYPE_REQ}'"
		{
			printf '⛔ BLOCKED: untyped subagent spawn.\n\n'
			printf '%s\n' "$UNTYPED_MSG"
			if [[ -n "$ADVISORY" ]]; then printf '%s\n' "$ADVISORY"; fi
		} >&2
		exit 2
	fi
	jq -nc --arg ctx "$(hook_context "$UNTYPED_MSG")" \
		'{hookSpecificOutput: {hookEventName: "PreToolUse", additionalContext: $ctx}}'
	exit 0
	;;
esac

# --- 3. NO MODEL -> RESOLVE IT FOR THE LEDGER, or 4. EXPLICIT MODEL -> CHECK ESCALATION
# A typed spawn with no model is not rewritten: Claude Code applies the agent
# definition's model, else the built-in type's default. MODEL feeds the ledger row.
MODEL=""
MODEL_SOURCE=""
WARN_ESCALATION=""
RESOLVED_TIER=""
RESOLVE_SOURCE=""
WARN_REVIEWER=""

if [[ -z "$MODEL_REQ" ]]; then
	if resolve_defined_tier "$AGENT_TYPE_REQ"; then
		MODEL="$RESOLVED_TIER"
		MODEL_SOURCE="$RESOLVE_SOURCE"
	fi
else
	MODEL="$MODEL_REQ"
	MODEL_SOURCE="explicit"

	if resolve_defined_tier "$AGENT_TYPE_REQ"; then
		DEFINED_TIER="$RESOLVED_TIER"
		req_rank=$(tier_rank "$MODEL_REQ")
		# Table-resolved Explore spans haiku (locate) and sonnet (read behaviour):
		# only a model above sonnet is an escalation. A definition file keeps its tier.
		if [[ "$AGENT_TYPE_REQ" == Explore && "$RESOLVE_SOURCE" == table ]]; then DEFINED_TIER="sonnet"; fi
		def_rank=$(tier_rank "$DEFINED_TIER")
		# -1 means "cannot compare" (e.g. a raw model id, not a tier name) -
		# never warn on an unresolvable comparison, only on a proven escalation.
		if [[ "$req_rank" -ge 0 && "$def_rank" -ge 0 && "$req_rank" -gt "$def_rank" ]]; then
			WARN_ESCALATION="explicit model '${MODEL_REQ}' on ${AGENT_TYPE_REQ} (defined tier: ${DEFINED_TIER}) is an escalation above the agent's tier - Rule 7 point 4 requires evidence; record it with loom memory decision"
		fi
	fi
fi

# --- 4b. REVIEWER MODEL FROM CONFIG ------------------------------------------
# loom-code-reviewer must run the operator-configured model and effort. The call
# is compared with them (loom_reviewer_model_override, _spawn_policy.sh) and a
# difference is denied with the values to re-issue with; a delegate failure sets
# WARN_REVIEWER and lets the call through.
EFFORT=""
if [[ "$AGENT_TYPE_REQ" == loom-code-reviewer ]]; then
	LOOM_SPAWN_MODEL="$MODEL" LOOM_SPAWN_EFFORT="$EFFORT" LOOM_SPAWN_DENY=""
	LOOM_SPAWN_MODEL_SOURCE="$MODEL_SOURCE"
	LOOM_SPAWN_WARN_ESCALATION="$WARN_ESCALATION" LOOM_SPAWN_WARN_REVIEWER="$WARN_REVIEWER"
	loom_reviewer_model_override "$MODEL_REQ" "$EFFORT_REQ"
	if [[ -n "$LOOM_SPAWN_DENY" ]]; then
		loom_debug "DEBUG: BLOCKED loom-code-reviewer spawn with a model or effort off the configured pair"
		{
			printf '⛔ BLOCKED: %s\n' "$LOOM_SPAWN_DENY"
			if [[ -n "$ADVISORY" ]]; then printf '%s\n' "$ADVISORY"; fi
		} >&2
		exit 2
	fi
	MODEL="$LOOM_SPAWN_MODEL" EFFORT="$LOOM_SPAWN_EFFORT"
	MODEL_SOURCE="$LOOM_SPAWN_MODEL_SOURCE"
	WARN_ESCALATION="$LOOM_SPAWN_WARN_ESCALATION" WARN_REVIEWER="$LOOM_SPAWN_WARN_REVIEWER"
fi

WARN_TEXT="$WARN_ESCALATION"
if [[ -n "$WARN_REVIEWER" ]]; then WARN_TEXT="${WARN_TEXT:+${WARN_TEXT} | }${WARN_REVIEWER}"; fi

# --- 4c. UNIT QUEUE (header item 4c) ------------------------------------------
# Last of the denials: a claimed unit always belongs to a call that goes ahead.
loom_unit_queue_check "$INPUT_JSON" "$AGENT_TYPE_REQ" "$GATE_PASSED"
if [[ -n "$LOOM_UNIT_QUEUE_DENY" ]]; then
	loom_debug "DEBUG: BLOCKED spawn outside the stage's unit queue"
	{
		printf '⛔ BLOCKED: %s\n' "$LOOM_UNIT_QUEUE_DENY"
		if [[ -n "$ADVISORY" ]]; then printf '%s\n' "$ADVISORY"; fi
	} >&2
	exit 2
fi

# --- 5. WORKER BRIEF HANDOFF (header item 5) ----------------------------------
# Every spawn here leaves an entry, a marker when the optional brief is empty,
# so a refused spawn's leftover is never the one entry the next start claims.
case "${LOOM_SESSION_TYPE:-}" in
stage | contract | knowledge | merge)
	if [[ $GATE_PASSED -eq 1 && "$AGENT_TYPE_REQ" != codex:* && "$AGENT_TYPE_REQ" != loom-code-reviewer ]]; then
		loom_worker_brief "$INPUT_JSON" "$TOOL_INPUT" "$GATE_PASSED" "$AGENT_TYPE_REQ"
		loom_brief_handoff_put "$LOOM_SPAWN_WORKER_BRIEF_JSON" "$PAYLOAD_SID" "$PROMPT_ID" "$AGENT_TYPE_REQ"
	fi
	;;
esac

# emit_result - Print ONE hookSpecificOutput object with the warning and
# advisory context, or nothing.
emit_result() {
	local ctx
	ctx=$(hook_context "$WARN_TEXT")
	if [[ -n "$ctx" ]]; then
		jq -nc --arg ctx "$ctx" \
			'{hookSpecificOutput: {hookEventName: "PreToolUse", additionalContext: $ctx}}'
	fi
	return 0
}
emit_result

# --- 6. RECORD THE SPAWN -----------------------------------------------------
# Contract C1: `loom subagents` reads this file - key order and names below
# must not change. Writes mirror loom_lifecycle_append (_lifecycle.sh): plain
# mkdir/redirection (the state directory is a SYMLINK in a worktree, and loom's
# safe-write opens roots O_NOFOLLOW), a symlinked target is refused, and every
# step is best-effort so recording never changes the decision made above.
record_spawn() {
	local work_dir="${LOOM_WORK_DIR:-}" stage_id="${LOOM_STAGE_ID:-}"
	[[ -n "$work_dir" && -n "$stage_id" ]] || return 0

	case "$stage_id" in
	*[!A-Za-z0-9._-]* | "" | "." | "..")
		loom_debug "spawn-guard: skipping record - LOOM_STAGE_ID has unsafe characters: $stage_id"
		return 0
		;;
	esac

	local dir="${work_dir}/subagents/${stage_id}"
	mkdir -p -m 700 "$dir" 2>/dev/null || return 0
	chmod 700 "$dir" 2>/dev/null || true

	local file="${dir}/spawns.jsonl"
	if [[ -L "$file" ]]; then
		loom_debug "spawn-guard: skipping record - $file is a symlink"
		return 0
	fi

	# The effort the subagent runs at: the reviewer's configured effort (equal to
	# the caller's once the call passes), else the caller's, else the
	# agent definition's default, else the parent session's own effort (which
	# loom exports as LOOM_SESSION_EFFORT; a subagent without one inherits it);
	# empty when none is known.
	local effort="${EFFORT:-}"
	[[ -n "$effort" ]] || effort=$(printf '%s' "$TOOL_INPUT" | jq -r '.effort | strings' 2>/dev/null || true)
	[[ -n "$effort" ]] || effort=$(resolve_defined_effort "$AGENT_TYPE_REQ" || true)
	[[ -n "$effort" ]] || effort="${LOOM_SESSION_EFFORT:-}"

	local ts line
	ts=$(date -u +"%Y-%m-%dT%H:%M:%S.000Z")
	line=$(jq -nc \
		--arg ts "$ts" \
		--arg stage_id "$stage_id" \
		--arg session_id "${LOOM_SESSION_ID:-}" \
		--arg caller "$CALLER" \
		--arg agent_type "$AGENT_TYPE_REQ" \
		--arg model "${MODEL:-}" \
		--arg model_source "${MODEL_SOURCE:-}" \
		--arg effort "$effort" \
		--arg description "${DESCRIPTION:-}" \
		'{ts: $ts, stage_id: $stage_id, session_id: $session_id, caller: $caller, agent_type: $agent_type, model: $model, model_source: $model_source, effort: $effort, description: $description}' \
		2>/dev/null || true)

	if [[ -n "$line" ]]; then
		printf '%s\n' "$line" >>"$file" 2>/dev/null ||
			loom_debug "spawn-guard: ledger append failed for $file"
		chmod 600 "$file" 2>/dev/null || true
	else
		loom_debug "spawn-guard: skipping record - jq -n failed for caller=$CALLER agent_type=$AGENT_TYPE_REQ"
	fi
	return 0
}
record_spawn

exit 0
