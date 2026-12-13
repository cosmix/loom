#!/usr/bin/env bash
# check-hook-syntax.sh - parse shell and Python hooks, install.sh and dev-install.sh.
#
# Bash parses scripts incrementally. A hook can exit successfully before Bash
# reaches a syntax error in a later command. Run `bash -n` on the whole file to
# check every code path.

set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
# loom-hooks/ and scripts/ both carry hand-written shell; a syntax error in either
# one is the same failure mode this script exists to catch. The git hooks
# directory (loom/.githooks) is scanned separately below for its executable
# files, since git only runs executable hooks and they carry no extension. The
# extensionless test tool shims (loom-hooks/tests/bsd-shims) are scanned the same way.

if [ ! -d "$repo_root/loom-hooks" ]; then
	printf 'check-hook-syntax: required hook directory is missing: %s\n' "$repo_root/loom-hooks" >&2
	exit 1
fi

script_dirs=("$repo_root/loom-hooks" "$repo_root/scripts")

failed=0
checked=0
missing=0

while IFS= read -r script; do
	# loom-hooks/skill-trigger.sh is Python with a .sh extension; bash -n on it is a
	# false positive. Select on the shebang, never on the extension.
	if head -n 1 "$script" | grep -q 'python'; then
		continue
	fi

	checked=$((checked + 1))
	if ! diagnostic=$(bash -n "$script" 2>&1); then
		printf 'SYNTAX ERROR: %s\n' "${script#"$repo_root"/}" >&2
		printf '%s\n' "$diagnostic" | sed 's/^/    /' >&2
		failed=$((failed + 1))
	fi
done < <({
	find "${script_dirs[@]}" -type f -name '*.sh'
	find "$repo_root/loom-hooks/tests/bsd-shims" -type f || true
	find "$repo_root/loom/.githooks" -type f -perm -u+x || true
	printf '%s\n' "$repo_root/install.sh" "$repo_root/dev-install.sh"
} 2>/dev/null | sort)

if ! command -v python3 >/dev/null; then
	printf 'check-hook-syntax: python3 is required to parse the Python hooks\n' >&2
	exit 1
fi

py_files=$(find "$repo_root/loom-hooks" -type f \( -name '*.py' -o -name '*.sh' \) | sort)
while IFS= read -r file; do
	[ -n "$file" ] || continue
	if [[ "$file" != *.py ]] && ! head -n 1 "$file" | grep -q 'python'; then
		continue
	fi

	checked=$((checked + 1))
	if ! diagnostic=$(python3 -c 'import ast, sys; ast.parse(open(sys.argv[1], "rb").read(), sys.argv[1])' "$file" 2>&1); then
		printf 'SYNTAX ERROR: %s\n' "${file#"$repo_root"/}" >&2
		printf '%s\n' "$diagnostic" | sed 's/^/    /' >&2
		failed=$((failed + 1))
	fi
done <<<"$py_files"

# A run_test line naming a deleted script would fail only when the suite runs.
tests_dir="$repo_root/loom-hooks/tests"
registered=""
if [ -f "$tests_dir/run-all.sh" ]; then
	registered=$(sed -n 's|^run_test .*"\$SCRIPT_DIR/\([^"]*\)"$|\1|p' "$tests_dir/run-all.sh")
fi
while IFS= read -r name; do
	[ -n "$name" ] || continue
	if [ ! -f "$tests_dir/$name" ]; then
		printf 'MISSING TEST: run-all.sh names %s\n' "$name" >&2
		missing=$((missing + 1))
	fi
done <<<"$registered"

if [ "$missing" -ne 0 ]; then
	printf '\ncheck-hook-syntax: %d registered tests are missing\n' "$missing" >&2
	exit 1
fi

if [ "$failed" -ne 0 ]; then
	printf '\ncheck-hook-syntax: %d of %d scripts failed to parse\n' "$failed" "$checked" >&2
	exit 1
fi

printf 'check-hook-syntax: %d scripts parse cleanly\n' "$checked"
