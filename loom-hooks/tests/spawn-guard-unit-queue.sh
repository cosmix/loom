#!/usr/bin/env bash
# spawn-guard.sh inside a daemon-run stage (_unit_queue.sh): a spawn goes ahead
# only when `loom hook unit-claim` answers allow or pass, every failure of that
# command refuses with exit 2, a worker's own spawn is refused, and outside such
# a stage the command is never asked.
set -euo pipefail

unset LOOM_STAGE_ID LOOM_SESSION_ID LOOM_WORK_DIR LOOM_SESSION_TYPE LOOM_MAIN_AGENT_PID
T=$(mktemp -d "${TMPDIR:-/tmp}/spawn-unit-queue.XXXXXX") && [[ -n "$T" ]]
T=$(cd "$T" && pwd -P)
trap 'rm -rf "$T"' EXIT

HOOKS="$(cd "$(dirname "$0")/.." && pwd)"
STAGE_FILE="$T/work/stages/01-s1.md"
QUEUE="$T/work/units/s1/queue.json"
ALLOW='{"verdict":"allow","unit":"u1"}'
DENY='{"verdict":"deny","reason":"unit u9 is not admitted\n- u1: subagent_type \"loom-software-developer\""}'
FALLBACK='this stage runs a unit queue and the unit check could not run'
RULE="Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents"

fail() {
	echo "FAIL: $*; rc=${RC:-} stderr=$(cat "$T/stderr" 2>/dev/null)" >&2
	exit 1
}

source "$HOOKS/_common.sh"
source "$HOOKS/_identity.sh"
if ! is_ancestor $$; then
	echo "skip: the enforcement gate needs a visible process tree"
	exit 0
fi

mkdir -p "$T/work/stages" "$T/work/units/s1" "$T/bin" "$T/home" "$T/cwd" "$T/tmpdir"
cat >"$T/bin/loom" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$STUB_CALLS"
[[ "$1 $2" == "hook unit-claim" ]] || exit 0
cat >"$STUB_CALLS.payload"
printf '%s' "$LOOM_WORK_DIR" >"$STUB_CALLS.work"
if [[ "$STUB_EXIT" == sleep ]]; then exec sleep 9; fi
printf '%s\n' "$STUB_REPLY"
exit "$STUB_EXIT"
STUB
chmod +x "$T/bin/loom"

write_stage() { printf '%s\n' '---' 'id: s1' "session: $1" 'status: executing' '---' >"$STAGE_FILE"; }
write_stage sess-1
echo '{}' >"$QUEUE"

# payload [requested type] [extra top-level JSON] - an Agent call, the main agent's by default.
payload() {
	jq -nc --arg t "${1:-loom-software-developer}" --arg tp "$T/claude-1.jsonl" --argjson extra "${2:-null}" \
		'{tool_name:"Agent",session_id:"claude-1",transcript_path:$tp,tool_input:{subagent_type:$t,model:"haiku",effort:"high",description:"u1: store",prompt:"Unit u1, attempt 1, stage s1. Your brief: b.md. Read it in full before anything else."}} + ($extra // {})'
}

# run <reply> <stub exit> <payload> [env argument]... - Run the hook as the
# stage's session; the extra arguments change its environment. Sets RC.
run() {
	local reply="$1" stub_exit="$2" input="$3"
	shift 3
	run_stdin "$reply" "$stub_exit" "$@" < <(printf '%s' "$input")
}

# run_stdin <reply> <stub exit> [env argument]... - run with the caller's stdin.
run_stdin() {
	local reply="$1" stub_exit="$2"
	shift 2
	rm -f "$T/calls" "$T/calls.payload" "$T/calls.work"
	RC=0
	(cd "$T/cwd" && env -i PATH="$PATH" HOME="$T/home" TMPDIR="$T/tmpdir" \
		LOOM_BIN="$T/bin/loom" LOOM_STAGE_ID=s1 LOOM_SESSION_ID=sess-1 LOOM_SESSION_TYPE=stage \
		LOOM_WORK_DIR="$T/work" LOOM_MAIN_AGENT_PID=$$ \
		STUB_CALLS="$T/calls" STUB_REPLY="$reply" STUB_EXIT="$stub_exit" \
		env "$@" bash "$HOOKS/spawn-guard.sh" 2>"$T/stderr") >"$T/stdout" || RC=$?
}

asked() { [[ -f "$T/calls" ]] && grep -qx 'hook unit-claim' "$T/calls"; }
expect_allowed() { [[ "$RC" == 0 ]] || fail "$1: refused"; }
expect_unasked() { if asked; then fail "$1: unit-claim was called"; fi; }
expect_refused() {
	[[ "$RC" == 2 ]] || fail "$1: expected exit 2"
	[[ "$(cat "$T/stderr")" == "⛔ BLOCKED: $2"* ]] || fail "$1: wrong refusal"
}

case_verdicts() {
	run "$ALLOW" 0 "$(payload)"
	expect_allowed "case 1, allow"
	asked || fail "case 1, allow: unit-claim was not called"
	[[ "$(cat "$T/calls.payload")" == "$(payload)" ]] || fail "case 1, allow: the command did not get the payload"
	[[ "$(cat "$T/calls.work")" == "$T/work" ]] || fail "case 1, allow: the command did not get the work root"
	if grep -qE 'updatedInput|permissionDecision' "$T/stdout"; then fail "case 1, allow: the call was rewritten"; fi

	run "$DENY" 0 "$(payload)"
	expect_refused "case 2, deny" "unit u9 is not admitted"
	grep -q '^- u1:' "$T/stderr" || fail "case 2, deny: the unit lines are missing"

	run '{"verdict":"pass"}' 0 "$(payload)"
	expect_allowed "case 3, pass"
}

case_fails_closed() {
	local reply
	run "$ALLOW" 1 "$(payload)"
	expect_refused "case 4, non-zero exit" "$FALLBACK"
	for reply in '' 'not json' '{"verdict":"maybe"}' "$ALLOW"$'\n'"$ALLOW" "$ALLOW $ALLOW" "$ALLOW {}" \
		'["allow"]' '"allow"' '{"verdict":true}' '{"verdict":"deny"}' '{"verdict":"deny","reason":""}'; do
		run "$reply" 0 "$(payload)"
		expect_refused "case 4, reply '$reply'" "$FALLBACK"
	done
	run "$ALLOW" sleep "$(payload)"
	expect_refused "case 4, timeout" "$FALLBACK"
	run "$ALLOW" 0 "$(payload)" LOOM_BIN="$T/bin/missing"
	expect_refused "case 4, missing command" "$FALLBACK"
}

case_does_not_apply() {
	rm "$QUEUE"
	run "$DENY" 0 "$(payload)"
	expect_allowed "case 5, no queue file"
	expect_unasked "case 5, no queue file"
	echo '{}' >"$QUEUE"

	run "$DENY" 0 "$(payload)" LOOM_SESSION_TYPE=contract
	expect_allowed "case 5, contract session"
	expect_unasked "case 5, contract session"

	run "$DENY" 0 "$(payload loom-software-developer '{"agent_type":"loom-lead-engineer"}')"
	expect_allowed "case 5, a lead's own team"
	expect_unasked "case 5, a lead's own team"

	write_stage sess-2
	run "$DENY" 0 "$(payload)"
	expect_allowed "case 5, stage bound to another session"
	expect_unasked "case 5, stage bound to another session"
	write_stage sess-1

	run "$DENY" 0 "$(payload)" -u LOOM_MAIN_AGENT_PID
	expect_allowed "case 5, no live main agent"
	expect_unasked "case 5, no live main agent"
}

case_planted_queue() {
	rm "$QUEUE"
	ln -s /dev/null "$QUEUE"
	run "$DENY" 0 "$(payload)"
	asked || fail "case 6, symlinked queue: unit-claim was not called"
	expect_refused "case 6, symlinked queue" "unit u9"
	ln -sfn "$T/absent" "$QUEUE"
	run "$DENY" 0 "$(payload)"
	expect_refused "case 6, dangling symlink" "unit u9"
	rm "$QUEUE"
	echo '{}' >"$QUEUE"
}

case_exempt_types() {
	local type caller
	for type in Explore loom-logic-prober loom-advisor; do
		run "$DENY" 0 "$(payload "$type")"
		expect_allowed "case 7, exempt $type"
		expect_unasked "case 7, exempt $type"
	done
	for caller in loom-advisor loom-software-developer; do
		run "$DENY" 0 "$(payload Explore "{\"agent_type\":\"$caller\"}")"
		expect_allowed "case 9, Explore sent by $caller"
		expect_unasked "case 9, Explore sent by $caller"
	done
}

case_worker_spawns() {
	local caller
	for caller in loom-software-developer loom-software-engineer loom-senior-software-engineer \
		loom-code-reviewer loom-advisor some-unknown-type; do
		run "$ALLOW" 0 "$(payload loom-software-developer "{\"agent_type\":\"$caller\"}")"
		expect_refused "case 8, spawn by $caller" "$RULE"
		grep -q "A $caller worker reports" "$T/stderr" || fail "case 8, spawn by $caller: caller not named"
		expect_unasked "case 8, spawn by $caller"
	done
	run "$ALLOW" 0 "$(payload loom-software-developer "{\"transcript_path\":\"$T/claude-1/subagents/agent-a1.jsonl\"}")"
	expect_refused "case 8, subagent known by transcript" "$RULE"
	grep -q 'A subagent worker reports' "$T/stderr" || fail "case 8, subagent known by transcript: not named subagent"
	expect_unasked "case 8, subagent known by transcript"
}

case_unrecognised_payload() {
	run "$DENY" 0 "$(payload loom-software-developer "{\"transcript_path\":\"$T/other.jsonl\"}")"
	expect_refused "case 10, unrecognised payload" "unit u9"
	asked || fail "case 10, unrecognised payload: unit-claim was not called"
}

expect_bad_payload() {
	[[ "$RC" == 2 ]] || fail "$1: expected exit 2"
	grep -q 'spawn-guard/bad-payload] LOOM: BLOCKED' "$T/stderr" || fail "$1: wrong refusal"
	expect_unasked "$1"
}

# A payload whose second half arrives after the read's time limit.
late_payload() {
	local input
	input=$(payload)
	printf '%s' "${input:0:200}"
	sleep 2
	printf '%s' "${input:200}" 2>/dev/null || true
}

# A PATH holding every system command but jq.
no_jq_path() {
	local dir="$T/nojq" tool
	if [[ ! -d "$dir" ]]; then
		mkdir "$dir"
		for tool in /bin/* /usr/bin/*; do
			[[ "${tool##*/}" == jq ]] || ln -s "$tool" "$dir/${tool##*/}" 2>/dev/null || true
		done
	fi
	printf '%s' "$dir"
}

case_unreadable_payload() {
	local input cut
	input=$(payload)
	cut="${input:0:200}"
	run "$ALLOW" 0 ''
	expect_bad_payload "case 11, empty stdin"
	run "$ALLOW" 0 "$cut"
	expect_bad_payload "case 11, cut payload"
	run_stdin "$ALLOW" 0 < <(late_payload)
	expect_bad_payload "case 11, late second half"
	run "$ALLOW" 0 "$input" LOOM_HOOK_PATH="$(no_jq_path)"
	[[ "$RC" == 2 ]] || fail "case 11, no jq: expected exit 2"
	grep -q 'jq is not installed' "$T/stderr" || fail "case 11, no jq: not named"

	# Without a queue the hook stays open: it is no blocking guard there.
	rm "$QUEUE"
	run "$ALLOW" 0 ''
	expect_allowed "case 12, empty stdin outside a queue"
	run "$ALLOW" 0 "$cut"
	expect_allowed "case 12, cut payload outside a queue"
	run "$ALLOW" 0 "$input" LOOM_HOOK_PATH="$(no_jq_path)"
	[[ "$RC" == 1 ]] || fail "case 12, no jq outside a queue: expected exit 1"
	echo '{}' >"$QUEUE"
}

# Two JSON documents make jq print a tool name of two lines, which matches no
# case arm: under the queue check that refuses.
case_tool_name_not_one_line() {
	local two
	two="$(payload)"$'\n'"$(payload)"
	run "$ALLOW" 0 "$two"
	expect_refused "case 13, two documents" "this stage runs a unit queue and the payload's tool name is not one line"
	expect_unasked "case 13, two documents"

	rm "$QUEUE"
	run "$ALLOW" 0 "$two"
	expect_allowed "case 13, two documents outside a queue"
	echo '{}' >"$QUEUE"
}

case_verdicts
case_fails_closed
case_does_not_apply
case_planted_queue
case_exempt_types
case_worker_spawns
case_unrecognised_payload
case_unreadable_payload
case_tool_name_not_one_line

echo "PASS"
