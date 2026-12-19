#!/usr/bin/env bash
# Shared hook helpers; Bash 3.2 compatible.
if [[ "${_LOOM_SPAWN_POLICY_LOADED:-}" == 1 ]]; then return 0; fi
_LOOM_SPAWN_POLICY_LOADED=1

# loom_reviewer_model_override MODEL_REQ EFFORT_REQ - spawn-guard's loom-code-reviewer
# model pin. loom-code-reviewer runs the operator-configured model and effort
# ([models] code_reviewer_model / code_reviewer_effort). The call is never
# rewritten (a plain, non-stage session in auto mode refused a rewritten Agent
# call; stage sessions still get briefs appended through updatedInput): the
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
			LOOM_SPAWN_DENY="loom-code-reviewer runs on model ${cfg_model}${cfg_effort:+ at effort ${cfg_effort}} for this round (models.code_reviewer_* config); re-issue the spawn with ${fix}."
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
	LOOM_SPAWN_WARN_REVIEWER="loom hook reviewer-model failed${reason}; loom-code-reviewer runs the model the call names, else its frontmatter model. Check models.code_reviewer_model in ~/.loom/config.toml / .loom/work/config.toml"
}

# _loom_brief_json ENVELOPE MARKER - validates a `loom hook worker-brief` or
# `loom hook reviewer-brief` envelope (MARKER loom-worker-brief or
# loom-reviewer-brief) and prints the brief as a JSON string, or nothing. Valid:
# one line, an object whose keys are exactly `brief` and `nonce`, a 32-hex
# nonce, a non-empty string brief holding exactly one line equal to
# `<!-- MARKER nonce=NONCE -->`. With a third argument `first` the marker line must
# also be the brief's first line and no other line may start with `<!-- loom-`.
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
			and ([$lines[1:][] | select(startswith("<!-- loom-"))] | length) == 0))
		| .brief' 2>/dev/null || true
}

# loom_worker_brief - spawn-guard's scoped worker brief. Sets LOOM_SPAWN_WORKER_BRIEF_JSON
# (empty when none) from INPUT_JSON, TOOL_INPUT, GATE_PASSED, AGENT_TYPE_REQ.
# A missing command, timeout, bad envelope or empty selection changes nothing.
# Codex plugin agents own their prompt. Read the prompt from TOOL_INPUT so
# its trailing newlines survive the merge.
loom_worker_brief() {
	local INPUT_JSON="$1" TOOL_INPUT="$2" GATE_PASSED="$3" AGENT_TYPE_REQ="$4" envelope
	LOOM_SPAWN_WORKER_BRIEF_JSON=""
	if [[ $GATE_PASSED -eq 1 && "$AGENT_TYPE_REQ" != codex:* ]] && command -v "${LOOM_BIN:-loom}" &>/dev/null &&
		printf '%s' "$TOOL_INPUT" | jq -e 'type == "object" and (.prompt | type == "string")' >/dev/null 2>&1; then
		if ! envelope=$(printf '%s' "$INPUT_JSON" | LOOM_HOOK_CONTEXT=1 loom_run_bounded 5 "${LOOM_BIN:-loom}" hook worker-brief 2>/dev/null) || [[ -z "$envelope" ]]; then
			loom_debug "spawn-guard: worker-brief timeout, nonzero exit or empty output"
		else
			LOOM_SPAWN_WORKER_BRIEF_JSON=$(_loom_brief_json "$envelope" loom-worker-brief)
			[[ -n "$LOOM_SPAWN_WORKER_BRIEF_JSON" ]] || loom_debug "spawn-guard: worker-brief invalid envelope"
		fi
	fi
}

# loom_reviewer_brief TOOL_INPUT GATE_PASSED AGENT_TYPE_REQ - the stage's test-integrity
# brief for a loom-code-reviewer. Sets LOOM_SPAWN_REVIEWER_BRIEF_JSON (empty when none).
# Runs only inside a live stage session (GATE_PASSED 1) for exactly loom-code-reviewer
# with a string prompt. `loom hook reviewer-brief` reads no stdin, so it gets /dev/null:
# piping a payload into a command that never reads it dies of SIGPIPE under pipefail.
# A missing command, timeout, bad envelope or empty output changes nothing.
loom_reviewer_brief() {
	local TOOL_INPUT="$1" GATE_PASSED="$2" AGENT_TYPE_REQ="$3" envelope
	LOOM_SPAWN_REVIEWER_BRIEF_JSON=""
	[[ $GATE_PASSED -eq 1 && "$AGENT_TYPE_REQ" == loom-code-reviewer ]] || return 0
	command -v "${LOOM_BIN:-loom}" &>/dev/null || return 0
	printf '%s' "$TOOL_INPUT" | jq -e 'type == "object" and (.prompt | type == "string")' >/dev/null 2>&1 || return 0
	if ! envelope=$(loom_run_bounded 5 "${LOOM_BIN:-loom}" hook reviewer-brief </dev/null 2>/dev/null) || [[ -z "$envelope" ]]; then
		loom_debug "spawn-guard: reviewer-brief timeout, nonzero exit or empty output"
		return 0
	fi
	LOOM_SPAWN_REVIEWER_BRIEF_JSON=$(_loom_brief_json "$envelope" loom-reviewer-brief first)
	[[ -n "$LOOM_SPAWN_REVIEWER_BRIEF_JSON" ]] || loom_debug "spawn-guard: reviewer-brief invalid envelope"
}

# loom_append_brief BRIEF_JSON - appends a validated brief (a JSON string, possibly
# empty) to the caller's UPDATED_INPUT prompt after a blank line and sets the caller's
# PROMPT_REWRITTEN. Empty input or a jq failure changes nothing.
loom_append_brief() {
	local updated
	[[ -n "$1" ]] || return 0
	if updated=$(printf '%s' "$UPDATED_INPUT" | jq -c --argjson brief "$1" \
		'. + {prompt: (.prompt + "\n\n" + $brief)}' 2>/dev/null) && [[ -n "$updated" ]]; then
		UPDATED_INPUT="$updated"
		PROMPT_REWRITTEN=1
	else
		loom_debug "spawn-guard: brief append failed"
	fi
}

# loom_native_lane_refusal AGENT_TYPE_REQ - Refuse a plugin spawn and show the
# stage's Codex launch command.
loom_native_lane_refusal() {
	printf '%s\n' "⛔ BLOCKED: Codex plugin agent ${1} cannot be spawned inside a loom stage." '' \
		'Start each Codex unit from the main agent in its own Bash call:' \
		'  loom subagents start --provider codex --unit-id <unit> --brief <absolute brief path> --model <tier> --effort high' \
		'Use --effort medium for a terra boilerplate unit; gpt-6.3-astra only on request.' \
		'When the signal reports the Codex lane UNAVAILABLE, give the unit to a Claude worker.' >&2 || true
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
