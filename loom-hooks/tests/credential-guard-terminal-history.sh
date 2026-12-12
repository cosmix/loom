#!/usr/bin/env bash
# credential-guard.sh rule (b): a saved terminal history under a state root is
# closed to the file tools in a loom session, reached directly or through a
# worktree's state-root symlink - and so is a Grep
# or Glob that would walk into the state root: rooted at it, rooted at the
# directory holding it, or filtered by a glob while rooted above it (a glob that
# matches a directory overrides .gitignore). A search of a state-root
# subdirectory, or a plain search of a directory above the state root, still
# runs. A person's own session, which carries no loom identity, is refused
# nothing.
set -euo pipefail
HOOK="$(cd "$(dirname "$0")/.." && pwd)/credential-guard.sh"
FAILED=0

TMPROOT=$(mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX")
trap 'rm -rf "$TMPROOT"' EXIT

# A main repo whose state root holds a transcript, one handoff, and a sibling
# directory sharing the history directory's name prefix. Each worktree reaches its
# state root the way loom lays it out: a symlink to the main repo's.
MAIN="$TMPROOT/main"
WORKTREE="$MAIN/.worktrees/stage-b"
mkdir -p "$MAIN/.loom/work/terminal-history" "$MAIN/.loom/work/handoffs" \
	"$MAIN/.loom/work/memory" "$MAIN/.loom/work/terminal-history-old" "$WORKTREE/.loom"
printf 'stage A transcript\n' >"$MAIN/.loom/work/terminal-history/session-a.terminal"
printf 'handoff\n' >"$MAIN/.loom/work/handoffs/stage-a.md"
printf 'old\n' >"$MAIN/.loom/work/terminal-history-old/x.txt"
mkdir -p "$MAIN/src"
ln -s "$MAIN/.loom/work" "$WORKTREE/.loom/work"
# Links a stage could create inside its worktree to reach the state root, the
# history directory, and the repo root above both.
ln -s "$MAIN/.loom/work" "$WORKTREE/state-link"
ln -s "$MAIN/.loom/work/terminal-history" "$WORKTREE/history-link"
ln -s "$MAIN" "$WORKTREE/root-link"

# A second repo whose state root is itself a symlink to a directory outside it: the
# real directory has no `.loom/work` component, so only the session's
# LOOM_WORK_DIR identifies it.
SYMLINKED="$TMPROOT/symlinked"
SYMLINKED_WORKTREE="$SYMLINKED/.worktrees/stage-b"
EXTERNAL="$TMPROOT/external/state"
mkdir -p "$EXTERNAL/terminal-history" "$EXTERNAL/memory" \
	"$SYMLINKED/.loom" "$SYMLINKED_WORKTREE/.loom"
printf 'symlinked transcript\n' >"$EXTERNAL/terminal-history/session-a.terminal"
ln -s "$EXTERNAL" "$SYMLINKED/.loom/work"
ln -s "$SYMLINKED/.loom/work" "$SYMLINKED_WORKTREE/.loom/work"
for state in "$MAIN/.loom/work" "$EXTERNAL"; do
	mkdir -p "$state/capsules"
	printf '{"sandbox":{"filesystem":{"denyRead":[]}}}\n' >"$state/capsules/session-b.settings.json"
done

# check <name> <expected exit> <project dir> <payload> [VAR=value ...]
# The hook runs with <project dir> as its working directory. The extra
# assignments are the session's loom identity; none means the operator's own
# session. A CLAUDE_PROJECT_DIR among them overrides <project dir> for the hook.
check() {
	local name="$1" expected="$2" project_dir="$3" payload="$4"
	shift 4
	local status=0
	(
		cd "$project_dir"
		env -u LOOM_SESSION_ID -u LOOM_STAGE_ID -u LOOM_WORK_DIR \
			CLAUDE_PROJECT_DIR="$project_dir" "$@" bash "$HOOK" <<<"$payload" >/dev/null 2>&1
	) || status=$?
	if [[ "$status" -eq "$expected" ]]; then
		echo "PASS: $name"
	else
		echo "FAIL: $name - expected exit $expected, got $status"
		FAILED=1
	fi
}

file_payload() {
	printf '{"tool_name":"%s","tool_input":{"file_path":"%s"}}' "$1" "$2"
}

# cwd_field [cwd] - The payload's top-level `cwd` member, or nothing.
cwd_field() {
	if [[ -n "${1:-}" ]]; then
		printf ',"cwd":"%s"' "$1"
	fi
}

search_payload() {
	printf '{"tool_name":"%s","tool_input":{"pattern":"stage","path":"%s"}%s}' "$1" "$2" "$(cwd_field "${3:-}")"
}

# pathless_payload <tool> <pattern> [cwd] - A Grep or Glob with no search root.
pathless_payload() {
	printf '{"tool_name":"%s","tool_input":{"pattern":"%s"}%s}' "$1" "$2" "$(cwd_field "${3:-}")"
}

# A Grep with a glob filter, and a Glob with a pattern and no search root.
grep_glob_payload() {
	printf '{"tool_name":"Grep","tool_input":{"pattern":"x","path":"%s","glob":"%s","output_mode":"content"}}' "$1" "$2"
}

glob_pattern_payload() {
	printf '{"tool_name":"Glob","tool_input":{"pattern":"%s"}%s}' "$1" "$(cwd_field "${2:-}")"
}

glob_pattern_path_payload() {
	printf '{"tool_name":"Glob","tool_input":{"pattern":"%s","path":"%s"}%s}' "$1" "$2" "$(cwd_field "${3:-}")"
}

STAGE=(LOOM_SESSION_ID=session-b LOOM_STAGE_ID=stage-b "LOOM_WORK_DIR=$MAIN/.loom/work")
# LOOM_WORK_DIR as the real directory, and as the symlink that leads to it.
SYMLINKED_REAL=(LOOM_SESSION_ID=session-b LOOM_STAGE_ID=stage-b "LOOM_WORK_DIR=$EXTERNAL")
SYMLINKED_LINK=(LOOM_SESSION_ID=session-b LOOM_STAGE_ID=stage-b "LOOM_WORK_DIR=$SYMLINKED/.loom/work")

check "stage: Read of a transcript by its real path is blocked" \
	2 "$WORKTREE" "$(file_payload Read "$MAIN/.loom/work/terminal-history/session-a.terminal")" "${STAGE[@]}"
check "stage: Read of a transcript through the worktree symlink is blocked" \
	2 "$WORKTREE" "$(file_payload Read "$WORKTREE/.loom/work/terminal-history/session-a.terminal")" "${STAGE[@]}"
check "stage: Read of a transcript through a relative path is blocked" \
	2 "$WORKTREE" "$(file_payload Read ".loom/work/terminal-history/session-a.terminal")" "${STAGE[@]}"
check "stage: Read of a transcript not written yet is blocked" \
	2 "$WORKTREE" "$(file_payload Read "$WORKTREE/.loom/work/terminal-history/session-new.terminal")" "${STAGE[@]}"
check "stage: Grep rooted in the history directory is blocked" \
	2 "$WORKTREE" "$(search_payload Grep "$WORKTREE/.loom/work/terminal-history")" "${STAGE[@]}"
check "stage: Glob rooted in the history directory is blocked" \
	2 "$WORKTREE" "$(search_payload Glob "$MAIN/.loom/work/terminal-history")" "${STAGE[@]}"
check "stage: Edit of a transcript is blocked" \
	2 "$WORKTREE" "$(file_payload Edit "$WORKTREE/.loom/work/terminal-history/session-a.terminal")" "${STAGE[@]}"

check "stage: Grep rooted at the state root is blocked" \
	2 "$WORKTREE" "$(search_payload Grep "$MAIN/.loom/work")" "${STAGE[@]}"
check "stage: Grep rooted at the state root through the worktree symlink is blocked" \
	2 "$WORKTREE" "$(search_payload Grep "$WORKTREE/.loom/work")" "${STAGE[@]}"
check "stage: Grep rooted at the state root through a trailing slash is blocked" \
	2 "$WORKTREE" "$(search_payload Grep "$WORKTREE/.loom/work/")" "${STAGE[@]}"
check "stage: Grep rooted at the state root through a relative path is blocked" \
	2 "$WORKTREE" "$(search_payload Grep ".loom/work")" "${STAGE[@]}"
check "stage: Glob rooted at the state root is blocked" \
	2 "$WORKTREE" "$(search_payload Glob "$MAIN/.loom/work")" "${STAGE[@]}"
check "stage: Glob rooted at the state root through the worktree symlink is blocked" \
	2 "$WORKTREE" "$(search_payload Glob "$WORKTREE/.loom/work")" "${STAGE[@]}"
check "stage: Grep rooted at a state-root subdirectory still runs" \
	0 "$WORKTREE" "$(search_payload Grep "$WORKTREE/.loom/work/memory")" "${STAGE[@]}"
check "stage: Glob rooted at a state-root subdirectory still runs" \
	0 "$WORKTREE" "$(search_payload Glob ".loom/work/memory")" "${STAGE[@]}"
check "stage: a search rooted above the state root still runs" \
	0 "$MAIN" "$(search_payload Grep "$MAIN")" "${STAGE[@]}"
check "stage: a search with no path, rooted at the worktree, still runs" \
	0 "$WORKTREE" '{"tool_name":"Grep","tool_input":{"pattern":"stage"}}' "${STAGE[@]}"
check "stage: Read of a state-root file is untouched by the search rule" \
	0 "$WORKTREE" "$(file_payload Read "$WORKTREE/.loom/work/handoffs/stage-a.md")" "${STAGE[@]}"

# A knowledge stage runs in the main checkout, where `.loom/work` is the real
# directory: the repo root holds the state root, and a glob can reach past the
# .gitignore entry that otherwise hides it.
check "stage: Grep of the repo root with glob * is blocked" \
	2 "$MAIN" "$(grep_glob_payload "$MAIN" '*')" "${STAGE[@]}"
check "stage: Grep of the repo root with glob *.md is blocked" \
	2 "$MAIN" "$(grep_glob_payload "$MAIN" '*.md')" "${STAGE[@]}"
check "stage: Grep of . with glob * is blocked" \
	2 "$MAIN" "$(grep_glob_payload . '*')" "${STAGE[@]}"
check "stage: Grep with no path and a glob, rooted at the project, is blocked" \
	2 "$MAIN" '{"tool_name":"Grep","tool_input":{"pattern":"x","glob":"{.loom,.loom/**}"}}' "${STAGE[@]}"
check "stage: Grep of the directory holding the state root is blocked" \
	2 "$MAIN" "$(search_payload Grep "$MAIN/.loom")" "${STAGE[@]}"
check "stage: Grep of the directory holding the state root, relative, is blocked" \
	2 "$MAIN" "$(search_payload Grep ".loom")" "${STAGE[@]}"
check "stage: Grep of ./.loom is blocked" \
	2 "$MAIN" "$(search_payload Grep "./.loom")" "${STAGE[@]}"
check "stage: Grep of the state root's parent through .. is blocked" \
	2 "$MAIN" "$(search_payload Grep ".loom/work/..")" "${STAGE[@]}"
check "stage: Grep of the worktree's .loom directory is blocked" \
	2 "$WORKTREE" "$(search_payload Grep "$WORKTREE/.loom")" "${STAGE[@]}"
check "stage: Grep of .loom/work/.. in a worktree is blocked" \
	2 "$WORKTREE" "$(search_payload Grep ".loom/work/..")" "${STAGE[@]}"
check "stage: Grep of a symlink to the state root is blocked" \
	2 "$WORKTREE" "$(search_payload Grep "$WORKTREE/state-link")" "${STAGE[@]}"
check "stage: Grep of a symlink to the history directory is blocked" \
	2 "$WORKTREE" "$(search_payload Grep "$WORKTREE/history-link")" "${STAGE[@]}"
check "stage: Read through a symlink to the history directory is blocked" \
	2 "$WORKTREE" "$(file_payload Read "$WORKTREE/history-link/session-a.terminal")" "${STAGE[@]}"
check "stage: Grep of a symlink to the repo root with a glob is blocked" \
	2 "$WORKTREE" "$(grep_glob_payload "$WORKTREE/root-link" '*')" "${STAGE[@]}"
check "stage: Glob with an absolute pattern into the history directory is blocked" \
	2 "$MAIN" "$(glob_pattern_payload "$MAIN/.loom/work/terminal-history/*")" "${STAGE[@]}"
check "stage: Glob with a .. pattern from the repo root is blocked" \
	2 "$MAIN" "$(glob_pattern_path_payload '../*/.loom/work/*' "$MAIN")" "${STAGE[@]}"
check "stage: Grep of the repo root with no glob still runs" \
	0 "$MAIN" "$(search_payload Grep "$MAIN")" "${STAGE[@]}"
check "stage: Grep of . with no glob still runs" \
	0 "$MAIN" "$(search_payload Grep .)" "${STAGE[@]}"
check "stage: Grep of the repo root with an empty glob still runs" \
	0 "$MAIN" "$(grep_glob_payload "$MAIN" '')" "${STAGE[@]}"
check "stage: Grep of a directory beside the state root with glob * still runs" \
	0 "$MAIN" "$(grep_glob_payload "$MAIN/src" '*')" "${STAGE[@]}"
check "stage: Grep of a state-root subdirectory with glob * still runs" \
	0 "$MAIN" "$(grep_glob_payload "$MAIN/.loom/work/memory" '*')" "${STAGE[@]}"
check "stage: Grep of the worktree with glob * still runs" \
	0 "$WORKTREE" "$(grep_glob_payload "$WORKTREE" '*')" "${STAGE[@]}"
check "stage: Grep of a symlink to the repo root with no glob still runs" \
	0 "$WORKTREE" "$(search_payload Grep "$WORKTREE/root-link")" "${STAGE[@]}"
check "stage: Glob with a relative pattern from the repo root still runs" \
	0 "$MAIN" "$(glob_pattern_path_payload '**/*.md' "$MAIN")" "${STAGE[@]}"
check "stage: Glob with an absolute pattern below a directory beside the state root still runs" \
	0 "$MAIN" "$(glob_pattern_path_payload "$MAIN/src/*.rs" "$MAIN/src")" "${STAGE[@]}"

# The payload `cwd` is the search root of a call with no path: a checkout-rooted
# session that ran `cd .loom/work` searches the state root even though the hook
# process, like CLAUDE_PROJECT_DIR, stays at the repo root.
for tool in Grep Glob; do
	check "stage: $tool with no path and cwd at the state root is blocked" \
		2 "$MAIN" "$(pathless_payload "$tool" '*' "$MAIN/.loom/work")" "${STAGE[@]}"
	check "stage: $tool with no path and cwd at the repo root still runs" \
		0 "$MAIN" "$(pathless_payload "$tool" '*' "$MAIN")" "${STAGE[@]}"
	check "stage: $tool with no path and cwd at a state-root subdirectory still runs" \
		0 "$MAIN" "$(pathless_payload "$tool" '*' "$MAIN/.loom/work/memory")" "${STAGE[@]}"
done
check "stage: Grep with a relative path resolves against the payload cwd" \
	2 "$MAIN" "$(search_payload Grep work "$MAIN/.loom")" "${STAGE[@]}"
check "stage: a relative cwd falls back to the hook's directory" \
	0 "$MAIN" "$(pathless_payload Grep '*' .loom/work)" "${STAGE[@]}"

# A relative Glob pattern that names a state-root secret reaches it from a root
# above the state root; a neutral pattern relies on .gitignore pruning `.loom`.
for pattern in '**/*.terminal' '*.token' '*attestation.key' '*.{rs,terminal}' '**/terminal-history/*' \
	'{src,.loom}/**' '*.TOKEN' '*.toke[n]' 'admin.token{x,}'; do
	check "stage: Glob $pattern from the repo root is blocked" \
		2 "$MAIN" "$(glob_pattern_path_payload "$pattern" "$MAIN" "$MAIN")" "${STAGE[@]}"
	check "operator: Glob $pattern from the repo root is allowed" \
		0 "$MAIN" "$(glob_pattern_path_payload "$pattern" "$MAIN" "$MAIN")"
done
for pattern in '**/*.rs' '**/*' '*' '*.{rs,md}' '**/'; do
	check "stage: Glob $pattern from the repo root still runs" \
		0 "$MAIN" "$(glob_pattern_path_payload "$pattern" "$MAIN" "$MAIN")" "${STAGE[@]}"
done
check "stage: Glob with no path and *.token, cwd at the repo root, is blocked" \
	2 "$MAIN" "$(glob_pattern_payload '*.token' "$MAIN")" "${STAGE[@]}"
check "stage: Glob of a brace group past 32 alternatives is blocked" \
	2 "$MAIN" "$(glob_pattern_path_payload "*.{$(printf 'e%d,' $(seq 1 32))e33}" "$MAIN")" "${STAGE[@]}"
check "stage: Glob of a brace group of 32 neutral alternatives still runs" \
	0 "$MAIN" "$(glob_pattern_path_payload "*.{$(printf 'e%d,' $(seq 1 31))e32}" "$MAIN")" "${STAGE[@]}"
check "stage: Glob of two brace groups is blocked" \
	2 "$MAIN" "$(glob_pattern_path_payload '{a,*}.{token,x}' "$MAIN")" "${STAGE[@]}"
check "stage: Grep of the repo root with glob *.token is blocked" \
	2 "$MAIN" "$(grep_glob_payload "$MAIN" '*.token')" "${STAGE[@]}"
check "stage: Glob of ../*.token from a state-root subdirectory is blocked" \
	2 "$MAIN" "$(glob_pattern_path_payload '../*.token' "$MAIN/.loom/work/memory")" "${STAGE[@]}"
check "stage: Glob of ../memory/*.md from a state-root subdirectory is blocked" \
	2 "$MAIN" "$(glob_pattern_path_payload '../memory/*.md' "$MAIN/.loom/work/memory")" "${STAGE[@]}"
check "stage: Glob of *.md from a state-root subdirectory still runs" \
	0 "$MAIN" "$(glob_pattern_path_payload '*.md' "$MAIN/.loom/work/memory")" "${STAGE[@]}"
# An absolute or ".." pattern escapes a search root beside the state root.
check "stage: Glob of ../.loom/work/*.token from a directory beside the state root is blocked" \
	2 "$MAIN" "$(glob_pattern_path_payload '../.loom/work/*.token' "$MAIN/src")" "${STAGE[@]}"
check "stage: Glob of an absolute pattern into the state root from beside it is blocked" \
	2 "$MAIN" "$(glob_pattern_path_payload "$MAIN/.loom/work/*" "$MAIN/src")" "${STAGE[@]}"
check "stage: Glob of an absolute pattern naming a token file from beside it is blocked" \
	2 "$MAIN" "$(glob_pattern_path_payload "$MAIN/.loom/work/admin.token" "$MAIN/src")" "${STAGE[@]}"
# Bash 3.2 brace-expands a literal group inside "$(...)", so the pattern is a variable.
brace_pattern="$MAIN/{src,.loom}/work/*"
check "stage: Glob of an absolute brace pattern above the state root from beside it is blocked" \
	2 "$MAIN" "$(glob_pattern_path_payload "$brace_pattern" "$MAIN/src")" "${STAGE[@]}"
check "stage: Glob of an absolute pattern into a state-root subdirectory from beside it still runs" \
	0 "$MAIN" "$(glob_pattern_path_payload "$MAIN/.loom/work/handoffs/*.md" "$MAIN/src")" "${STAGE[@]}"
check "stage: Glob of ../src/*.rs from a directory beside the state root still runs" \
	0 "$MAIN" "$(glob_pattern_path_payload '../src/*.rs' "$MAIN/src")" "${STAGE[@]}"

# Every brace alternative is judged whole, so a `/` inside the group hides
# nothing; names are matched without case; an extglob form is not parsed and so
# counts as reaching a secret, as does a trailing slash's last component.
for pattern in '**/{x,*/*.terminal}' '**/{x/*.token,y}' '{**/*.terminal,x}' '{x,{y,*.token}}' \
	'*.token/' '{x,*.terminal/}' '.LOOM/**' '.LOOM/WORK/TERMINAL-HISTORY/*' '{x,.Loom/**}' \
	'\\.loom/**' '@(.loom)/**' '*.+(token)' '!(a.rs)' 'admin.*(token)' '?(x).token'; do
	check "stage: Glob $pattern from the repo root is blocked" \
		2 "$MAIN" "$(glob_pattern_path_payload "$pattern" "$MAIN" "$MAIN")" "${STAGE[@]}"
done
for pattern in 'src/{a,b}/*.rs' '{src/*.rs,docs/*.md}' 'src/app/(auth)/*.rs'; do
	check "stage: Glob $pattern from the repo root still runs" \
		0 "$MAIN" "$(glob_pattern_path_payload "$pattern" "$MAIN" "$MAIN")" "${STAGE[@]}"
done
# A ".." pattern is joined onto the root both as spelled and as resolved: the two
# differ when the root is a symlink.
# Both far enough from the checkout that the other reading stays clear of it.
mkdir -p "$TMPROOT/elsewhere/deep/outside"
ln -s "$TMPROOT/elsewhere/deep/outside" "$MAIN/link"
ln -s "$MAIN/src" "$TMPROOT/elsewhere/deep/src-link"
check "stage: Glob of a .. pattern from a symlink leaving the checkout, lexical reading, is blocked" \
	2 "$MAIN" "$(glob_pattern_path_payload '../.lo?m/work/terminal-history/*' "$MAIN/link")" "${STAGE[@]}"
check "stage: Glob of a .. pattern from a symlink into the checkout, physical reading, is blocked" \
	2 "$MAIN" "$(glob_pattern_path_payload '../.lo?m/work/*' "$TMPROOT/elsewhere/deep/src-link")" "${STAGE[@]}"
for pattern in '{..,x}/.lo?m/work/*' '{../.lo?m/work/*,x}' "$MAIN/@(.loom)/work/*"; do
	check "stage: Glob of $pattern from beside the state root is blocked" \
		2 "$MAIN" "$(glob_pattern_path_payload "$pattern" "$MAIN/src")" "${STAGE[@]}"
done

# CLAUDE_PROJECT_DIR is never the root of a search with no path.
for tool in Grep Glob; do
	check "stage: $tool with no path or cwd ignores a CLAUDE_PROJECT_DIR at the state root" \
		0 "$MAIN" "$(pathless_payload "$tool" '*')" "${STAGE[@]}" "CLAUDE_PROJECT_DIR=$MAIN/.loom/work"
done

check "symlinked state root: Read of a transcript is blocked" \
	2 "$SYMLINKED_WORKTREE" "$(file_payload Read "$SYMLINKED_WORKTREE/.loom/work/terminal-history/session-a.terminal")" \
	"${SYMLINKED_REAL[@]}"
check "symlinked state root: Grep rooted in the history directory is blocked" \
	2 "$SYMLINKED_WORKTREE" "$(search_payload Grep "$SYMLINKED_WORKTREE/.loom/work/terminal-history")" \
	"${SYMLINKED_LINK[@]}"
check "symlinked state root: Grep rooted at the state root, by its real path, is blocked" \
	2 "$SYMLINKED_WORKTREE" "$(search_payload Grep "$EXTERNAL")" "${SYMLINKED_REAL[@]}"
check "symlinked state root: Grep rooted at the state root through the worktree is blocked" \
	2 "$SYMLINKED_WORKTREE" "$(search_payload Grep "$SYMLINKED_WORKTREE/.loom/work")" "${SYMLINKED_REAL[@]}"
check "symlinked state root: Glob rooted at the state root, LOOM_WORK_DIR a symlink, is blocked" \
	2 "$SYMLINKED_WORKTREE" "$(search_payload Glob "$SYMLINKED_WORKTREE/.loom/work")" "${SYMLINKED_LINK[@]}"
check "symlinked state root: Grep rooted at a subdirectory still runs" \
	0 "$SYMLINKED_WORKTREE" "$(search_payload Grep "$SYMLINKED_WORKTREE/.loom/work/memory")" "${SYMLINKED_REAL[@]}"
check "symlinked state root: a search rooted above it still runs" \
	0 "$SYMLINKED" "$(search_payload Grep "$SYMLINKED")" "${SYMLINKED_REAL[@]}"

check "symlinked state root: Grep of the directory holding the real state root is blocked" \
	2 "$SYMLINKED" "$(search_payload Grep "$TMPROOT/external")" "${SYMLINKED_REAL[@]}"
check "symlinked state root: Grep of the worktree's .loom directory is blocked" \
	2 "$SYMLINKED_WORKTREE" "$(search_payload Grep "$SYMLINKED_WORKTREE/.loom")" "${SYMLINKED_REAL[@]}"
check "symlinked state root: Grep with a glob, rooted above the real state root, is blocked" \
	2 "$SYMLINKED" "$(grep_glob_payload "$TMPROOT" '*')" "${SYMLINKED_REAL[@]}"
check "symlinked state root: Grep of the repo with a glob still runs" \
	0 "$SYMLINKED" "$(grep_glob_payload "$SYMLINKED" '*')" "${SYMLINKED_REAL[@]}"

check "stage: another state-root file is untouched" \
	0 "$WORKTREE" "$(file_payload Read "$WORKTREE/.loom/work/handoffs/stage-a.md")" "${STAGE[@]}"
check "stage: a sibling sharing the directory's name prefix is untouched" \
	0 "$WORKTREE" "$(file_payload Read "$WORKTREE/.loom/work/terminal-history-old/x.txt")" "${STAGE[@]}"
check "stage: a search rooted above the directory still runs" \
	0 "$WORKTREE" "$(search_payload Grep "$WORKTREE/.loom/work/handoffs")" "${STAGE[@]}"
check "stage: a non-file tool with the same payload is untouched" \
	0 "$WORKTREE" "$(file_payload Bash "$MAIN/.loom/work/terminal-history/session-a.terminal")" "${STAGE[@]}"

check "operator: Read of a transcript by its real path is allowed" \
	0 "$MAIN" "$(file_payload Read "$MAIN/.loom/work/terminal-history/session-a.terminal")"
check "operator: Read of a transcript through the worktree symlink is allowed" \
	0 "$WORKTREE" "$(file_payload Read "$WORKTREE/.loom/work/terminal-history/session-a.terminal")"
check "operator: Grep rooted in the history directory is allowed" \
	0 "$MAIN" "$(search_payload Grep "$MAIN/.loom/work/terminal-history")"
check "operator: Grep rooted at the state root is allowed" \
	0 "$MAIN" "$(search_payload Grep "$MAIN/.loom/work")"
check "operator: Glob rooted at the state root through the worktree symlink is allowed" \
	0 "$WORKTREE" "$(search_payload Glob "$WORKTREE/.loom/work")"
check "operator: Grep rooted at a symlinked state root is allowed" \
	0 "$SYMLINKED_WORKTREE" "$(search_payload Grep "$SYMLINKED_WORKTREE/.loom/work")"
check "operator: Grep of the repo root with glob * is allowed" \
	0 "$MAIN" "$(grep_glob_payload "$MAIN" '*')"
check "operator: Grep of the directory holding the state root is allowed" \
	0 "$MAIN" "$(search_payload Grep "$MAIN/.loom")"
check "operator: Glob with an absolute pattern into the history directory is allowed" \
	0 "$MAIN" "$(glob_pattern_payload "$MAIN/.loom/work/terminal-history/*")"
check "operator: Grep of a symlink to the state root is allowed" \
	0 "$WORKTREE" "$(search_payload Grep "$WORKTREE/state-link")"
check "operator: Grep of a symlink to the history directory is allowed" \
	0 "$WORKTREE" "$(search_payload Grep "$WORKTREE/history-link")"
check "operator: Grep of the real state root of a symlinked layout with a glob is allowed" \
	0 "$SYMLINKED" "$(grep_glob_payload "$TMPROOT" '*')"
check "a stale stage id alone does not make a loom session" \
	0 "$MAIN" "$(file_payload Read "$MAIN/.loom/work/terminal-history/session-a.terminal")" \
	LOOM_STAGE_ID=stage-b

exit "$FAILED"
