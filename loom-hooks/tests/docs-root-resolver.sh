#!/usr/bin/env bash
# Regression coverage for the docs root resolver in _bounded.sh: the name
# safety gate, the walk up to the git root, a symlinked docs/loom that must not
# count as the tree, a relative path with no repository, and an unsafe
# LOOM_DOCS_ROOT that must be ignored.
set -euo pipefail
for v in ${!LOOM_@}; do unset "$v"; done
LIB="$(cd "$(dirname "$0")/.." && pwd)/_bounded.sh"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-docs-resolver.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
source "$LIB"

fail() {
	printf 'FAIL: %s\n' "$1"
	exit 1
}

# expect_safe <label> <value> - _loom_docs_root_safe must accept the value.
expect_safe() {
	if ! _loom_docs_root_safe "$2"; then fail "$1: '$2' was rejected"; fi
}

# expect_unsafe <label> <value> - _loom_docs_root_safe must reject the value.
expect_unsafe() {
	if _loom_docs_root_safe "$2"; then fail "$1: '$2' was accepted"; fi
}

# expect_root <label> <expected> <actual> - compare resolver output.
expect_root() {
	if [[ "$3" != "$2" ]]; then fail "$1: expected '$2', got '$3'"; fi
}

# make_repo <dir> - create a directory and turn it into a git repository.
make_repo() {
	mkdir -p "$1" && (cd "$1" && git init -q)
}

check_rejected_names() {
	local v
	for v in doc. a..b x.. doc.. ... .GIT a*b -x . .. plans Product LOOM loom product ''; do
		expect_unsafe "name rule rejects" "$v"
	done
}

check_non_ascii_name() {
	expect_unsafe "name rule rejects non-ASCII (default shell options)" 'docé'
	(
		shopt -u globasciiranges 2>/dev/null || true
		expect_unsafe "name rule rejects non-ASCII (globasciiranges off)" 'docé'
	)
}

check_accepted_names() {
	local v
	for v in docs my.docs _d .hidden; do
		expect_safe "name rule accepts" "$v"
	done
}

check_symlinked_docs_loom() {
	local repo="$TMP/symlinked/repo" target="$TMP/symlinked/elsewhere"
	make_repo "$repo"
	mkdir -p "$repo/docs" "$target/knowledge"
	printf '# Index\n' >"$target/knowledge/INDEX.md"
	ln -s "$target" "$repo/docs/loom"
	expect_root "symlinked docs/loom does not count as the tree" doc "$(_loom_docs_root "$repo")"
}

check_docs_tree_walk() {
	local repo="$TMP/docs-tree/repo"
	make_repo "$repo"
	mkdir -p "$repo/docs/loom/knowledge" "$repo/doc" "$repo/sub dir"
	printf '# Index\n' >"$repo/docs/loom/knowledge/INDEX.md"
	expect_root "repo root resolves the docs tree" docs "$(_loom_docs_root "$repo")"
	expect_root "subdirectory with a space walks up to the docs tree" docs "$(_loom_docs_root "$repo/sub dir")"
}

check_two_trees_fall_back_to_doc() {
	local repo="$TMP/two-trees/repo"
	make_repo "$repo"
	mkdir -p "$repo/doc/loom/knowledge" "$repo/docs/loom/knowledge"
	printf '# Index\n' | tee "$repo/doc/loom/knowledge/INDEX.md" >"$repo/docs/loom/knowledge/INDEX.md"
	expect_root "two loom trees resolve to doc" doc "$(_loom_docs_root "$repo")"
}

# An empty tree is one loom created ahead of a denied session, not a docs root.
check_empty_tree_is_ignored() {
	local repo="$TMP/empty-tree/repo"
	make_repo "$repo"
	mkdir -p "$repo/doc/loom/knowledge" "$repo/docs/loom/knowledge"
	printf 'x\n' >"$repo/docs/loom/knowledge/.hidden"
	expect_root "an empty doc tree beside a filled docs tree" docs "$(_loom_docs_root "$repo")"
	expect_root "the same from a subdirectory" docs "$(_loom_docs_root "$repo/doc")"
}

check_relative_path_without_repo() {
	local rc=0 out
	out=$(cd "$TMP" && loom_run_bounded 5 bash -c 'source "$1"; _loom_docs_root nosuch' _ "$LIB") || rc=$?
	if [[ $rc -ne 0 ]]; then fail "relative path with no repository exited $rc (hang or error)"; fi
	expect_root "relative path with no repository falls back to doc" doc "$out"
}

check_unsafe_override_ignored() {
	local repo="$TMP/override/repo"
	make_repo "$repo"
	mkdir -p "$repo/docs/loom/knowledge" "$repo/doc"
	printf '# Index\n' >"$repo/docs/loom/knowledge/INDEX.md"
	expect_root "unsafe LOOM_DOCS_ROOT=doc. is ignored" docs "$(LOOM_DOCS_ROOT='doc.' _loom_docs_root "$repo")"
}

check_valid_override_wins_over_scan() {
	local repo="$TMP/override-wins/repo"
	make_repo "$repo"
	mkdir -p "$repo/doc"
	expect_root "valid LOOM_DOCS_ROOT=docs beats a plain doc/ directory" docs "$(LOOM_DOCS_ROOT=docs _loom_docs_root "$repo")"
}

check_rejected_names
check_non_ascii_name
check_accepted_names
check_symlinked_docs_loom
check_docs_tree_walk
check_two_trees_fall_back_to_doc
check_empty_tree_is_ignored
check_relative_path_without_repo
check_unsafe_override_ignored
check_valid_override_wins_over_scan
