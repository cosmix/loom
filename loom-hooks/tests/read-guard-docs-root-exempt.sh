#!/usr/bin/env bash
set -euo pipefail
for v in ${!LOOM_@}; do unset "$v"; done
HOOK="$(cd "$(dirname "$0")/.." && pwd)/read-guard.sh"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-docs.XXXXXX")
trap 'rm -rf "$TMP"' EXIT

# read_in <repo> <file> - run the hook from inside <repo> on a Read of <file>.
read_in() {
 local input
 input=$(jq -nc --arg fp "$2" '{tool_name:"Read",tool_input:{file_path:$fp}}')
 (cd "$1" && printf '%s' "$input" | env LOOM_STAGE_ID=stage-x TMPDIR="$TMP" bash "$HOOK")
}

# For each docs root name: INDEX.md is exempt, and a tier-1 file still warns.
# The warning on architecture.md proves the hook resolved the root; an
# unresolved root (always "doc") would treat docs/ files as plain reads and
# stay silent.
for root in doc docs; do
 repo="$TMP/$root-repo"
 knowledge="$repo/$root/loom/knowledge"
 mkdir -p "$knowledge"
 (cd "$repo" && git init -q)
 printf '# Index\n' > "$knowledge/INDEX.md"
 printf '# Architecture\n\nSome content.\n' > "$knowledge/architecture.md"
 output=$(read_in "$repo" "$knowledge/INDEX.md")
 [[ -z "$output" ]] || { echo "FAIL: $root: INDEX.md produced output: $output"; exit 1; }
 output=$(read_in "$repo" "$knowledge/architecture.md")
 context=$(printf '%s' "$output" | jq -r '.hookSpecificOutput.additionalContext // empty')
 [[ "$context" == *"tier-1 knowledge summary"* ]] || { echo "FAIL: $root: architecture.md gave no tier-1 warning: $output"; exit 1; }
done
echo "PASS: INDEX.md exempt and tier-1 files warn under doc/ and docs/"
