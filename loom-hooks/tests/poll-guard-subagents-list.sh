#!/usr/bin/env bash
# Semantic `loom subagents list` polling and owned watch guidance.
set -euo pipefail

source "$(dirname "$0")/_loom_hook.sh"
d=$(mktemp -d "${TMPDIR:-/tmp}/pg.XXXXXX") && [ -n "$d" ]
trap 'rm -rf "$d"' EXIT

work="$d/work"
stage="pg-stage"
session="pg-session"
mkdir -p "$work" "$d/tmp"

fail() {
	printf 'FAIL: %s\n' "$1"
	exit 1
}

run_hook() {
	local command="$1" agent="$2"
	jq -nc --arg command "$command" --arg agent "$agent" --arg session "$session" \
		'{tool_name:"Bash",tool_input:{command:$command},agent_id:$agent,session_id:$session}' |
		LOOM_WORK_DIR="$work" LOOM_STAGE_ID="$stage" LOOM_SESSION_ID="$session" run_guard poll-guard
}

# Same payload, but with no stage identity - an interactive session outside a stage.
# The hook then keeps its ledger under ${TMPDIR:-/tmp}/loom-polls; a private
# TMPDIR gives every run a fresh ledger instead of a fixed, ever-growing /tmp path.
run_hook_no_stage() {
	local command="$1" agent="$2"
	jq -nc --arg command "$command" --arg agent "$agent" --arg session "$session" \
		'{tool_name:"Bash",tool_input:{command:$command},agent_id:$agent,session_id:$session}' |
		(
			unset LOOM_STAGE_ID
			TMPDIR="$d/tmp" LOOM_WORK_DIR="$work" LOOM_SESSION_ID="$session" run_guard poll-guard
		)
}

third_output() {
	local command="$1" agent="$2" output=""
	for _ in 1 2 3; do output=$(run_hook "$command" "$agent"); done
	printf '%s' "$output"
}

assert_counted() {
	local label="$1" command="$2" output
	output=$(third_output "$command" "count-$label")
	[[ "$output" == *"run 3 times"* ]] || fail "$label was not counted: $output"
}

assert_not_counted() {
	local label="$1" command="$2" output
	for _ in 1 2 3 4 5; do
		output=$(run_hook "$command" "skip-$label")
		[[ -z "$output" ]] || fail "$label was counted: $output"
	done
}

assert_owned_watch() {
	local label="$1" command="$2" output
	output=$(run_hook "$command" "watch-$label")
	[[ -z "$output" ]] || fail "$label first watch was not silent: $output"
	output=$(run_hook "$command" "watch-$label")
	[[ "$output" == *AlreadyWaiting* && "$output" == *'exit 4'* ]] || fail "$label repeated watch omitted guidance: $output"
}

assert_counted plain-list 'loom subagents list --json'
assert_counted head-pipeline 'loom subagents list | head -n 3'
assert_counted tail-pipeline 'loom subagents list | tail -n 3'
assert_counted rg-pipeline 'loom subagents list | rg running'

assert_owned_watch owned 'loom subagents watch --worker claude:a1 --timeout 1'
assert_not_counted redirection "loom subagents list > $d/list.txt"
assert_not_counted quoted-prompt "report task 'loom subagents list' --write"

output=$(third_output 'loom subagents list' unresolved-zero)
[[ "$output" == *"worker state is unresolved"* && "$output" == *"repeated list polling will not resolve it"* ]] || fail "stage list: $output"
[[ "$output" == *'loom subagents watch --worker <kind>:<id> ... --timeout 3600'* ]] || fail "stage list omitted owned watch: $output"

# Outside a stage: no owned watch exists to recommend, so the guidance points
# at the Agent tool's completion notification instead.
output=""
for _ in 1 2 3; do output=$(run_hook_no_stage 'loom subagents list' outside-stage); done
[[ "$output" == *"runs only inside a loom stage"* ]] || fail "outside-stage list guidance missing: $output"
[[ "$output" != *'loom subagents watch --worker <kind>:<id> ... --timeout 3600'* ]] || fail "outside-stage list guidance should not name the in-stage watch form: $output"

printf 'PASS\n'
