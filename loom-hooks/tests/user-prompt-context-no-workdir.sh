#!/usr/bin/env bash
# LOOM_WORK_DIR unset means there is no loom session to retrieve against -
# the hook must exit 0 with no output, without ever invoking `loom`.
#
# has_retrievable_context() also falls open when LOOM_WORK_DIR is unset by
# walking upward from $PWD for `.loom/work/`, `doc/loom/knowledge/`, or `.loom/cache/context-v1/` - so this test must run
# from a cwd genuinely
# outside any loom checkout, or it would find this repo's own trees and invoke
# the stub after all. Use `/`, not the temp directory: restricted test runs set
# TMPDIR inside the checkout, which would make even a fresh temp child inherit
# the repository's retrieval roots during the upward walk.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
HOOK="$ROOT/loom-hooks/user-prompt-context.sh"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$TMP/bin"

cat >"$TMP/bin/loom" <<'SH'
#!/usr/bin/env bash
echo "SHOULD_NOT_RUN"
SH
chmod +x "$TMP/bin/loom"

INPUT='{"session_id":"s1","prompt":"a perfectly ordinary implementation question about the codebase"}'

set +e
OUTPUT=$(cd / && printf '%s' "$INPUT" |
	env -u LOOM_WORK_DIR -u LOOM_MAIN_AGENT_PID -u LOOM_WORKTREE_PATH -u LOOM_SESSION_ID \
	PATH="$TMP/bin:/usr/bin:/bin" LOOM_STAGE_ID="test-stage" \
	bash "$HOOK")
CODE=$?
set -e

if [[ $CODE -ne 0 ]]; then
	echo "FAIL: expected exit 0, got $CODE"
	exit 1
fi
if [[ -n "$OUTPUT" ]]; then
	echo "FAIL: expected no output when LOOM_WORK_DIR is unset, got: $OUTPUT"
	exit 1
fi

# From inside a repository whose loom tree lives under docs/, the upward walk
# finds the tree, so the hook delegates to `loom`. A control repository with no
# tree must not delegate; when it does, this temp dir sits inside a loom
# checkout and the walk proves nothing, so the check is skipped.
cat >"$TMP/bin/loom" <<SH
#!/usr/bin/env bash
touch "$TMP/invoked"
SH
run_in_repo() {
	rm -f "$TMP/invoked"
	(cd "$1" && printf '%s' "$INPUT" |
		env -u LOOM_WORK_DIR -u LOOM_MAIN_AGENT_PID -u LOOM_WORKTREE_PATH -u LOOM_SESSION_ID -u LOOM_DOCS_ROOT \
			PATH="$TMP/bin:/usr/bin:/bin" LOOM_BIN="$TMP/bin/loom" LOOM_STAGE_ID="test-stage" \
			bash "$HOOK" >/dev/null) || true
	[[ -e "$TMP/invoked" ]]
}
mkdir -p "$TMP/control" "$TMP/empty-repo/docs/loom/knowledge" "$TMP/docs-repo/docs/loom/knowledge"
printf '# Index\n' >"$TMP/docs-repo/docs/loom/knowledge/INDEX.md"
(cd "$TMP/empty-repo" && git init -q)
(cd "$TMP/control" && git init -q)
(cd "$TMP/docs-repo" && git init -q)
if run_in_repo "$TMP/control"; then
	echo "SKIP: the temp dir sits inside a loom checkout"
elif run_in_repo "$TMP/empty-repo"; then
	echo "FAIL: an empty docs/loom/knowledge directory was taken for a knowledge tree"
	exit 1
elif ! run_in_repo "$TMP/docs-repo"; then
	echo "FAIL: a docs/loom/knowledge repository was not found by the upward walk"
	exit 1
else
	# A checkout path that reads as a glob pattern is still a literal path.
	mv "$TMP/docs-repo" "$TMP/[app]"
	if ! run_in_repo "$TMP/[app]"; then
		echo "FAIL: the walk took a checkout path with brackets for a pattern"
		exit 1
	fi
fi

echo "PASS"
