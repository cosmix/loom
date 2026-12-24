#!/usr/bin/env bash
set -euo pipefail
HOOK="$(dirname "$0")/../plans-path-guard.sh"
INPUT='{"tool_name":"Write","tool_input":{"file_path":"/home/user/.claude/plans/PLAN-feature.md","content":"# Plan"}}'
set +e
echo "$INPUT" | bash "$HOOK" 2>/dev/null
CODE=$?
set -e
if [[ $CODE -eq 2 ]]; then
    echo "PASS"
else
    echo "FAIL: expected exit 2 for Write to ~/.claude/plans/, got exit $CODE"
    exit 1
fi

# A project whose loom tree lives under docs/ is told to use ./docs/plans/.
ABS_HOOK="$(cd "$(dirname "$0")/.." && pwd)/plans-path-guard.sh"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-plans-guard.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$TMP/repo/docs/loom/knowledge"
printf '# Index\n' >"$TMP/repo/docs/loom/knowledge/INDEX.md"
(cd "$TMP/repo" && git init -q)
set +e
ERR=$(cd "$TMP/repo" && echo "$INPUT" | env -u LOOM_DOCS_ROOT bash "$ABS_HOOK" 2>&1 >/dev/null)
CODE=$?
set -e
if [[ $CODE -eq 2 && "$ERR" == *"./docs/plans/PLAN-<description>.md"* ]]; then
    echo "PASS"
else
    echo "FAIL: expected exit 2 naming ./docs/plans/ in a docs-root repo, got exit $CODE: $ERR"
    exit 1
fi
