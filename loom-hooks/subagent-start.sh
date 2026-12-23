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
#   LOOM_SESSION_TYPE   - stage, contract, knowledge or merge for the ledger part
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
#   In a live stage, contract, knowledge or merge session (briefs_gate) the same
#   context also carries the worker brief spawn-guard.sh computed at PreToolUse,
#   claimed from the brief handoff (_spawn_policy.sh) when it holds exactly one
#   pending entry for this start's key, or for a
#   loom-code-reviewer the reviewer brief (`loom hook reviewer-brief`), fitted
#   to Claude Code's 10,000-character limit (emit_context).
#   Claude Code fires SubagentStart again for the same agent_id when it resumes
#   an agent (SendMessage). In those sessions an agent_id already in starts.jsonl
#   gets no context and claims nothing (agent_resumed); elsewhere nothing records
#   agent ids, so a resumed agent gets the preamble again.
#   In a live stage, contract, knowledge or merge session only, appends one record to $LOOM_WORK_DIR/subagents/<stage-id>/starts.jsonl
#   Captures a reviewer's start fingerprint (loom hook review-start)
#   Records the rounds of reviewers with a dropped stop (loom hook review-sweep)
#
# Stdout is exactly one JSON object (the preamble and briefs) or nothing.
# Must never block: every path below ends in `exit 0`, and every write is
# best-effort so a failure here can never fail the subagent's start.

# Resolve commands through loom's pinned hook PATH when set (LOOM_HOOK_PATH):
# inherited PATH directories can be writable from a sandboxed session.
PATH="${LOOM_HOOK_PATH:-$PATH}"

set -euo pipefail
umask 077

source "$(dirname "$0")/_common.sh"
source "$(dirname "${BASH_SOURCE[0]}")/_bounded.sh"
source "$(dirname "$0")/_spawn_policy.sh"

INPUT_JSON=$(loom_read_input 1 2>/dev/null || true)
AGENT_TYPE=$(printf '%s' "$INPUT_JSON" | jq -r '.agent_type // empty' 2>/dev/null || true)

# Claude Code caps one additionalContext string at 10,000 characters and swaps a
# longer one for a preview and a file path. The context is measured in bytes
# (never fewer than characters) and composed to fit: the preamble whole, then
# the reviewer brief, then the worker brief in the room left, each brief cut at a
# line boundary with a note when it does not fit (fit_brief).
CONTEXT_MAX_BYTES=10000

# byte_len TEXT - Echo TEXT's length in bytes.
byte_len() { (LC_ALL=C && printf '%s' "${#1}"); }

# fit_brief TEXT ROOM - Echo TEXT when it fits in ROOM bytes; else its leading
# whole lines and a note naming the cut, or nothing when ROOM cannot hold the
# first line and the note.
fit_brief() {
	(
		LC_ALL=C
		text="$1" room="$2" out="" n=0
		[[ -n "$text" ]] || exit 0
		if ((${#text} <= room)); then
			printf '%s' "$text"
			exit 0
		fi
		note="[loom: the rest of this ${#text}-byte brief was cut to fit the ${CONTEXT_MAX_BYTES}-character hook context limit]"
		room=$((room - ${#note} - 1))
		while IFS= read -r line; do
			add=${#line}
			((n == 0)) || add=$((add + 1))
			((${#out} + add <= room)) || break
			if ((n == 0)); then out="$line"; else out="$out"$'\n'"$line"; fi
			n=$((n + 1))
		done <<<"$text"
		((n > 0)) || exit 0
		printf '%s\n%s' "$out" "$note"
	)
}

# safe_id VALUE - Whether VALUE is non-empty and only [A-Za-z0-9._-], the check
# the ledger part below applies to every id it writes.
safe_id() {
	case "$1" in
	*[!A-Za-z0-9._-]* | "") return 1 ;;
	esac
}

# briefs_gate - Whether the briefs apply: spawn-guard.sh's GATE_PASSED (LOOM_STAGE_ID
# set, LOOM_MAIN_AGENT_PID a live ancestor) where the ledger part below records
# this start in starts.jsonl, which agent_resumed reads: a ledger session kind,
# an existing LOOM_WORK_DIR, and safe stage, session, payload session and agent
# ids. Without that row a resumed agent could claim a newer spawn's brief.
briefs_gate() {
	local sid aid
	case "${LOOM_SESSION_TYPE:-}" in
	stage | contract | knowledge | merge) ;;
	*) return 1 ;;
	esac
	[[ -n "${LOOM_MAIN_AGENT_PID:-}" && -n "${LOOM_WORK_DIR:-}" && -d "${LOOM_WORK_DIR:-}" ]] || return 1
	is_ancestor "$LOOM_MAIN_AGENT_PID" && command -v jq &>/dev/null || return 1
	sid=$(printf '%s' "$INPUT_JSON" | jq -r '.session_id // empty' 2>/dev/null) || return 1
	aid=$(printf '%s' "$INPUT_JSON" | jq -r '.agent_id // empty' 2>/dev/null) || return 1
	safe_id "${LOOM_STAGE_ID:-}" && safe_id "${LOOM_SESSION_ID:-}" && safe_id "$sid" && safe_id "$aid"
}

# agent_resumed - Whether starts.jsonl already holds this agent_id: a resumed
# agent, which already has its context and must not claim a newer spawn's brief.
# The ledger rows are `jq -nc` output led by agent_id, and jq escapes every quote
# inside a value, so the fixed string matches a row's start only.
agent_resumed() {
	local id stage="${LOOM_STAGE_ID:-}" ledger
	id=$(printf '%s' "$INPUT_JSON" | jq -r '.agent_id // empty' 2>/dev/null) || return 1
	safe_id "$id" && safe_id "$stage" && [[ "$stage" != . && "$stage" != .. ]] || return 1
	ledger="${LOOM_WORK_DIR:-}/subagents/${stage}/starts.jsonl"
	[[ -n "${LOOM_WORK_DIR:-}" && -f "$ledger" && ! -L "$ledger" ]] || return 1
	grep -qF "{\"agent_id\":\"${id}\"," "$ledger" 2>/dev/null
}

# emit_context - Print the preamble, the worker brief spawn-guard.sh handed over
# and, for a loom-code-reviewer, the reviewer brief (last, as
# agents/loom-code-reviewer.md expects) as one additionalContext string, blank-line
# separated. Nothing for an untyped or Codex plugin agent or a resumed agent; a
# missing part is skipped.
emit_context() {
	local preamble reviewer="" worker="" base room sid prompt_id gated=0
	case "$AGENT_TYPE" in
	"" | general-purpose | claude | Plan | codex:*) return 0 ;;
	esac
	if briefs_gate; then
		if agent_resumed; then return 0; fi
		gated=1
	fi
	preamble=$(cat -- "$(dirname "$0")/_subagent-preamble.txt" 2>/dev/null) || preamble=""
	if ((gated)); then
		loom_reviewer_brief "$AGENT_TYPE"
		if [[ -n "$LOOM_SPAWN_REVIEWER_BRIEF_JSON" ]]; then
			reviewer=$(printf '%s' "$LOOM_SPAWN_REVIEWER_BRIEF_JSON" | jq -r . 2>/dev/null) || reviewer=""
		fi
		sid=$(printf '%s' "$INPUT_JSON" | jq -r '.session_id // empty' 2>/dev/null || true)
		prompt_id=$(printf '%s' "$INPUT_JSON" | jq -r '.prompt_id // empty' 2>/dev/null || true)
		loom_brief_handoff_take "$sid" "$prompt_id" "$AGENT_TYPE"
		worker="$LOOM_HANDOFF_BRIEF"
	fi
	room=$((CONTEXT_MAX_BYTES - $(byte_len "$preamble")))
	[[ -z "$preamble" ]] || room=$((room - 2))
	reviewer=$(fit_brief "$reviewer" "$room")
	base="$preamble"
	[[ -z "$reviewer" ]] || base="${base:+${base}$'\n\n'}${reviewer}"
	room=$((CONTEXT_MAX_BYTES - $(byte_len "$base")))
	[[ -z "$base" ]] || room=$((room - 2))
	worker=$(fit_brief "$worker" "$room")
	[[ -n "$preamble$worker$reviewer" ]] || return 0
	jq -nc --arg p "$preamble" --arg w "$worker" --arg r "$reviewer" \
		'{hookSpecificOutput: {hookEventName: "SubagentStart",
		  additionalContext: ([$p, $w, $r] | map(select(. != "")) | join("\n\n"))}}' 2>/dev/null ||
		loom_debug "subagent-start: context jq failed"
	return 0
}
emit_context

# This hook runs in every session, and the stage variables leak into plain ones
# from a shell a prior loom run exported them into
# (doc/loom/knowledge/mistakes/session-identity-env.md). The ledger part runs only
# in a live Stage, Contract, Knowledge or Merge session: a resolver whose merge
# leaves files due for review spawns a reviewer, and the round needs its start.
# LOOM_SESSION_TYPE, set by the launcher (wrapper.rs), excludes adjudication, and
# LOOM_MAIN_AGENT_PID must be a live ancestor (is_ancestor), as in spawn-guard.sh.
case "${LOOM_SESSION_TYPE:-}" in
stage | contract | knowledge | merge) ;;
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

if ! safe_id "$LOOM_STAGE_ID"; then
	loom_debug "subagent-start: skipping - LOOM_STAGE_ID has unsafe characters: $LOOM_STAGE_ID"
	exit 0
fi
if ! safe_id "$LOOM_SESSION_ID"; then
	loom_debug "subagent-start: skipping - LOOM_SESSION_ID has unsafe characters: $LOOM_SESSION_ID"
	exit 0
fi

if ! command -v jq &>/dev/null; then
	loom_debug "subagent-start: skipping - jq not available"
	exit 0
fi

AGENT_ID=$(printf '%s' "$INPUT_JSON" | jq -r '.agent_id // empty' 2>/dev/null || true)
PARENT_SESSION_ID=$(printf '%s' "$INPUT_JSON" | jq -r '.session_id // empty' 2>/dev/null || true)
TRANSCRIPT_PATH=$(printf '%s' "$INPUT_JSON" | jq -r '.transcript_path // empty' 2>/dev/null || true)

if ! safe_id "$AGENT_ID"; then
	loom_debug "subagent-start: skipping - AGENT_ID missing or has unsafe characters: $AGENT_ID"
	exit 0
fi
if ! safe_id "$PARENT_SESSION_ID"; then
	loom_debug "subagent-start: skipping - payload session_id missing or has unsafe characters: $PARENT_SESSION_ID"
	exit 0
fi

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
