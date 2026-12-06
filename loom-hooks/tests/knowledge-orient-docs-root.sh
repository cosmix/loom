#!/usr/bin/env bash
set -euo pipefail
for v in ${!LOOM_@}; do unset "$v"; done
HOOK="$(cd "$(dirname "$0")/.." && pwd)/knowledge-orient.sh"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-docs.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
for name in one two three four; do mkdir -p "$TMP/$name"; (cd "$TMP/$name" && git init -q); done
for pair in one:docs two:doc three:docs four:doc; do
 repo=${pair%:*}; root=${pair#*:}
 mkdir -p "$TMP/$repo/$root/loom/knowledge"
 printf '# Index\n' > "$TMP/$repo/$root/loom/knowledge/INDEX.md"
done
mkdir -p "$TMP/three/doc"
printf 'readme\n' > "$TMP/three/doc/README.md"
run() { (cd "$TMP/$1" && printf '%s' '{"source":"startup"}' | env "${@:2}" bash "$HOOK" | jq -r '.hookSpecificOutput.additionalContext'); }
a=$(run one); [[ "$a" == *docs/loom/knowledge/* && "$a" == *'Docs root:'* ]]
a=$(run two); [[ "$a" == *doc/loom/knowledge/* && "$a" != *'Docs root:'* ]]
a=$(run three LOOM_DOCS_ROOT=docs); [[ "$a" == *docs/loom/knowledge/* ]]
for value in 'a*b' .GIT; do a=$(run four "LOOM_DOCS_ROOT=$value"); [[ "$a" == *doc/loom/knowledge/* && "$a" != *'Docs root:'* ]]; done
