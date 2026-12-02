#!/usr/bin/env bash
# A blocking PreToolUse guard refuses (exit 2, one bad-payload line on stderr)
# an empty, truncated or tool_name-less payload and allows an unrelated tool;
# the advisory hooks keep allowing empty input.
set -euo pipefail
HOOKS=$(cd "$(dirname "$0")/.." && pwd)
source "$HOOKS/tests/_loom_hook.sh"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-bad-payload.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$TMP/home" "$TMP/cwd" "$TMP/scratch"

fail() {
	echo "FAIL: $1"
	exit 1
}

# run_hook <hook> <stdin> [arg] - sets RC and ERR (stderr only). A *.sh hook
# is a shell script; any other name is a built-in guard of the binary.
run_hook() {
	local hook="$1" body="$2" command
	shift 2
	if [[ "$hook" == *.sh ]]; then
		command=(bash "$HOOKS/$hook")
	else
		command=("$LOOM_HOOK_TEST_BIN" hook run "$hook")
	fi
	RC=0
	ERR=$(cd "$TMP/cwd" && printf '%s' "$body" | env -i PATH="$PATH" HOME="$TMP/home" \
		LOOM_SESSION_ID=session-1 LOOM_SCRATCH_DIR="$TMP/scratch" LOOM_STAGE_ID=stage-1 \
		"${command[@]}" "$@" 2>&1 >/dev/null) || RC=$?
}

# "hook [arg]" entries; codex-apply-patch.sh runs in its pre mode.
BLOCKING=(
	"codex-apply-patch.sh pre" commit-filter git-add-guard worktree-isolation
	worktree-file-guard.sh plans-path-guard.sh credential-guard.sh loom-relay-guard
	loom-control-complete loom-control-subagents
)
BODIES=('' '{"tool_name":"Ba' '{}')
for entry in "${BLOCKING[@]}"; do
	# Word splitting is intended: it separates the hook from its argument.
	# shellcheck disable=SC2086
	set -- $entry
	hook=$1
	shift
	for body in "${BODIES[@]}"; do
		run_hook "$hook" "$body" "$@"
		[[ $RC -eq 2 ]] || fail "$hook must exit 2 for stdin '$body', got $RC: $ERR"
		[[ "$ERR" == *"bad-payload"* && "$(printf '%s\n' "$ERR" | wc -l | tr -d ' ')" == 1 ]] ||
			fail "$hook must print one bad-payload line for stdin '$body', got: $ERR"
	done
	run_hook "$hook" '{"tool_name":"NoSuchTool"}' "$@"
	[[ $RC -eq 0 ]] || fail "$hook must allow an unrelated tool, got $RC: $ERR"
done

# Without jq on PATH, loom_require_payload blocks with the jq guidance, not the
# "retry the call" bad-payload line (the payload cannot be judged either way).
mkdir -p "$TMP/nojq"
BASH_BIN=$(command -v bash)
for body in '' '{"tool_name":"Bash"}'; do
	RC=0
	ERR=$(printf '%s' "$body" | env -i PATH="$TMP/nojq" HOME="$TMP/home" "$BASH_BIN" -c \
		'source "$1/_common.sh"; source "$1/_bounded.sh"; IFS= read -r -d "" INPUT_JSON || true; loom_require_payload guard.sh' \
		_ "$HOOKS" 2>&1 >/dev/null) || RC=$?
	[[ $RC -eq 2 ]] || fail "loom_require_payload without jq must exit 2 for stdin '$body', got $RC: $ERR"
	[[ "$ERR" == *"jq is not installed"* && "$ERR" != *"Retry the call"* ]] ||
		fail "loom_require_payload without jq must print the jq guidance for stdin '$body', got: $ERR"
done

for hook in prefer-modern-tools no-preexisting-failures.sh; do
	run_hook "$hook" ''
	[[ $RC -eq 0 ]] || fail "advisory $hook must allow empty input, got $RC: $ERR"
done
echo "PASS"
