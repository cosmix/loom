#!/usr/bin/env bash
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
source "$ROOT/loom-hooks/tests/_loom_hook.sh"
# The guard trusts a LOOM_BIN only outside the shared temporary directories, so
# the fixture and its stub binary live under the build directory.
mkdir -p "$ROOT/loom/target"
TMP=$(mktemp -d "$ROOT/loom/target/loom-hooktest.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
TMP=$(cd "$TMP" && pwd -P)
WORKTREE="$TMP/repo/.worktrees/build-api"
MAIN_REPO="$TMP/repo"
mkdir -p "$TMP/bin" "$WORKTREE" "$TMP/home"

# The guard only compares paths; the stub is never run.
cat >"$TMP/bin/loom" <<'SH'
#!/usr/bin/env bash
exit 0
SH
chmod +x "$TMP/bin/loom"

PINNED="$TMP/bin/loom stage complete build-api"
HOOK_RC=0
HOOK_OUTPUT=""

run_payload() {
	local payload=$1
	set +e
	HOOK_OUTPUT=$(printf '%s' "$payload" |
		env PATH="$TMP/bin:/usr/bin:/bin" HOME="$TMP/home" \
			LOOM_BIN="${TEST_BIN_OVERRIDE:-$TMP/bin/loom}" \
			LOOM_STAGE_ID="${TEST_STAGE_ID:-build-api}" LOOM_SESSION_ID="${TEST_SESSION_ID:-session-123}" \
			LOOM_SESSION_TYPE="${TEST_SESSION_TYPE:-}" LOOM_SCRATCH_DIR="${TEST_SCRATCH_DIR:-}" \
			LOOM_WORKTREE_PATH="${TEST_WORKTREE_OVERRIDE:-$WORKTREE}" "$LOOM_HOOK_TEST_BIN" hook run loom-control-complete 2>&1)
	HOOK_RC=$?
	set -e
}

run_pre() {
	local payload
	payload=$(jq -n --arg command "$1" '{tool_name:"Bash",tool_input:{command:$command}}')
	run_payload "$payload"
}

assert_rc() {
	[[ "$HOOK_RC" == "$1" ]] || { echo "expected rc $1, got $HOOK_RC: $HOOK_OUTPUT" >&2; exit 1; }
}

assert_output() {
	[[ "$HOOK_OUTPUT" == *"$1"* ]] || { echo "missing output '$1': $HOOK_OUTPUT" >&2; exit 1; }
}

expect_pre_blocked() {
	run_pre "$1"
	assert_rc 2
	assert_output 'LOOM_CONTROL_ERROR:'
}

run_pre "$PINNED"
assert_rc 0

# A stale PostToolUse registration is inert: the guard carries no verdict.
payload=$(jq -n --arg command "$PINNED" \
	'{tool_name:"Bash",tool_input:{command:$command},tool_response:{stdout:"done",is_error:false}}')
run_payload "$payload"
assert_rc 0
[[ -z "$HOOK_OUTPUT" ]] || { echo "PostToolUse payload emitted output: $HOOK_OUTPUT" >&2; exit 1; }

# Fail-closed regressions plus the detector matrix: every invalid attempt is
# rejected before the command runs.
symlink_bin="$TMP/bin/loom-link"
ln -s "$TMP/bin/loom" "$symlink_bin"
INVALID_COMMANDS=(
	"loom() { \"$TMP/bin/loom\" \"\$@\"; }; loom stage complete build-api"
	"alias loom='$TMP/bin/loom'; loom stage complete build-api"
	"$symlink_bin stage complete build-api"
	"env -u RUSTC_WRAPPER $PINNED"
	"NAME=value $PINNED"
	"$PINNED | cat"
	"$PINNED ; true"
	"$PINNED && true"
	"$PINNED > out"
	"$PINNED &"
	"$PINNED"$'\n'"true"
	"bash -c '$PINNED'"
	"sh -lc '$PINNED'"
	'$LOOM_BIN stage complete build-api'
	"$TMP/bin/loom stage \"complete\" build-api"
	"$TMP/bin/loom stage com\\plete build-api"
	"$TMP/bin/loom stage compl\"\"ete build-api"
	"$TMP/bin/loom stage com\\"$'\n'"plete build-api"
	"$PINNED --force"
	"$PINNED unexpected"
)
for invalid_command in "${INVALID_COMMANDS[@]}"; do
	expect_pre_blocked "$invalid_command"
done
run_pre 'loom stage complete build-api "'
assert_rc 2
assert_output '[loom-control-complete/unparsed] '

TEST_BIN_OVERRIDE="$symlink_bin" run_pre "$symlink_bin stage complete build-api"
assert_rc 2
assert_output 'LOOM_CONTROL_ERROR:'

for session_type in knowledge merge; do
	TEST_SESSION_TYPE="$session_type" TEST_WORKTREE_OVERRIDE="$MAIN_REPO" \
		run_pre 'loom stage complete build-api'
	assert_rc 0
	[[ -z "$HOOK_OUTPUT" ]] || { echo "$session_type main-repo session emitted a pin" >&2; exit 1; }
done

nested_main="$TMP/outer/.worktrees/container/repo"
real_nested_worktree="$nested_main/.worktrees/build-api"
mkdir -p "$real_nested_worktree"
TEST_WORKTREE_OVERRIDE="$nested_main" run_pre 'loom stage complete build-api'
assert_rc 0
[[ -z "$HOOK_OUTPUT" ]] || { echo "nested main-repo path emitted a pin" >&2; exit 1; }
TEST_WORKTREE_OVERRIDE="$real_nested_worktree" run_pre 'loom stage complete build-api'
assert_rc 0
[[ "$(jq -r .hookSpecificOutput.updatedInput.command <<<"$HOOK_OUTPUT")" == "$PINNED" ]] ||
	{ echo "bare completion was not rewritten to the pinned command: $HOOK_OUTPUT" >&2; exit 1; }

# No variable but LOOM_BIN names a candidate: a test-binary override is ignored.
set +e
production_output=$(jq -n --arg command "$PINNED" '{tool_name:"Bash",tool_input:{command:$command}}' |
	env -u LOOM_BIN PATH="/usr/bin:/bin" HOME="$TMP/empty-home" LOOM_CONTROL_TESTING=1 \
		LOOM_CONTROL_TEST_BIN="$TMP/bin/loom" LOOM_STAGE_ID=build-api LOOM_SESSION_ID=session-123 \
		LOOM_WORKTREE_PATH="$WORKTREE" "$LOOM_HOOK_TEST_BIN" hook run loom-control-complete 2>&1)
rc=$?
set -e
[[ "$rc" == 2 ]] || { echo "test binary override was honoured" >&2; exit 1; }
[[ "$production_output" == *LOOM_CONTROL_ERROR:* ]] || { echo "production rejection lacked a reason" >&2; exit 1; }

echo PASS
