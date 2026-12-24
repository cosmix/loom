#!/usr/bin/env bash
# Shared hook helpers; Bash 3.2 compatible.
if [[ "${_LOOM_SPAWN_POLICY_LOADED:-}" == 1 ]]; then return 0; fi
_LOOM_SPAWN_POLICY_LOADED=1

# loom_reviewer_model_override MODEL_REQ EFFORT_REQ - spawn-guard's loom-code-reviewer
# model pin. loom-code-reviewer runs the operator-configured model and effort
# ([models] code_reviewer_model / code_reviewer_effort). The call is never
# rewritten (Claude Code's auto mode refused rewritten Agent calls): the
# configured values are compared with the call's effective ones (the call's
# model/effort, else the agent definition's) and a difference sets the caller's
# LOOM_SPAWN_DENY to a refusal naming the exact values to re-issue with. A match sets
# LOOM_SPAWN_MODEL, LOOM_SPAWN_EFFORT, LOOM_SPAWN_MODEL_SOURCE and clears
# LOOM_SPAWN_WARN_ESCALATION. An empty configured effort is not compared. A missing
# binary changes nothing; a failing or malformed `loom hook reviewer-model` sets
# LOOM_SPAWN_WARN_REVIEWER and the call goes ahead unchanged, so a broken
# config.toml is visible to the operator.
loom_reviewer_model_override() {
	local MODEL_REQ="$1" EFFORT_REQ="$2"
	local bin="${LOOM_BIN:-loom}" line errfile err="" reason=""
	local cfg_model cfg_effort have_model have_effort fix
	command -v "$bin" &>/dev/null || return 0
	errfile=$(mktemp "${TMPDIR:-/tmp}/loom-reviewer-model.XXXXXX" 2>/dev/null) || errfile=/dev/null
	if ! line=$(loom_run_bounded 5 "$bin" hook reviewer-model 2>"$errfile"); then
		loom_debug "spawn-guard: reviewer-model timeout or nonzero exit"
		# First stderr line, control characters stripped, capped at 200 chars.
		err=$(head -n 1 "$errfile" 2>/dev/null | LC_ALL=C tr -d '\000-\037\177' | cut -c1-200) || err=""
		reason="${err:+ (${err})}"
	elif [[ "$line" =~ ^model=([a-z0-9.-]+)\ effort=([a-z]*)$ ]]; then
		[[ "$errfile" == /dev/null ]] || rm -f "$errfile"
		cfg_model="${BASH_REMATCH[1]}" cfg_effort="${BASH_REMATCH[2]}"
		have_model="${MODEL_REQ:-${LOOM_SPAWN_MODEL:-}}"
		have_effort="${EFFORT_REQ:-$(resolve_defined_effort loom-code-reviewer || true)}"
		if [[ "$have_model" != "$cfg_model" || (-n "$cfg_effort" && "$have_effort" != "$cfg_effort") ]]; then
			fix="model: ${cfg_model}"
			if [[ -n "$cfg_effort" ]]; then fix="${fix} and effort: ${cfg_effort}"; fi
			LOOM_SPAWN_DENY="loom-code-reviewer runs on model ${cfg_model}${cfg_effort:+ at effort ${cfg_effort}} for this round (models.code_reviewer_* config; the first round of a standard stage also reads models.standard_code_reviewer_model and models.standard_code_reviewer_effort); re-issue the spawn with ${fix}."
			return 0
		fi
		LOOM_SPAWN_MODEL="$cfg_model"
		LOOM_SPAWN_EFFORT="$cfg_effort"
		LOOM_SPAWN_MODEL_SOURCE="config"
		LOOM_SPAWN_WARN_ESCALATION=""
		return 0
	else
		loom_debug "spawn-guard: reviewer-model malformed output"
	fi
	[[ "$errfile" == /dev/null ]] || rm -f "$errfile"
	LOOM_SPAWN_WARN_REVIEWER="loom hook reviewer-model failed${reason}; loom-code-reviewer runs the model the call names, else its frontmatter model. Check models.code_reviewer_model and, for a standard stage, models.standard_code_reviewer_model in ~/.loom/config.toml / .loom/work/config.toml"
}

# _loom_brief_json ENVELOPE MARKER - validates a `loom hook worker-brief` or
# `loom hook reviewer-brief` envelope (MARKER loom-worker-brief or
# loom-reviewer-brief) and prints the brief as a JSON string, or nothing. Valid:
# one line, an object whose keys are exactly `brief` and `nonce`, a 32-hex
# nonce, a non-empty string brief holding exactly one line equal to
# `<!-- MARKER nonce=NONCE -->`. With a third argument `first` the marker line must
# also be the brief's first line and no other line may start, after leading
# whitespace, with `<!-- loom-` (as worker_brief.rs and reviewer_brief.rs check).
_loom_brief_json() {
	local envelope="$1" marker="$2" strict="${3:-}"
	[[ "$envelope" != *$'\n'* ]] || return 0
	printf '%s' "$envelope" | jq -ec --arg marker "$marker" --arg strict "$strict" '
		select(type == "object" and (keys | sort) == ["brief", "nonce"])
		| .nonce as $nonce
		| select(($nonce | type) == "string" and ($nonce | test("^[0-9a-f]{32}$")))
		| select((.brief | type) == "string" and (.brief | length) > 0)
		| select(([.brief | split("\n")[] | select(. == ("<!-- " + $marker + " nonce=" + $nonce + " -->"))] | length) == 1)
		| (.brief | split("\n")) as $lines
		| select($strict != "first" or (
			$lines[0] == ("<!-- " + $marker + " nonce=" + $nonce + " -->")
			and ([$lines[1:][] | select(test("^\\s*<!-- loom-"))] | length) == 0))
		| .brief' 2>/dev/null || true
}

# loom_worker_brief - spawn-guard's scoped worker brief. Sets LOOM_SPAWN_WORKER_BRIEF_JSON
# (empty when none) from INPUT_JSON, TOOL_INPUT, GATE_PASSED, AGENT_TYPE_REQ.
# The brief is computed here because only PreToolUse sees the prompt; it reaches
# the subagent through the handoff below. A missing command, timeout, bad envelope
# or empty selection yields nothing. Codex plugin agents own their prompt; a
# loom-code-reviewer's reviewer brief takes all the room the preamble leaves
# (reviewer_brief.rs MAX_BRIEF_BYTES). Validated strictly, as the reviewer brief.
loom_worker_brief() {
	local INPUT_JSON="$1" TOOL_INPUT="$2" GATE_PASSED="$3" AGENT_TYPE_REQ="$4" envelope
	LOOM_SPAWN_WORKER_BRIEF_JSON=""
	if [[ $GATE_PASSED -eq 1 && "$AGENT_TYPE_REQ" != codex:* && "$AGENT_TYPE_REQ" != loom-code-reviewer ]] && command -v "${LOOM_BIN:-loom}" &>/dev/null &&
		printf '%s' "$TOOL_INPUT" | jq -e 'type == "object" and (.prompt | type == "string")' >/dev/null 2>&1; then
		if ! envelope=$(printf '%s' "$INPUT_JSON" | LOOM_HOOK_CONTEXT=1 loom_run_bounded 5 "${LOOM_BIN:-loom}" hook worker-brief 2>/dev/null) || [[ -z "$envelope" ]]; then
			loom_debug "spawn-guard: worker-brief timeout, nonzero exit or empty output"
		else
			LOOM_SPAWN_WORKER_BRIEF_JSON=$(_loom_brief_json "$envelope" loom-worker-brief first)
			[[ -n "$LOOM_SPAWN_WORKER_BRIEF_JSON" ]] || loom_debug "spawn-guard: worker-brief invalid envelope"
		fi
	fi
}

# loom_reviewer_brief AGENT_TYPE - subagent-start.sh's test-integrity brief for a
# loom-code-reviewer. Sets LOOM_SPAWN_REVIEWER_BRIEF_JSON (empty when none). The caller
# runs it only inside a live stage session; this checks the agent type.
# `loom hook reviewer-brief` reads no stdin, so it gets /dev/null: piping a payload
# into a command that never reads it dies of SIGPIPE under pipefail. A missing
# command, timeout, bad envelope or empty output yields nothing.
loom_reviewer_brief() {
	local envelope
	LOOM_SPAWN_REVIEWER_BRIEF_JSON=""
	[[ "$1" == loom-code-reviewer ]] || return 0
	command -v "${LOOM_BIN:-loom}" &>/dev/null || return 0
	if ! envelope=$(loom_run_bounded 5 "${LOOM_BIN:-loom}" hook reviewer-brief </dev/null 2>/dev/null) || [[ -z "$envelope" ]]; then
		loom_debug "subagent-start: reviewer-brief timeout, nonzero exit or empty output"
		return 0
	fi
	LOOM_SPAWN_REVIEWER_BRIEF_JSON=$(_loom_brief_json "$envelope" loom-reviewer-brief first)
	[[ -n "$LOOM_SPAWN_REVIEWER_BRIEF_JSON" ]] || loom_debug "subagent-start: reviewer-brief invalid envelope"
}

# --- Worker-brief handoff (spawn-guard.sh -> subagent-start.sh) ---------------
# SubagentStart carries no prompt, and when it fires neither the subagent's
# transcript nor the parent's Agent tool_use exists yet, so the prompt-dependent
# worker brief is computed at PreToolUse and handed over through files under
# $LOOM_WORK_DIR/subagents/<stage-id>/brief-handoff/. An entry is keyed by the
# parent session_id, the prompt_id (both events carry it; it usually stays the
# same for a whole stage session) and the agent type, and is named
# <epoch>-<key>-<pid>-<random>.json, <key> a checksum of the key, so one
# directory listing shows a start every entry of its key. Every spawn a start
# can claim for leaves one entry, a marker (null brief) when it has no brief.
# SubagentStart cannot tell a parallel same-type wave from a refused spawn's
# leftover followed by a new spawn, and a wrong brief is worse than none, so a
# start delivers a brief only when exactly one unexpired entry of its key is
# pending and none is mid-claim; with more it removes them all and delivers none.
# Known limit: a same-type wave whose guards all run before its first start gets
# no worker briefs, and a refused spawn's leftover costs the next spawn of its
# key its brief, nothing worse. Entries expire after LOOM_BRIEF_HANDOFF_TTL
# seconds. Revisit if SubagentStart ever carries the tool_use_id or the prompt.
LOOM_BRIEF_HANDOFF_TTL=600

# _loom_handoff_dir - Echo the handoff directory, created 0700, or fail when the
# stage environment is missing or unsafe or the directory is a symlink.
_loom_handoff_dir() {
	local work_dir="${LOOM_WORK_DIR:-}" stage_id="${LOOM_STAGE_ID:-}" dir
	[[ -n "$work_dir" && -d "$work_dir" ]] || return 1
	case "$stage_id" in
	*[!A-Za-z0-9._-]* | "" | "." | "..") return 1 ;;
	esac
	dir="${work_dir}/subagents/${stage_id}/brief-handoff"
	mkdir -p -m 700 "$dir" 2>/dev/null || return 1
	[[ ! -L "$dir" && ! -L "${dir%/*}" ]] || return 1
	printf '%s' "$dir"
}

# _loom_handoff_key SESSION_ID PROMPT_ID AGENT_TYPE - Echo the key's part of an
# entry name, <crc>x<length> from cksum(1). The claim compares the whole key
# stored in the entry, so a collision never delivers another key's brief; it can
# cost both keys theirs (one start consumes or crowds out the other's entry).
_loom_handoff_key() {
	local sum
	sum=$(printf '%s\n%s\n%s' "$1" "$2" "$3" | cksum) || return 1
	set -- $sum
	[[ "${1:-}" =~ ^[0-9]+$ && "${2:-}" =~ ^[0-9]+$ ]] || return 1
	printf '%sx%s' "$1" "$2"
}

# _loom_handoff_stamp NAME - Echo the epoch that leads an entry or claimed name
# (<epoch>-...) or follows tmp- in a temporary one.
_loom_handoff_stamp() {
	local name="${1#tmp-}"
	printf '%s' "${name%%-*}"
}

# _loom_handoff_purge DIR NOW - Remove every file whose epoch is past the TTL.
_loom_handoff_purge() {
	local dir="$1" now="$2" f stamp
	for f in "$dir"/*; do # entries, claimed entries and temporary files
		[[ -e "$f" || -L "$f" ]] || continue
		stamp=$(_loom_handoff_stamp "${f##*/}")
		case "$stamp" in
		"" | *[!0-9]*) continue ;;
		esac
		if ((stamp + LOOM_BRIEF_HANDOFF_TTL < now)); then rm -f -- "$f" 2>/dev/null || true; fi
	done
	return 0
}

# loom_brief_handoff_put BRIEF_JSON SESSION_ID PROMPT_ID AGENT_TYPE - Leave the
# entry of this spawn: the validated brief (a JSON string), or a marker with a
# null brief when BRIEF_JSON is empty. It is written to a temporary file and
# renamed into place, so a reader never sees a partial file; the pid and $RANDOM
# keep concurrent writers' names apart. Best effort: a failure leaves no entry.
loom_brief_handoff_put() {
	local brief="${1:-null}" sid="$2" prompt_id="$3" agent_type="$4" dir key now unique tmp entry
	[[ -n "$sid" && -n "$agent_type" ]] || return 0
	if ! key=$(_loom_handoff_key "$sid" "$prompt_id" "$agent_type") || ! dir=$(_loom_handoff_dir); then
		loom_debug "spawn-guard: no brief handoff directory"
		return 0
	fi
	now=$(date +%s)
	_loom_handoff_purge "$dir" "$now"
	unique="$$-${RANDOM}${RANDOM}"
	tmp="${dir}/tmp-${now}-${unique}"
	entry=$(jq -nc --argjson brief "$brief" --arg sid "$sid" --arg prompt_id "$prompt_id" \
		--arg agent_type "$agent_type" \
		'{session_id: $sid, prompt_id: $prompt_id, agent_type: $agent_type, brief: $brief}' 2>/dev/null) || entry=""
	if [[ -n "$entry" ]] && printf '%s\n' "$entry" >"$tmp" 2>/dev/null &&
		mv -f -- "$tmp" "${dir}/${now}-${key}-${unique}.json" 2>/dev/null; then
		return 0
	fi
	rm -f -- "$tmp" 2>/dev/null || true
	loom_debug "spawn-guard: brief handoff write failed"
	return 0
}

# _loom_handoff_claim FILE SESSION_ID PROMPT_ID AGENT_TYPE - Rename FILE to a
# claimed name, then read and delete it, printing its brief when the stored key
# matches; a marker prints nothing. Fails when another start renamed it first or
# there is no brief: only the winner of the rename reads it.
_loom_handoff_claim() {
	local claimed="${1%.json}.claimed-$$" brief=""
	mv -- "$1" "$claimed" 2>/dev/null || return 1
	if [[ -f "$claimed" && ! -L "$claimed" ]]; then
		brief=$(jq -r --arg sid "$2" --arg prompt_id "$3" --arg agent_type "$4" \
			'select(.session_id == $sid and .prompt_id == $prompt_id and .agent_type == $agent_type) | .brief | strings' \
			"$claimed" 2>/dev/null) || brief=""
	fi
	rm -f -- "$claimed" 2>/dev/null || true
	[[ -n "$brief" ]] || return 1
	printf '%s' "$brief"
}

# loom_brief_handoff_take SESSION_ID PROMPT_ID AGENT_TYPE - Set LOOM_HANDOFF_BRIEF
# to the brief of the one unexpired entry of this key, claimed, or to empty. More
# than one pending entry, or one beside an entry another start is claiming, is
# ambiguous: every pending entry is renamed to its claimed name before any is
# deleted, so a start listing meanwhile sees a claimed name beside any still
# pending and delivers nothing. The count comes from the names of one listing.
loom_brief_handoff_take() {
	local sid="$1" prompt_id="$2" agent_type="$3" dir key now f stamp busy=0
	local pending=()
	LOOM_HANDOFF_BRIEF=""
	[[ -n "$sid" && -n "$agent_type" ]] || return 0
	key=$(_loom_handoff_key "$sid" "$prompt_id" "$agent_type") && dir=$(_loom_handoff_dir) || return 0
	now=$(date +%s)
	for f in "$dir"/[0-9]*-"$key"-*; do
		stamp=$(_loom_handoff_stamp "${f##*/}")
		case "$stamp" in
		"" | *[!0-9]*) continue ;;
		esac
		((stamp + LOOM_BRIEF_HANDOFF_TTL >= now)) || continue
		case "$f" in
		*.json) pending+=("$f") ;;
		*.claimed-*) busy=1 ;;
		esac
	done
	if [[ ${#pending[@]} -eq 1 && $busy -eq 0 ]]; then
		LOOM_HANDOFF_BRIEF=$(_loom_handoff_claim "${pending[0]}" "$sid" "$prompt_id" "$agent_type") || LOOM_HANDOFF_BRIEF=""
		return 0
	fi
	[[ ${#pending[@]} -gt 0 ]] || return 0
	loom_debug "subagent-start: ${#pending[@]} brief handoff entries pending for one key; none delivered"
	for f in "${pending[@]}"; do mv -- "$f" "${f%.json}.claimed-$$" 2>/dev/null || true; done
	for f in "${pending[@]}"; do rm -f -- "${f%.json}.claimed-$$" 2>/dev/null || true; done
	return 0
}

# loom_native_lane_refusal AGENT_TYPE_REQ - Refuse a plugin spawn and show the
# queue watch and fix request.
loom_native_lane_refusal() {
	printf '%s\n' "⛔ BLOCKED: Codex plugin agent ${1} cannot be spawned inside a loom stage." '' \
		'A codex or agy worker is a unit the daemon starts from its queue; spawn what the queue names (loom subagents watch --queue).' \
		'In a stage whose signal lists units, a fix is requested by writing a brief and running this alone:' \
		'  loom subagents start --unit-id <id> --brief <path>' \
		'A unit whose lane is unavailable runs on another provider or on Claude; you change nothing.' >&2 || true
}

# loom_native_lane_spawn AGENT_TYPE_REQ GATE_PASSED - Print a refusal and
# return success for a Codex plugin agent spawn in a live stage session.
loom_native_lane_spawn() {
	[[ "$2" -eq 1 && "$1" == codex:* ]] || return 1
	loom_native_lane_refusal "$1"
}

# --- Model resolution helpers (spawn-guard.sh) -------------------------------

# read_frontmatter_model <path> - Echo the `model:` value of <path>'s frontmatter.
read_frontmatter_model() { read_frontmatter_field "$1" model; }

# read_frontmatter_field <path> <key> - Echo the `<key>:` value from <path>'s YAML
# frontmatter (between the first `---` line and the next `---` line). Returns
# 1 when the file is missing/unreadable, has no frontmatter, or no `<key>:`
# key appears inside it.
read_frontmatter_field() {
	local file="$1" key="$2"
	[[ -n "$file" && -f "$file" && -r "$file" ]] || return 1

	# Capped: this bash loop is on every spawn's critical path, and frontmatter
	# not closed within the cap counts as no frontmatter at all - unresolvable.
	local max_lines=100
	local line first=1 in_fm=0 model_val="" count=0
	while IFS= read -r line || [[ -n "$line" ]]; do
		count=$((count + 1))
		if [[ $first -eq 1 ]]; then
			first=0
			[[ "$line" == "---" ]] || return 1
			in_fm=1
			continue
		fi
		if [[ $in_fm -eq 1 ]]; then
			[[ "$line" == "---" ]] && break
			if [[ "$line" =~ ^${key}:[[:space:]]*(.*)$ ]]; then
				model_val="${BASH_REMATCH[1]}"
				model_val="${model_val%\"}"
				model_val="${model_val#\"}"
				model_val="${model_val%\'}"
				model_val="${model_val#\'}"
				model_val="${model_val%$'\r'}"
			fi
		fi
		((count >= max_lines)) && return 1
	done <"$file"

	[[ -n "$model_val" ]] || return 1
	printf '%s' "$model_val"
}

# resolve_defined_tier <agent-type> - Resolve the model tier from the agent's
# definition file (<cwd>/.claude/agents/<type>.md, then ~/.claude/agents/),
# else a built-in table. On success sets RESOLVED_TIER (the model) and
# RESOLVE_SOURCE ("definition" or "table") and returns 0; on failure both are
# "" and it returns 1, and callers must not warn: the tier cannot be known.
# Globals, not an echo: callers need both values, and a `$(...)` call runs in
# a subshell whose globals never reach the caller - so never wrap it in one.
resolve_defined_tier() {
	local agent_type="$1" val
	RESOLVED_TIER=""
	RESOLVE_SOURCE=""

	# agent_type is caller-controlled and becomes a path component below, so
	# an unsafe segment fails resolution BEFORE interpolation (the guard
	# LOOM_STAGE_ID gets in record_spawn) - never a deny, never a substitute.
	case "$agent_type" in
	*[!A-Za-z0-9._-]* | "")
		loom_debug "spawn-guard: agent_type is not a safe path component, skipping definition lookup: $agent_type"
		return 1
		;;
	esac

	if val=$(read_frontmatter_model "$(pwd)/.claude/agents/${agent_type}.md" 2>/dev/null) && [[ -n "$val" ]]; then
		RESOLVED_TIER="$val"
		RESOLVE_SOURCE="definition"
		return 0
	fi
	if val=$(read_frontmatter_model "${HOME:-}/.claude/agents/${agent_type}.md" 2>/dev/null) && [[ -n "$val" ]]; then
		RESOLVED_TIER="$val"
		RESOLVE_SOURCE="definition"
		return 0
	fi

	case "$agent_type" in
	Explore)
		RESOLVED_TIER="haiku"
		RESOLVE_SOURCE="table"
		return 0
		;;
	claude-code-guide)
		RESOLVED_TIER="sonnet"
		RESOLVE_SOURCE="table"
		return 0
		;;
	esac

	return 1
}

# resolve_defined_effort <agent-type> - Echo the `effort:` value of the agent's
# definition file (<cwd>/.claude/agents/<type>.md, then ~/.claude/agents/), or
# nothing when there is none. Same path-safety rule as resolve_defined_tier.
resolve_defined_effort() {
	local agent_type="$1" val dir
	case "$agent_type" in
	*[!A-Za-z0-9._-]* | "") return 1 ;;
	esac
	for dir in "$(pwd)" "${HOME:-}"; do
		if val=$(read_frontmatter_field "${dir}/.claude/agents/${agent_type}.md" effort 2>/dev/null) && [[ -n "$val" ]]; then
			printf '%s' "$val"
			return 0
		fi
	done
	return 1
}

# tier_rank <model> - Echo the rank on haiku < sonnet < opus < fable, or -1 for
# an unrecognized string (a raw model ID): "cannot compare", not lowest tier.
tier_rank() {
	case "$1" in
	haiku) echo 0 ;;
	sonnet) echo 1 ;;
	opus) echo 2 ;;
	fable) echo 3 ;;
	*) echo -1 ;;
	esac
}
