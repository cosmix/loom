#!/usr/bin/env bash
# loom-relay.sh kind derivation: only a command segment whose effective command
# word is exactly `loom`, running a relaying subcommand, contributes its kind -
# seen through VAR= prefixes, wrappers, `&&`, pipes and `sh -c` - while quoted
# prose, heredoc bodies and other commands contribute nothing, and a subagent
# never gets a control kind.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
HOOK="$ROOT/loom-hooks/loom-relay.sh"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-relaytest.XXXXXX")
trap 'rm -rf "$TMP"' EXIT

STUB="$TMP/bin/loom"
LOG="$TMP/stub.log"
mkdir -p "$TMP/bin" "$TMP/scratch/session-1"
cat >"$STUB" <<'SH'
#!/usr/bin/env bash
printf '%s\n' "$*" >"$STUB_LOG"
cat >/dev/null
SH
chmod +x "$STUB"

LINE='LOOM_RELAY_V1 kind=memory id=0123456789abcdef0123456789abcdef sha256=e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 bytes=42'

# _run_hook <payload> - Run the hook with <payload> on stdin, capturing the
# helper's argv log (if called) and the hook's own stdout.
_run_hook() {
	rm -f "$LOG"
	printf '%s' "$1" | env -i HOME="$TMP" PATH="$PATH" STUB_LOG="$LOG" \
		LOOM_SESSION_ID=session-1 LOOM_SCRATCH_DIR="$TMP/scratch/session-1" LOOM_BIN="$STUB" \
		bash "$HOOK"
}

# allowed_for <command> [agent_type] - the --allowed-kinds value the hook
# handed the helper for <command>, with a relay line in its stdout.
allowed_for() {
	local input argv
	input=$(jq -nc --arg c "$1" --arg o "$LINE" --arg a "${2:-}" \
		'{tool_name: "Bash", tool_input: {command: $c}, tool_response: {stdout: $o}}
		+ (if $a == "" then {} else {agent_type: $a} end)')
	_run_hook "$input" >/dev/null
	if [[ ! -e "$LOG" ]]; then
		printf '<helper not called>'
		return 0
	fi
	argv=$(<"$LOG")
	printf '%s' "${argv#hook relay --allowed-kinds }"
}

# allowed_for_no_line <command> - As allowed_for, but the command's stdout
# carries NO relay line, so the hook can only see the command text itself.
allowed_for_no_line() {
	local input argv
	input=$(jq -nc --arg c "$1" \
		'{tool_name: "Bash", tool_input: {command: $c}, tool_response: {stdout: "ok"}}')
	_run_hook "$input" >/dev/null
	if [[ ! -e "$LOG" ]]; then
		printf '<helper not called>'
		return 0
	fi
	argv=$(<"$LOG")
	printf '%s' "${argv#hook relay --allowed-kinds }"
}

# hook_stdout_no_line <command> - The hook's own stdout for <command>, whose
# tool output carries no relay line.
hook_stdout_no_line() {
	local input
	input=$(jq -nc --arg c "$1" \
		'{tool_name: "Bash", tool_input: {command: $c}, tool_response: {stdout: "ok"}}')
	_run_hook "$input"
}

# hook_stdout_for <command> - The hook's own stdout for <command>, whose tool
# output DOES carry a relay line.
hook_stdout_for() {
	local input
	input=$(jq -nc --arg c "$1" --arg o "$LINE" \
		'{tool_name: "Bash", tool_input: {command: $c}, tool_response: {stdout: $o}}')
	_run_hook "$input"
}

FAILED=0
# expect <kinds> <command> [agent_type]
expect() {
	local got
	got=$(allowed_for "$2" "${3:-}")
	if [[ "$got" != "$1" ]]; then
		echo "FAIL: [$2] agent='${3:-}': expected '$1', got '$got'" >&2
		FAILED=1
	fi
}

# expect_no_line <kinds> <command> - allowed_for_no_line assertion: reaching
# the helper never depends on a relay line being present in the command's own
# output.
expect_no_line() {
	local got
	got=$(allowed_for_no_line "$2")
	if [[ "$got" != "$1" ]]; then
		echo "FAIL: [$2] (no relay line): expected '$1', got '$got'" >&2
		FAILED=1
	fi
}

# expect_stdout_empty <command> - hook_stdout_no_line must print nothing: no
# diagnostic may fire (NOTIFY=0) for a command whose output carries neither a
# relay line nor a persisted-output marker.
expect_stdout_empty() {
	local got
	got=$(hook_stdout_no_line "$1")
	if [[ -n "$got" ]]; then
		echo "FAIL: [$1] (no relay line): expected empty hook stdout, got '$got'" >&2
		FAILED=1
	fi
}

expect memory 'loom memory note "x"'
expect memory 'loom memory decision "chose x" --context "y"'
expect memory 'loom memory change "x"'
expect memory 'loom memory question "x"'
expect memory 'loom memory resolve 0123456789abcdef --outcome applied --target doc/loom/knowledge/mistakes.md'
expect '' 'loom memory pending'
expect '' 'loom memory list'
expect block 'loom stage block stage-a --reason "stuck"'
expect dispute 'loom stage dispute-criteria stage-a --criterion 2 --reason "flaky"'
expect file-dispute 'loom stage dispute-criteria stage-a --field impact-tests --test IT-cargo-test:. --reason "x"'
expect file-dispute 'loom stage dispute-criteria stage-a --field=impact-tests --test IT-pytest:. --reason "x"'
expect dispute 'loom stage dispute-criteria stage-a --field wiring --criterion-index 0 --reason "impact-tests"'
expect file-dispute 'loom stage dispute-findings stage-a --finding F-1-1 --reason "wrong"'
expect file-dispute 'loom stage dispute-contract stage-a --contract rejects-x --reason "wrong"'
expect file-dispute 'loom stage dispute-contract stage-a --contract rejects-x --contract rejects-y --replacement tests/x.rs=/tmp/x.rs --reason "wrong"'
expect file-dispute 'loom stage dispute-integrity stage-a --event E-1 --reason "sound"'
expect handoff 'loom handoff --stage stage-a --session s --trigger ceiling'
expect merge-resolved 'loom stage merge stage-a --resolved'
expect '' 'loom stage merge stage-a'
expect verdict 'loom stage adjudicate --stage stage-a --dispute 1'
expect freeze-contracts 'loom stage contracts freeze stage-a'
expect '' 'loom stage contracts show stage-a'
expect '' 'loom stage contracts restore stage-a --contract rejects-x'
expect '' 'loom stage contracts show freeze'
expect subagents:control 'loom stage units amend s u --owns a'
expect '' 'loom stage units amend s u --owns a' general-purpose
expect '' 'loom stage units show s'
expect telemetry 'loom knowledge context --query "x" --budget-tokens 800'
expect memory 'cd loom && loom memory note x'
expect memory 'FOO=1 loom memory note x'
expect memory 'env FOO=1 timeout 30 loom memory note x'
expect memory "bash -c 'loom memory note x'"
expect memory '/home/u/.local/bin/loom memory note x'
expect memory 'loom memory note x 2>&1 | tail -5'
expect memory,block 'loom memory note x; loom stage block stage-a'
expect '' 'cat output.txt'
expect '' 'echo "loom memory note x"'
expect '' 'loom-link memory note x'
expect '' 'rg -n loom memory'
expect '' $'cat <<\'EOF\'\nloom memory note x\nEOF'
# A subagent never relays a control kind; its memory and telemetry still flow.
expect '' 'loom stage block stage-a --reason r' general-purpose
expect '' 'loom stage contracts freeze stage-a' general-purpose
expect '' 'loom stage dispute-findings stage-a --finding F-1-1 --reason "wrong"' general-purpose
expect '' 'loom stage dispute-contract stage-a --contract rejects-x --reason "wrong"' general-purpose
expect '' 'loom stage dispute-contract stage-a --contract rejects-x --contract rejects-y --reason "wrong"' general-purpose
expect '' 'loom stage dispute-integrity stage-a --event E-1 --reason "sound"' general-purpose
expect memory 'loom memory note x; loom handoff --trigger ceiling' general-purpose
expect telemetry 'loom knowledge context --query x' general-purpose

# `loom stage commit` relays the `commit` control kind: seen through `cd &&`,
# dropped for a subagent, and never read out of quoted prose.
expect commit 'loom stage commit s1 -m "feat(x): y"'
expect commit 'cd loom && loom stage commit s1 -m x'
expect '' 'loom stage commit s1 -m "feat(x): y"' general-purpose
expect '' 'cd loom && loom stage commit s1 -m x' general-purpose
expect '' 'echo "loom stage commit s1"'

# `loom check` relays the `check` kind, which is not a control kind: the
# main agent and a subagent both keep it.
expect check 'loom check s1'
expect check 'loom check s1 --no-cache'
expect check 'cd loom && loom check s1'
expect check 'loom check s1' general-purpose
expect check 'cd loom && loom check s1 --no-cache' general-purpose
expect '' 'echo "loom check s1"'

# `loom stage complete` relays the `complete` control kind: the main agent's
# completion request reaches the daemon, a subagent's never does.
expect complete 'loom stage complete s1'
expect complete 'cd loom && loom stage complete s1'
expect '' 'loom stage complete s1' general-purpose
expect '' 'cd loom && loom stage complete s1' general-purpose
expect '' 'echo "loom stage complete s1"'

# A `loom memory` write command reaches the helper even when its own output
# carries no relay line (the case the helper's leftover-ticket sweep exists
# for); an unrelated command never does, and stays completely silent.
expect_no_line memory 'loom memory note --help'
expect_no_line memory 'loom memory resolve 0123456789abcdef --outcome promoted > /dev/null'
expect_no_line '<helper not called>' 'ls -la'
expect_no_line '<helper not called>' 'echo "out of memory error"'
expect_stdout_empty 'echo "out of memory error"'

# `loom subagents start|message|cancel` relay the `subagents:control` control
# kind: the main agent's request reaches the daemon, a subagent's never does,
# and the read-only and operator subcommands relay nothing.
SUB_START='loom subagents start --provider codex --unit-id u1 --brief /w/brief.md --model gpt-6.1-terra --effort xhigh'
SUB_MESSAGE="loom subagents message --worker codex:u1 --invocation inv-0123456789abcdef0123456789abcdef --delivery steer --message-id m1 --text 'go on'"
SUB_CANCEL="loom subagents cancel --worker codex:u1 --invocation inv-0123456789abcdef0123456789abcdef --reason 'wrong brief'"
for sub_command in "$SUB_START" "$SUB_MESSAGE" "$SUB_CANCEL"; do
	expect subagents:control "$sub_command"
	expect '' "$sub_command" general-purpose
done
expect subagents:control "cd loom && $SUB_START"
expect '' 'loom subagents status --worker codex:u1'
expect '' 'loom subagents result --worker codex:u1'
expect '' 'loom subagents release --stage s --invocation i'
expect '' 'loom subagents watch --worker codex:u1'
expect '' 'loom subagents status --worker agy:u1'
expect '' 'loom subagents result --worker agy:u1'
expect '' 'loom subagents watch --worker agy:u1'
expect '' 'loom subagents list'
expect '' 'echo "loom subagents start --provider codex"'

UNPARSEABLE='echo "start memory end'
expect_no_line '<helper not called>' "$UNPARSEABLE"
expect_stdout_empty "$UNPARSEABLE"

# Mirror of the case above WITH a relay line present: the "could not be
# parsed" diagnostic must still fire, pinning the NOTIFY guard from both
# sides.
got=$(hook_stdout_for "$UNPARSEABLE")
case "$got" in
*'could not be parsed'*) ;;
*)
	echo "FAIL: [$UNPARSEABLE] with relay line: expected 'could not be parsed' message, got '$got'" >&2
	FAILED=1
	;;
esac

[[ $FAILED -eq 0 ]] || exit 1
echo "loom-relay kinds: ok"
