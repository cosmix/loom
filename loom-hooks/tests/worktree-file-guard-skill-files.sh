#!/usr/bin/env bash
# worktree-file-guard-skill-files.sh - from a stage worktree, Read, Glob and Grep
# may open any plain file under an installed skill's directory
# (~/.claude/skills/<name>/ and ~/.claude/loom-skill-catalog/<name>/). Everything
# around it stays blocked: any write, a directory, a symlink leaf, a file below a
# symlinked directory, a `..` escape, a hard link, a foreign owner, a sibling
# root, another HOME, a file directly in a root and a run without HOME.
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
HOOK="$(cd "$SCRIPT_DIR/.." && pwd)/worktree-file-guard.sh"

# Fixtures must not read as harness temp output (_fixture_base.sh).
source "$SCRIPT_DIR/_fixture_base.sh"
TMP=$(mktemp -d "$(fixture_base)/loom-skill-files.XXXXXX")
TMP=$(cd "$TMP" && pwd -P)
BSD_DIR=""
cleanup() {
	rm -rf "$TMP" ${BSD_DIR:+"$BSD_DIR"}
}
trap cleanup EXIT
PATH_PREFIX="$PATH"
if [[ "${LOOM_HOOK_TEST_BSD:-}" == "1" ]]; then
	source "$SCRIPT_DIR/_bsd_path.sh"
	BSD_DIR=$(bsd_shim_dir)
	PATH_PREFIX="$BSD_DIR:$PATH"
fi

fail() {
	echo "FAIL: $*" >&2
	exit 1
}

WORKTREE="$TMP/repo/.worktrees/build-api"
OUTSIDE="$TMP/outside"
HOME_DIR="$TMP/home"
SKILLS="$HOME_DIR/.claude/skills"
CATALOG="$HOME_DIR/.claude/loom-skill-catalog"
DEMO="$SKILLS/demo"
mkdir -p "$WORKTREE" "$TMP/work" "$OUTSIDE" "$DEMO/references/deep" "$DEMO/scripts" \
	"$SKILLS/a/b" "$CATALOG/bar/references" "$HOME_DIR/.claude/sibling/foo" \
	"$TMP/other/.claude/skills/foo"
for f in "$DEMO/SKILL.md" "$DEMO/references/x.md" "$DEMO/references/deep/y.md" \
	"$DEMO/scripts/run.sh" "$SKILLS/a/b/SKILL.md" "$SKILLS/SKILL.md" \
	"$CATALOG/bar/SKILL.md" "$CATALOG/bar/references/z.md" "$CATALOG/SKILL.md" \
	"$HOME_DIR/.claude/sibling/foo/x.md" "$HOME_DIR/.claude/outside.md" \
	"$TMP/other/.claude/skills/foo/x.md" "$OUTSIDE/secret.md"; do
	printf 'x\n' >"$f"
done
ln "$OUTSIDE/secret.md" "$DEMO/references/hard.md"
ln -s "$OUTSIDE/secret.md" "$DEMO/references/leak.md"
ln -s "$OUTSIDE" "$DEMO/linked"

RUN_ENV=(HOME="$HOME_DIR")
# run_hook <tool> <path> - one guard call from inside the worktree.
run_hook() {
	local tool=$1 path=$2 field=file_path payload
	case "$tool" in Glob | Grep) field=path ;; esac
	payload=$(jq -nc --arg t "$tool" --arg f "$field" --arg p "$path" \
		'{tool_name: $t, session_id: "s-1",
		  tool_input: {($f): $p, pattern: "*", content: "x", old_string: "x", new_string: "y"}}')
	set +e
	OUTPUT=$(cd "$WORKTREE" && printf '%s' "$payload" |
		env -i PATH="${SHIM_PATH:-}$PATH_PREFIX" ${RUN_ENV[@]+"${RUN_ENV[@]}"} bash "$HOOK" 2>&1)
	RC=$?
	set -e
}

expect_allowed() {
	run_hook "$@"
	[[ "$RC" == 0 ]] || fail "$1 $2 was blocked: $OUTPUT"
}

# expect_blocked <rule> <tool> <path> - exit 2, with the rule tag on the first
# non-empty stderr line.
expect_blocked() {
	local rule=$1 first
	shift
	run_hook "$@"
	first=$(grep -m1 -v '^[[:space:]]*$' <<<"$OUTPUT" || true)
	[[ "$RC" == 2 ]] || fail "$1 $2 was not blocked (rc $RC): $OUTPUT"
	[[ "$first" == "[worktree-file-guard/$rule]"* ]] || fail "$1 $2: first line lacks [$rule]: $OUTPUT"
}

# 1. Plain files under a skill, in both roots, for the three reading tools.
for path in "$DEMO/SKILL.md" "$DEMO/references/x.md" "$DEMO/references/deep/y.md" \
	"$DEMO/scripts/run.sh" "$CATALOG/bar/SKILL.md" "$CATALOG/bar/references/z.md" \
	"$SKILLS/a/b/SKILL.md"; do
	expect_allowed Read "$path"
	expect_allowed Grep "$path"
	expect_allowed Glob "$path"
done
expect_allowed Read "~/.claude/skills/demo/references/x.md"
# A `.` component is judged by the canonical file it names.
expect_allowed Read "$DEMO/./references/x.md"

# 2. Everything around them stays blocked.
for tool in Write Edit MultiEdit; do
	expect_blocked outside-worktree "$tool" "$DEMO/references/x.md"
done
expect_blocked outside-worktree Read "$DEMO/references"
expect_blocked outside-worktree Glob "$DEMO/references"
expect_blocked outside-worktree Grep "$DEMO"
expect_blocked outside-worktree Grep "$SKILLS"
expect_blocked symlink-leaf Read "$DEMO/references/leak.md"
expect_blocked outside-worktree Read "$DEMO/linked/secret.md"
expect_blocked parent-component Read "$DEMO/references/../../../outside.md"
expect_blocked outside-worktree Read "$DEMO/references/hard.md"
expect_blocked outside-worktree Read "$HOME_DIR/.claude/sibling/foo/x.md"
expect_blocked outside-worktree Read "$TMP/other/.claude/skills/foo/x.md"
expect_blocked outside-worktree Read "$SKILLS/SKILL.md"
expect_blocked outside-worktree Read "$CATALOG/SKILL.md"

# 3. A component owned by another uid: a stat stub in $TMP/shim-<name> reports a
# foreign owner for paths named <name> alone (the root, a directory, the file).
REAL_STAT=$(PATH="$PATH_PREFIX" command -v stat)
for name in skills references x.md; do
	mkdir -p "$TMP/shim-$name"
	printf '#!/usr/bin/env bash\nfor a in "$@"; do case "$a" in */%s) echo 424242; exit 0 ;; esac; done\nexec %q "$@"\n' \
		"$name" "$REAL_STAT" >"$TMP/shim-$name/stat"
	chmod +x "$TMP/shim-$name/stat"
	SHIM_PATH="$TMP/shim-$name:" expect_blocked outside-worktree Read "$DEMO/references/x.md"
done

# A skills root that leads into shared orchestration state does not exempt it:
# the capability tokens stay unreadable.
SHARED="$TMP/repo/.loom/work"
mkdir -p "$SHARED" "$WORKTREE/.loom" "$TMP/linked-home/.claude"
printf 'x\n' >"$SHARED/admin.token"
printf 'x\n' >"$SHARED/user.token"
ln -s "$SHARED" "$WORKTREE/.loom/work"
ln -s "$TMP/repo/.loom" "$TMP/linked-home/.claude/skills"
RUN_ENV=(HOME="$TMP/linked-home")
for token in admin.token user.token; do
	expect_blocked capability-token Read "$SHARED/$token"
	expect_blocked capability-token Read "$TMP/linked-home/.claude/skills/work/$token"
done

# 4. Without HOME there is no skill root.
RUN_ENV=()
expect_blocked outside-worktree Read "$DEMO/references/x.md"

# 5. A block is recorded in the stage block ledger.
LEDGER="$TMP/work/heartbeat/s.blocks.jsonl"
RUN_ENV=(HOME="$HOME_DIR" LOOM_WORK_DIR="$TMP/work" LOOM_STAGE_ID=s LOOM_SESSION_ID=x)
expect_blocked outside-worktree Write "$DEMO/scripts/run.sh"
jq -e -s 'length == 1 and .[0].rule == "outside-worktree" and .[0].tool == "Write"
	and .[0].guard == "worktree-file-guard"' "$LEDGER" >/dev/null || fail "ledger content: $(cat "$LEDGER")"

echo "PASS"
