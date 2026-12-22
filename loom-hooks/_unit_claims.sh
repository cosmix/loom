#!/usr/bin/env bash
# Shared hook helpers; Bash 3.2 compatible.
if [[ "${_LOOM_UNIT_CLAIMS_LOADED:-}" == 1 ]]; then return 0; fi
_LOOM_UNIT_CLAIMS_LOADED=1

# loom_held_unit_spawn TOOL_INPUT_JSON GATE_PASSED - Deny a Claude subagent
# spawn whose prompt names the brief path of a held unit in this stage's
# unit-claims record. Prints the refusal to stderr and returns 0 to deny;
# returns 1 to allow (advisory: fails open on any missing, unsafe, oversized,
# symlinked or unreadable record).
loom_held_unit_spawn() {
	[[ "${2:-0}" -eq 1 ]] || return 1

	local work_dir="${LOOM_WORK_DIR:-}" stage_id="${LOOM_STAGE_ID:-}"
	[[ -n "$work_dir" && -n "$stage_id" ]] || return 1
	case "$stage_id" in
	*[!A-Za-z0-9_-]*) return 1 ;;
	esac

	local state="${work_dir}/unit-claims/${stage_id}/state.json"
	[[ -f "$state" && ! -L "$state" ]] || return 1
	local size
	size=$(wc -c <"$state" 2>/dev/null) || return 1
	[[ -n "$size" && "$size" -le 1048576 ]] || return 1

	local prompt
	prompt=$(printf '%s' "$1" | jq -r '.prompt // empty' 2>/dev/null) || return 1
	[[ -n "$prompt" ]] || return 1

	local rows
	rows=$(jq -r '.units // {} | to_entries[] | select(.value.state == "held" and ((.value.brief // "") != "")) | [(.key | gsub("[[:cntrl:]]"; " ")), (.value.brief | gsub("[[:cntrl:]]"; " ")), ((.value.failures[0] // "no reason recorded") | gsub("[[:cntrl:]]"; " "))] | @tsv' "$state" 2>/dev/null) || return 1
	[[ -n "$rows" ]] || return 1

	local unit brief reason
	while IFS=$'\t' read -r unit brief reason; do
		if [[ -n "$brief" && "$prompt" == *"$brief"* ]]; then
			printf '%s\n' "BLOCKED: unit ${unit} is held: ${reason}; run loom stage units amend ${stage_id} ${unit} [--owns <path>]... [--creates <symbol>]... [--changes <symbol>]... with only the flags for the failed claim (each replaces that whole list) and spawn it again." >&2 || true
			return 0
		fi
	done <<<"$rows"

	return 1
}
