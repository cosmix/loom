#!/usr/bin/env bash
# _lifecycle.sh - Shared Claude worker lifecycle evidence helpers.

if [[ "${_LOOM_LIFECYCLE_LOADED:-}" == "1" ]]; then
	return 0
fi
_LOOM_LIFECYCLE_LOADED=1

source "$(dirname "${BASH_SOURCE[0]}")/_common.sh"

loom_lifecycle_safe_id() {
	local value="$1"
	[[ "$value" =~ ^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$ ]]
}

# Agent types are serialized values, not path components; plugin names use ':'.
loom_lifecycle_safe_agent_type() {
	local value="$1"
	[[ "$value" =~ ^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$ ]]
}

loom_lifecycle_resolve_work_root() {
	local root="$1" resolved=""
	[[ -n "$root" && -d "$root" ]] || return 1
	resolved=$(cd -- "$root" 2>/dev/null && pwd -P) || return 1
	loom_lifecycle_plain_path "$resolved" dir || return 1
	printf '%s\n' "$resolved"
}

loom_lifecycle_plain_path() {
	local path="$1" kind="$2" current="" part="" remaining=""
	[[ "$path" == /* && "$path" != */./* && "$path" != */../* &&
		"$path" != */. && "$path" != */.. && "$path" != *//* ]] || return 1
	remaining=${path#/}
	while [[ -n "$remaining" ]]; do
		part=${remaining%%/*}
		[[ -n "$part" ]] || return 1
		current="${current}/${part}"
		[[ ! -L "$current" ]] || return 1
		if [[ "$remaining" == */* ]]; then remaining=${remaining#*/}; else remaining=""; fi
	done
	if [[ "$kind" == "file" ]]; then
		[[ -f "$path" ]]
	else
		[[ "$kind" == "dir" && -d "$path" ]]
	fi
}

loom_lifecycle_find_stage() {
	local work="$1" stage="$2" file=""
	loom_lifecycle_plain_path "$work/stages" dir || return 1
	file=$(loom_find_stage_file "$work" "$stage") || return 1
	loom_lifecycle_plain_path "$file" file || return 1
	printf '%s\n' "$file"
}

# loom_lifecycle_merge_binding <work> <stage-file> <stage> <session>
#
# True for the live merge resolver of a stage whose merge is unresolved. The
# stage record still names the finished worker, so the resolver is known by its
# own record and the branch it merges, the rule `stage_service/ownership.rs`
# (`require_resolver`) applies in the daemon.
loom_lifecycle_merge_binding() {
	local work="$1" stage_file="$2" stage="$3" session="$4" record="" status=""
	[[ "${LOOM_SESSION_TYPE:-}" == "merge" ]] || return 1
	loom_lifecycle_safe_id "$session" || return 1
	status=$(loom_stage_status "$stage_file") || return 1
	[[ "$status" == "merge-conflict" || "$status" == "merge-blocked" ]] || return 1
	record="$work/sessions/$session.md"
	loom_lifecycle_plain_path "$record" file || return 1
	[[ "$(loom_stage_frontmatter_field "$record" id)" == "$session" ]] &&
		[[ "$(loom_stage_frontmatter_field "$record" session_type)" == "merge" ]] &&
		[[ "$(loom_stage_frontmatter_field "$record" status)" == "running" ]] &&
		[[ "$(loom_stage_frontmatter_field "$record" merge_source_branch)" == "loom/$stage" ]]
}

loom_lifecycle_stage_binding() {
	local work="$1" stage="$2" session="$3" file="" file_stage="" file_session=""
	file=$(loom_lifecycle_find_stage "$work" "$stage") || return 1
	file_stage=$(loom_stage_frontmatter_field "$file" id) || return 1
	if [[ "$file_stage" == "$stage" ]] &&
		loom_lifecycle_merge_binding "$work" "$file" "$stage" "$session"; then
		return 0
	fi
	file_session=$(loom_stage_frontmatter_field "$file" session) || return 1
	loom_lifecycle_safe_id "$file_stage" && loom_lifecycle_safe_id "$file_session" || return 1
	[[ "$file_session" != "null" && "$file_session" != "~" ]] || return 1
	[[ "$file_stage" == "$stage" && "$file_session" == "$session" ]]
}

# sha256 of stdin: GNU sha256sum, else the BSD/macOS shasum.
loom_lifecycle_have_sha256() {
	command -v sha256sum &>/dev/null || command -v shasum &>/dev/null
}

loom_lifecycle_sha256() {
	if command -v sha256sum &>/dev/null; then
		sha256sum
	else
		shasum -a 256
	fi
}

# BSD date's -d is not a date string: split the timestamp, drop any fraction
# (the caller compares equal seconds itself) and parse the rest with date -j -f.
loom_lifecycle_bsd_epoch() {
	local value="$1" base="" zone=""
	local pattern='^([0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2})(\.[0-9]+)?(Z|[+-][0-9]{2}:[0-9]{2})$'
	[[ "$value" =~ $pattern ]] || return 1
	base="${BASH_REMATCH[1]}"; zone="${BASH_REMATCH[3]}"
	if [[ "$zone" == "Z" ]]; then
		date -j -u -f '%Y-%m-%dT%H:%M:%SZ' "${base}Z" +%s 2>/dev/null
	else
		date -j -f '%Y-%m-%dT%H:%M:%S%z' "${base}${zone/:/}" +%s 2>/dev/null
	fi
}

loom_lifecycle_epoch() {
	local value="$1" epoch=""
	[[ "$value" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\.[0-9]+)?(Z|[+-][0-9]{2}:[0-9]{2})$ ]] || return 1
	# BSD form first: on macOS `date -u -d` sets the kernel DST flag (root can
	# change it). GNU date rejects -j, so the BSD attempt fails harmlessly there.
	epoch=$(loom_lifecycle_bsd_epoch "$value" || true)
	if [[ ! "$epoch" =~ ^[0-9]+$ ]]; then
		epoch=$(date -u -d "$value" +%s 2>/dev/null || true)
	fi
	[[ "$epoch" =~ ^[0-9]+$ ]] && printf '%s\n' "$epoch"
}

loom_lifecycle_log_jq_failure() {
	local hook="$1" operation="$2" status="$3"
	loom_debug "$hook: defect - jq failed while $operation (exit $status)"
}

loom_lifecycle_jq_value() {
	local input="$1" program="$2" hook="$3" operation="$4" output="" status=0
	output=$(printf '%s' "$input" | jq -r "$program" 2>/dev/null)
	status=$?
	if ((status != 0)); then
		loom_lifecycle_log_jq_failure "$hook" "$operation" "$status"
		return 2
	fi
	printf '%s' "$output"
}

loom_lifecycle_start_candidate() {
	local row="$1" stage="$2" parent="$3" loom_session="$4" agent="$5" hook="$6"
	local output="" status=0
	output=$(printf '%s' "$row" | jq -c --arg stage "$stage" --arg parent "$parent" \
		--arg loom "$loom_session" --arg agent "$agent" '
		select(
			.stage_id == $stage and .parent_session_id == $parent and
			.loom_session_id == $loom and .agent_id == $agent and
			((.agent_type? | type) == "string") and
			(.agent_type | (test("\\S") and (test("[\\r\\n]") | not)))
		) |
		[.agent_type, (if ((.ts? | type) == "string" and
			(.ts | (test("\\S") and (test("[\\r\\n]") | not)))) then .ts else null end)]' \
		2>/dev/null)
	status=$?
	if ((status != 0)); then
		loom_lifecycle_log_jq_failure "$hook" "resolving a SubagentStart row" "$status"
		return 2
	fi
	printf '%s' "$output"
}

# A resumed subagent starts again under the same agent_id, so one agent may
# have several rows in starts.jsonl with different timestamps. A stop is
# recorded when any of them is not after `observed`: the stop row names no
# start, and the Rust side (claude_running::stopped_since) pairs it with the
# latest start by time. Rows that disagree on agent_type stay ambiguous.
loom_lifecycle_start_usable() {
	local start_ts="$1" observed_epoch="$2" start_epoch=""
	[[ -n "$start_ts" ]] || return 1
	start_epoch=$(loom_lifecycle_epoch "$start_ts") || return 1
	((start_epoch < observed_epoch)) && return 0
	((start_epoch == observed_epoch)) || return 1
	if [[ "$start_ts" =~ \.([0-9]+)(Z|[+-]) ]]; then
		[[ "${BASH_REMATCH[1]}" != *[!0]* ]]
	fi
}

loom_lifecycle_resolve_start() {
	local work="$1" stage="$2" parent="$3" loom_session="$4" agent="$5"
	local expected_type="$6" observed="$7" hook="$8" root="$work/subagents"
	local dir="" ledger="" row="" candidate="" row_type="" row_ts="" bytes=""
	local found=0 usable=0 known_type="" observed_epoch="" status=0
	observed_epoch=$(loom_lifecycle_epoch "$observed") || return 1
	loom_lifecycle_plain_path "$root" dir || return 1
	for dir in "$root"/*; do
		[[ -e "$dir" || -L "$dir" ]] || continue
		[[ ! -L "$dir" ]] || return 1
		[[ -d "$dir" ]] || continue
		ledger="$dir/starts.jsonl"
		[[ -e "$ledger" || -L "$ledger" ]] || continue
		loom_lifecycle_plain_path "$ledger" file || return 1
		bytes=$(wc -c 2>/dev/null <"$ledger" | tr -d "[:space:]") || return 1
		[[ "$bytes" =~ ^[0-9]+$ ]] && ((bytes <= 4194304)) || return 1
		while IFS= read -r row; do
			[[ -n "${row//[[:space:]]/}" ]] || continue
			candidate=$(loom_lifecycle_start_candidate "$row" "$stage" "$parent" \
				"$loom_session" "$agent" "$hook"); status=$?
			((status == 0)) || return "$status"
			[[ -n "$candidate" ]] || continue
			[[ "${dir##*/}" == "$stage" ]] || return 1
			row_type=$(loom_lifecycle_jq_value "$candidate" '.[0]' "$hook" \
				"reading a SubagentStart agent type"); status=$?
			((status == 0)) || return "$status"
			row_ts=$(loom_lifecycle_jq_value "$candidate" '.[1] // empty' "$hook" \
				"reading an optional SubagentStart timestamp"); status=$?
			((status == 0)) || return "$status"
			if [[ $found -eq 1 && "$known_type" != "$row_type" ]]; then return 1; fi
			known_type="$row_type"; found=1
			loom_lifecycle_start_usable "$row_ts" "$observed_epoch" && usable=1
		done <"$ledger"
	done
	[[ $found -eq 1 && "$known_type" == "$expected_type" && $usable -eq 1 ]]
}

loom_lifecycle_stat_fingerprint() {
	local path="$1" value=""
	value=$(stat -c '%d:%i:%s' "$path" 2>/dev/null || true)
	[[ -n "$value" ]] || value=$(stat -f '%d:%i:%z' "$path" 2>/dev/null || true)
	[[ -n "$value" ]] && printf '%s\n' "$value"
}

loom_lifecycle_transcript_evidence() {
	local path="$1" hook="$2" before="" after="" bytes="" final_record=""
	local final_bytes="" digest="" newline_count="" status=0
	loom_lifecycle_plain_path "$path" file || return 1
	before=$(loom_lifecycle_stat_fingerprint "$path") || return 1
	bytes=$(wc -c 2>/dev/null <"$path" | tr -d "[:space:]") || return 1
	[[ "$bytes" =~ ^[0-9]+$ ]] && ((bytes > 0)) || return 1
	newline_count=$(tail -c 1 "$path" 2>/dev/null | wc -l) || return 1
	[[ "$newline_count" =~ ^[[:space:]]*1[[:space:]]*$ ]] || return 1
	final_record=$(tail -n 1 "$path" 2>/dev/null) || return 1
	[[ -n "$final_record" ]] || return 1
	final_bytes=$(printf '%s' "$final_record" | wc -c | tr -d '[:space:]') || return 1
	[[ "$final_bytes" =~ ^[0-9]+$ ]] || return 1
	((final_bytes < 1048576)) || return 1
	printf '%s' "$final_record" | jq -e 'type == "object"' >/dev/null 2>&1
	status=$?
	if ((status != 0)); then
		if ((status == 2 || status == 3)); then
			loom_lifecycle_log_jq_failure "$hook" "validating the final transcript record" "$status"
			return 2
		fi
		return 1
	fi
	digest=$(printf '%s' "$final_record" | loom_lifecycle_sha256 2>/dev/null) || return 1
	digest=${digest%% *}
	[[ "$digest" =~ ^[0-9a-f]{64}$ ]] || return 1
	after=$(loom_lifecycle_stat_fingerprint "$path") || return 1
	loom_lifecycle_plain_path "$path" file || return 1
	[[ "$before" == "$after" ]] || return 1
	LIFECYCLE_TRANSCRIPT_BYTES=$bytes
	LIFECYCLE_FINAL_DIGEST="sha256:$digest"
}

loom_lifecycle_journal_ready() {
	local journal="$1" bytes="" newline_count=""
	if [[ -e "$journal" || -L "$journal" ]]; then
		loom_lifecycle_plain_path "$journal" file || return 1
		bytes=$(wc -c 2>/dev/null <"$journal" | tr -d "[:space:]") || return 1
		[[ "$bytes" =~ ^[0-9]+$ ]] && ((bytes <= 8388608)) || return 1
		if ((bytes > 0)); then
			newline_count=$(tail -c 1 "$journal" 2>/dev/null | wc -l) || return 1
			[[ "$newline_count" =~ ^[[:space:]]*1[[:space:]]*$ ]] || return 1
		fi
	fi
	# Regular file or absent: a FIFO or device planted since the check above
	# would block the append.
	[[ ! -L "$journal" && (-f "$journal" || ! -e "$journal") ]]
}

loom_lifecycle_append() {
	local work="$1" stage="$2" session="$3" record="$4" hook="$5"
	local directory="$work/subagents/$stage" journal="$work/subagents/$stage/lifecycle.jsonl"
	local lock="${journal}.lock" result=1
	if [[ ! -e "$work/subagents" && ! -L "$work/subagents" ]]; then
		mkdir -m 700 "$work/subagents" 2>/dev/null || true
	fi
	if loom_lifecycle_plain_path "$work/subagents" dir &&
		[[ ! -e "$directory" && ! -L "$directory" ]]; then
		mkdir -m 700 "$directory" 2>/dev/null || true
	fi
	loom_lifecycle_plain_path "$work/subagents" dir &&
		loom_lifecycle_plain_path "$directory" dir || {
		loom_debug "$hook: skipping lifecycle append - journal directory is unsafe"; return 1;
	}
	loom_lifecycle_journal_ready "$journal" || {
		loom_debug "$hook: skipping lifecycle append - journal is unsafe, oversized, or torn"; return 1;
	}
	if ! loom_heartbeat_lock_acquire "$lock"; then
		loom_debug "$hook: skipping lifecycle append - lock unavailable"
		return 1
	fi
	if loom_lifecycle_stage_binding "$work" "$stage" "$session" &&
		loom_lifecycle_journal_ready "$journal" && printf '%s\n' "$record" >>"$journal" 2>/dev/null; then
		chmod 600 "$journal" 2>/dev/null || true
		result=0
	else
		loom_debug "$hook: skipping lifecycle append - ownership changed or append failed"
	fi
	loom_heartbeat_lock_release "$lock"
	return "$result"
}

loom_lifecycle_read_heartbeat_fields() {
	local heartbeat="$1" hook="$2" status=0
	LIFECYCLE_HEARTBEAT_TOKENS=$(jq -r '.context_tokens // empty' "$heartbeat" 2>/dev/null)
	status=$?
	if ((status != 0)); then
		loom_lifecycle_log_jq_failure "$hook" "reading optional heartbeat context tokens" "$status"
		return 1
	fi
	LIFECYCLE_HEARTBEAT_TRANSCRIPT=$(jq -r '.transcript_path // empty' "$heartbeat" 2>/dev/null)
	status=$?
	if ((status != 0)); then
		loom_lifecycle_log_jq_failure "$hook" "reading the optional heartbeat transcript" "$status"
		return 1
	fi
}

loom_lifecycle_load_heartbeat() {
	local heartbeat="$1" hook="$2"
	if ! loom_lifecycle_plain_path "$heartbeat" file; then
		loom_debug "$hook: skipping heartbeat refresh - heartbeat file is unsafe"
		return 1
	fi
	LIFECYCLE_HEARTBEAT_TOKENS=""; LIFECYCLE_HEARTBEAT_TRANSCRIPT=""
	loom_lifecycle_read_heartbeat_fields "$heartbeat" "$hook"
}

loom_lifecycle_refresh_heartbeat() {
	local work="$1" stage="$2" session="$3" activity_kind="$4" activity="$5" hook="$6"
	local directory="$work/heartbeat" heartbeat="" lock=""
	heartbeat="$directory/$stage$(loom_heartbeat_stem_suffix).json"
	local tokens="" transcript="" timestamp="" progress_at="" json="" status=0 result=1
	[[ "$activity_kind" == "progress" || "$activity_kind" == "observation" ]] || return 1
	if [[ ! -e "$directory" && ! -L "$directory" ]]; then
		mkdir -m 700 "$directory" 2>/dev/null || true
	fi
	loom_lifecycle_plain_path "$directory" dir || {
		loom_debug "$hook: skipping heartbeat refresh - heartbeat directory is unsafe"; return 1;
	}
	chmod 700 "$directory" 2>/dev/null || true
	lock="${heartbeat}.lock"
	if ! loom_heartbeat_lock_acquire "$lock"; then return 1; fi
	if ! loom_lifecycle_stage_binding "$work" "$stage" "$session"; then
		loom_debug "$hook: skipping stale heartbeat refresh for session $session"
		loom_heartbeat_lock_release "$lock"; return 1
	fi
	if [[ -e "$heartbeat" || -L "$heartbeat" ]]; then
		if ! loom_lifecycle_load_heartbeat "$heartbeat" "$hook"; then
			loom_heartbeat_lock_release "$lock"; return 1
		fi
		tokens="$LIFECYCLE_HEARTBEAT_TOKENS"; transcript="$LIFECYCLE_HEARTBEAT_TRANSCRIPT"
	fi
	timestamp=$(date -u +"%Y-%m-%dT%H:%M:%S.000Z" 2>/dev/null || true)
	progress_at="$timestamp"
	if [[ "$activity_kind" == "observation" ]]; then
		progress_at=$(loom_heartbeat_prior_progress_at "$heartbeat" "$timestamp")
	fi
	# This helper only records events ABOUT a subagent or teammate (SubagentStop,
	# TeammateIdle), never the main agent's own tool call, so it must tag
	# subagent:true - otherwise the daemon's stale-wait reconciler
	# (orchestrator/monitor/input_wait.rs) would read it as main-agent progress
	# and resume a stage that is genuinely waiting on a person.
	json=$(jq -nc --arg stage_id "$stage" --arg session_id "$session" --arg timestamp "$timestamp" \
		--arg progress_at "$progress_at" --arg activity_kind "$activity_kind" \
		--arg activity "$activity" --arg tokens "$tokens" --arg transcript "$transcript" '
		{stage_id:$stage_id,session_id:$session_id,timestamp:$timestamp,
		 progress_at:$progress_at,activity_kind:$activity_kind,
		 context_tokens:(if ($tokens|test("^[0-9]+$")) then ($tokens|tonumber) else null end),
		 transcript_path:(if $transcript == "" then null else $transcript end),
		 last_tool:null,activity:$activity,subagent:true}' 2>/dev/null)
	status=$?
	if ((status != 0)); then
		loom_lifecycle_log_jq_failure "$hook" "constructing heartbeat JSON" "$status"
	elif [[ -n "$timestamp" && -n "$json" ]] && loom_heartbeat_atomic_write "$heartbeat" "$json"; then
		result=0
	else
		loom_debug "$hook: skipping heartbeat refresh - JSON construction or replacement failed"
	fi
	loom_heartbeat_lock_release "$lock"
	return "$result"
}

loom_lifecycle_read_input() {
	source "$(dirname "${BASH_SOURCE[0]}")/_bounded.sh"
	loom_read_input 1 2>/dev/null || true
}
