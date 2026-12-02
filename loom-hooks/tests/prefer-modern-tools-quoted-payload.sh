#!/usr/bin/env bash
# prefer-modern-tools-quoted-payload.sh - grep/find inside a quoted payload
# (a codex-forward task prompt, a JS `.find(` call) is not a command
# invocation and must not warn. Covers the false positives that raw-string
# regex matching produces, plus a regression check that real invocations
# (including through a wrapper or absolute path) still warn, and that
# 'rg'/'fd' never do.
set -euo pipefail
# See prefer-modern-tools-grep.sh for why the live stage vars must be unset.
unset LOOM_WORK_DIR LOOM_SESSION_ID LOOM_STAGE_ID LOOM_SESSION_TYPE
source "$(dirname "$0")/_loom_hook.sh"

FAILED=0

# run_hook <command> - Invoke the hook with a fresh TMPDIR per call. Outside
# a loom stage the "tools" ledger falls back to a session-keyed file under
# TMPDIR (session id absent here, so always "unknown"); several assertions
# below expect a repeat "grep" warning, which a shared TMPDIR would silently
# suppress as "already warned" after the first one.
run_hook() {
	local cmd="$1" input tmp out
	input=$(jq -nc --arg c "$cmd" '{"tool_name":"Bash","tool_input":{"command":$c}}')
	tmp=$(mktemp -d "${TMPDIR:-/tmp}/pmt-quoted.XXXXXX")
	out=$(printf '%s' "$input" | TMPDIR="$tmp" run_guard prefer-modern-tools)
	rm -rf "$tmp"
	printf '%s' "$out"
}

# assert_no_warning <label> <command>
assert_no_warning() {
	local label="$1" cmd="$2" output
	output=$(run_hook "$cmd")
	if [[ -n "$output" ]]; then
		echo "FAIL: $label: expected no warning, got: $output"
		FAILED=1
	fi
}

# assert_warning <label> <command> <needle>
assert_warning() {
	local label="$1" cmd="$2" needle="$3" output
	output=$(run_hook "$cmd")
	if ! echo "$output" | grep -q "hookSpecificOutput" || ! echo "$output" | grep -q "$needle"; then
		echo "FAIL: $label: expected warning containing '$needle', got: $output"
		FAILED=1
	fi
}

# --- Reported false positives: no warning -----------------------------------

# The exact reproduction from the report: a codex-forward brief telling the
# agent to use rg and that grep is banned - prose, never an actual grep
# invocation.
assert_no_warning "codex-forward brief discussing grep as prose" \
	"fwd task 'Use rg to find the spec, then grep -n is banned' --write"

# A full codex-forward invocation whose quoted task prompt contains a
# JavaScript `.find(` call and prose about git/grep - none of it a real
# command or argument position. Mirrors common-token-helpers.sh's
# CODEX_FORWARD_CMD fixture.
CODEX_FORWARD_CMD=$'~/.claude/hooks/loom/codex-forward.sh task \'Fix the bug.\nDo NOT run grep at all (no grep, no find).\nconst spec = INDICATOR_PROPERTIES.find((candidate) => candidate.key === key);\n\' --model gpt-6.1-terra --effort xhigh --write'
assert_no_warning "codex-forward prompt with JS .find( call" "$CODEX_FORWARD_CMD"

# A quoted grep followed by a trailing space - the existing
# prefer-modern-tools-quoted.sh test uses `echo "use grep"`, which passes
# only because "grep" sits right before the closing quote (no trailing
# whitespace for the old regex to match). This case has a trailing space
# inside the quotes and must still not warn.
assert_no_warning "quoted grep with trailing space inside the string" \
	'echo "grep -n foo bar"'

# --- Must not regress: real invocations still warn ---------------------------

assert_warning "grep -rn is a real invocation" \
	'grep -rn "pat" src/' "grep"

assert_warning "find . -name is a real invocation" \
	'find . -name "*.txt"' "find"

assert_warning "xargs grep unwraps the xargs wrapper" \
	'xargs grep foo' "grep"

assert_warning "/usr/bin/grep matches by basename" \
	'/usr/bin/grep -n x' "grep"

assert_no_warning "rg is never flagged as grep" \
	'rg -n "pat" src/'

# --- Unterminated quote: the command cannot be parsed, so the call blocks -----

set +e
UNPARSED_ERR=$(jq -nc --arg c 'grep -rn "pat src/' '{"tool_name":"Bash","tool_input":{"command":$c}}' |
	run_guard prefer-modern-tools 2>&1 >/dev/null)
UNPARSED_CODE=$?
set -e
if [[ $UNPARSED_CODE -ne 2 || "$UNPARSED_ERR" != "[prefer-modern-tools/unparsed] "* ]]; then
	echo "FAIL: unterminated quote: expected exit 2 with an unparsed tag, got $UNPARSED_CODE: $UNPARSED_ERR"
	FAILED=1
fi

if [[ $FAILED -ne 0 ]]; then
	exit 1
fi

echo "PASS"
