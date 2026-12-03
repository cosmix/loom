#!/usr/bin/env bash
# Exercise the guards against their shared policy. The worktree-file-guard
# script reads the installed copy, so data drift is exercised on it; the
# worktree-isolation guard compiles the policy into the binary (its unit tests
# cover drift and corruption).
set -euo pipefail

SOURCE="$(cd "$(dirname "$0")/.." && pwd)"
source "$SOURCE/tests/_loom_hook.sh"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-policy-test.XXXXXX")
TMP=$(cd -P "$TMP" && pwd -P)
trap 'rm -rf "$TMP"' EXIT
HOOKS="$TMP/hooks"
WORKTREE="$TMP/repo/.worktrees/policy-test"
SHARED="$TMP/repo/.loom/work"
mkdir -p "$HOOKS" "$WORKTREE/.loom" "$WORKTREE/src" "$SHARED/handoffs" "$TMP/tmpdir"
chmod 700 "$TMP/tmpdir"
cp "$SOURCE/"*.sh "$SOURCE/"*.py "$HOOKS/"
cp "$SOURCE/worktree-policy.json" "$HOOKS/"
ln -s ../../../.loom/work "$WORKTREE/.loom/work"

# A *.sh hook is an installed script; any other name is a built-in guard.
expect_status() {
    local expected="$1" hook="$2" payload="$3" output status=0 command
    if [[ "$hook" == *.sh ]]; then
        command=(bash "$HOOKS/$hook")
    else
        command=("$LOOM_HOOK_TEST_BIN" hook run "$hook")
    fi
    output=$(cd "$WORKTREE" && printf '%s' "$payload" |
        env -u LOOM_SCRATCH_DIR -u LOOM_WORK_DIR TMPDIR="$TMP/tmpdir" "${command[@]}" 2>&1) || status=$?
    if [[ "$status" -ne "$expected" ]]; then
        printf 'FAIL: %s expected %s, got %s: %s\n' "$hook" "$expected" "$status" "$output" >&2
        exit 1
    fi
}

bash_payload() {
    jq -nc --arg command "$1" '{tool_name:"Bash",tool_input:{command:$command}}'
}

file_payload() {
    jq -nc --arg path "$1" '{tool_name:"Write",tool_input:{file_path:$path}}'
}

change_policy() {
    jq "$1" "$HOOKS/worktree-policy.json" >"$HOOKS/policy.next"
    mv "$HOOKS/policy.next" "$HOOKS/worktree-policy.json"
}

expect_status 0 worktree-isolation "$(bash_payload 'git --fixture-root=/tmp status')"
expect_status 2 worktree-isolation "$(bash_payload 'git --work-tree=/tmp status')"
expect_status 0 worktree-file-guard.sh "$(file_payload '.loom/work/handoffs/proof.md')"

# Change a temporary installed copy: the script must consume the data, rather
# than silently retaining old literals.
change_policy '.shared_state.handoffs.live_write = "deny"'
expect_status 2 worktree-file-guard.sh "$(file_payload '.loom/work/handoffs/proof.md')"

# Changes to lexical primitives reach the script. The path holds no `..`, so
# only the changed component makes it a traversal candidate.
change_policy '.parent_pair = "fixture-parent" | .parent_component = "fixture-component"'
expect_status 2 worktree-file-guard.sh "$(file_payload 'src/fixture-component')"

for corruption in missing malformed schema invalid_regex; do
    cp "$SOURCE/worktree-policy.json" "$HOOKS/worktree-policy.json"
    case "$corruption" in
    missing) rm "$HOOKS/worktree-policy.json" ;;
    malformed) printf '{' >"$HOOKS/worktree-policy.json" ;;
    schema) printf '{}' >"$HOOKS/worktree-policy.json" ;;
    invalid_regex) change_policy '.parent_pair = "["' ;;
    esac
    expect_status 2 worktree-file-guard.sh "$(file_payload 'src/main.rs')"
done

echo PASS
