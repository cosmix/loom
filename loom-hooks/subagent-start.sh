#!/usr/bin/env bash
# subagent-start.sh - Claude Code SubagentStart hook for loom
#
# Fires when a Task/Agent subagent starts. Paired with subagent-stop.sh (which
# records completion) and spawn-guard.sh (which records the spawn REQUEST from
# the caller's side) so `loom subagents` can correlate a spawn with its start
# and its completion by agent id.
#
# Input: JSON from stdin, e.g.
#   {"agent_id": "...", "agent_type": "loom-software-engineer",
#    "session_id": "<claude-parent-uuid>",
#    "transcript_path": ".../<claude-parent-uuid>.jsonl", ...}
#
# transcript_path is the PARENT session's transcript, per the Claude Code hooks
# reference; SubagentStop alone names the worker's own agent_transcript_path.
# Nothing here reads a transcript: the worker's file may not exist yet; the hook
# derives its path from the parent transcript path, using the same layout rule
# as subagent-stop.sh.
#
# Environment variables (set by loom worktree settings, PARENT session's own):
#   LOOM_SESSION_TYPE   - stage, contract or knowledge for the ledger part
#   LOOM_MAIN_AGENT_PID - must be a live ancestor of this hook
#   LOOM_STAGE_ID    - The stage being executed
#   LOOM_SESSION_ID  - The parent session ID
#   LOOM_WORK_DIR    - Path to the state directory (.loom/work)
#
# Actions:
#   In every session, for a typed agent (not general-purpose, claude, Plan or
#   codex:*), prints the Rule 5 preamble (_subagent-preamble.txt beside this
#   script) as SubagentStart additionalContext. The hook sees no prompt, so a
#   brief that already carries the preamble gets it twice.
#   In a live stage, contract or knowledge session only, appends one record to $LOOM_WORK_DIR/subagents/<stage-id>/starts.jsonl
#   Captures a reviewer's start fingerprint (loom hook review-start)
#   Records the rounds of reviewers with a dropped stop (loom hook review-sweep)
#
# Stdout is exactly one JSON object (the preamble) or nothing.
# Must never block: every path below ends in `exit 0`, and every write is
# best-effort so a failure here can never fail the subagent's start.

# Resolve commands through loom's pinned hook PATH when set (LOOM_HOOK_PATH):
# inherited PATH directories can be writable from a sandboxed session.
PATH="${LOOM_HOOK_PATH:-$PATH}"

set -euo pipefail
umask 077

source "$(dirname "$0")/_common.sh"
source "$(dirname "${BASH_SOURCE[0]}")/_bounded.sh"

INPUT_JSON=$(loom_read_input 1 2>/dev/null || true)
AGENT_TYPE=$(printf '%s' "$INPUT_JSON" | jq -r '.agent_type // empty' 2>/dev/null || true)

# emit_preamble - Print the preamble as additionalContext (Claude Code caps one
# string at 10,000 characters; the file is far below). An unreadable or empty
# file, or a failing jq, prints nothing.
emit_preamble() {
	local text
	case "$AGENT_TYPE" in
	"" | general-purpose | claude | Plan | codex:*) return 0 ;;
	esac
	text=$(cat -- "$(dirname "$0")/_subagent-preamble.txt" 2>/dev/null) || text=""
	[[ -n "$text" ]] || return 0
	jq -nc --arg ctx "$text" \
		'{hookSpecificOutput: {hookEventName: "SubagentStart", additionalContext: $ctx}}' 2>/dev/null ||
		loom_debug "subagent-start: preamble jq failed"
	return 0
}
emit_preamble

# This hook runs in every session, and the stage variables leak into plain ones
# from a shell a prior loom run exported them into
# (doc/loom/knowledge/mistakes/session-identity-env.md). The ledger part runs only
# in a live Stage, Contract or Knowledge session (the kinds whose capsule
# registered this event before the global table did): LOOM_SESSION_TYPE, set by
# the launcher (wrapper.rs), excludes merge and adjudication, and
# LOOM_MAIN_AGENT_PID must be a live ancestor (is_ancestor), as in spawn-guard.sh.
case "${LOOM_SESSION_TYPE:-}" in
stage | contract | knowledge) ;;
*)
	loom_debug "subagent-start: skipping - session kind '${LOOM_SESSION_TYPE:-}' keeps no ledger"
	exit 0
	;;
esac
if [[ -z "${LOOM_MAIN_AGENT_PID:-}" ]] || ! is_ancestor "$LOOM_MAIN_AGENT_PID"; then
	loom_debug "subagent-start: skipping - no live loom main agent above this hook"
	exit 0
fi
if [[ -z "${LOOM_WORK_DIR:-}" ]] || [[ -z "${LOOM_STAGE_ID:-}" ]] || \
	[[ -z "${LOOM_SESSION_ID:-}" ]] || [[ ! -d "${LOOM_WORK_DIR}" ]]; then
	loom_debug "subagent-start: skipping - not a loom session or work dir missing"
	exit 0
fi

case "$LOOM_STAGE_ID" in
*[!A-Za-z0-9._-]* | "")
	loom_debug "subagent-start: skipping - LOOM_STAGE_ID has unsafe characters: $LOOM_STAGE_ID"
	exit 0
	;;
esac
case "$LOOM_SESSION_ID" in
*[!A-Za-z0-9._-]* | "")
	loom_debug "subagent-start: skipping - LOOM_SESSION_ID has unsafe characters: $LOOM_SESSION_ID"
	exit 0
	;;
esac

if ! command -v jq &>/dev/null; then
	loom_debug "subagent-start: skipping - jq not available"
	exit 0
fi

AGENT_ID=$(printf '%s' "$INPUT_JSON" | jq -r '.agent_id // empty' 2>/dev/null || true)
PARENT_SESSION_ID=$(printf '%s' "$INPUT_JSON" | jq -r '.session_id // empty' 2>/dev/null || true)
TRANSCRIPT_PATH=$(printf '%s' "$INPUT_JSON" | jq -r '.transcript_path // empty' 2>/dev/null || true)

case "$AGENT_ID" in
*[!A-Za-z0-9._-]* | "")
	loom_debug "subagent-start: skipping - AGENT_ID missing or has unsafe characters: $AGENT_ID"
	exit 0
	;;
esac
case "$PARENT_SESSION_ID" in
*[!A-Za-z0-9._-]* | "")
	loom_debug "subagent-start: skipping - payload session_id missing or has unsafe characters: $PARENT_SESSION_ID"
	exit 0
	;;
esac

# Same write discipline as subagent-stop.sh:124-137 - plain mkdir/redirection,
# never a Rust/loom CLI path (the state directory is a SYMLINK inside a
# worktree and loom's safe-write opens roots O_NOFOLLOW), a symlinked target
# refused, every step best-effort.
SUBAGENTS_DIR="${LOOM_WORK_DIR}/subagents/${LOOM_STAGE_ID}"
mkdir -p -m 700 "$SUBAGENTS_DIR" 2>/dev/null || {
	loom_debug "subagent-start: skipping - cannot create $SUBAGENTS_DIR"
	exit 0
}
chmod 700 "$SUBAGENTS_DIR" 2>/dev/null || true

STARTS_FILE="${SUBAGENTS_DIR}/starts.jsonl"
if [[ -L "$STARTS_FILE" ]]; then
	loom_debug "subagent-start: skipping - $STARTS_FILE is a symlink"
	exit 0
fi

# The worker's transcript sits beside the parent's, under
# <parent-session>/subagents/. A parent path that is not absolute, holds a `..`
# component or names another session leaves WORKER_TRANSCRIPT empty. A session id
# of `.` or `..` passes the charset check above but would become a path component.
WORKER_TRANSCRIPT=""
case "$PARENT_SESSION_ID" in
. | ..) ;;
*)
	case "/$TRANSCRIPT_PATH/" in
	*/../*) ;;
	*)
		if [[ "$TRANSCRIPT_PATH" == /* &&
			"${TRANSCRIPT_PATH##*/}" == "${PARENT_SESSION_ID}.jsonl" ]]; then
			WORKER_TRANSCRIPT="${TRANSCRIPT_PATH%.jsonl}/subagents/agent-${AGENT_ID}.jsonl"
		fi
		;;
	esac
	;;
esac

TIMESTAMP=$(date -u +"%Y-%m-%dT%H:%M:%S.000Z")
START_JSON=$(jq -nc \
	--arg agent_id "$AGENT_ID" \
	--arg agent_type "$AGENT_TYPE" \
	--arg stage_id "$LOOM_STAGE_ID" \
	--arg parent_session_id "$PARENT_SESSION_ID" \
	--arg loom_session_id "$LOOM_SESSION_ID" \
	--arg ts "$TIMESTAMP" \
	--arg worker_transcript "$WORKER_TRANSCRIPT" \
	'{agent_id: $agent_id, agent_type: $agent_type, stage_id: $stage_id, parent_session_id: $parent_session_id, loom_session_id: $loom_session_id, ts: $ts}
	+ (if $worker_transcript == "" then {} else {worker_transcript_path: $worker_transcript} end)' \
	2>/dev/null || true)

if [[ -n "$START_JSON" ]]; then
	printf '%s\n' "$START_JSON" >>"$STARTS_FILE" 2>/dev/null ||
		loom_debug "subagent-start: ledger append failed for $STARTS_FILE"
	chmod 600 "$STARTS_FILE" 2>/dev/null || true
else
	loom_debug "subagent-start: skipping - jq -n failed for agent $AGENT_ID"
fi

# The exact reviewer invocation, keyed on stage, session and agent, gets a
# worktree fingerprint before its first turn. A missing snapshot makes the later
# harvest fail closed; it never substitutes the tree seen at SubagentStop for the
# tree at review start.
if [[ "$AGENT_TYPE" == "loom-code-reviewer" && -n "$START_JSON" ]] &&
	command -v "${LOOM_BIN:-loom}" &>/dev/null; then
	REVIEW_INPUT=$(jq -nc --arg stage_id "$LOOM_STAGE_ID" \
		--arg session_id "$PARENT_SESSION_ID" --arg agent_id "$AGENT_ID" \
		'{stage_id:$stage_id,session_id:$session_id,agent_id:$agent_id}' 2>/dev/null || true)
	if [[ -n "$REVIEW_INPUT" ]]; then
		REVIEW_STATUS=0
		REVIEW_OUTPUT=$(printf '%s' "$REVIEW_INPUT" | LOOM_HOOK_CONTEXT=1 \
			loom_run_bounded 10 "${LOOM_BIN:-loom}" hook review-start 2>&1) || REVIEW_STATUS=$?
		if ((REVIEW_STATUS != 0)); then
			loom_debug "subagent-start: review start capture failed (exit $REVIEW_STATUS): $REVIEW_OUTPUT"
		fi
	fi
fi

# A reviewer whose SubagentStop was dropped records its round here: this hook
# runs outside the sandbox and before the new worker's first turn, while the tree
# can still match the one that reviewer read. Best effort and silent. Its bound,
# with those above, stays inside Claude Code's hook time limit.
if command -v "${LOOM_BIN:-loom}" &>/dev/null; then
	LOOM_HOOK_CONTEXT=1 loom_run_bounded 10 "${LOOM_BIN:-loom}" hook review-sweep \
		</dev/null >/dev/null 2>&1 || loom_debug "subagent-start: review sweep failed"
fi

exit 0
