#!/usr/bin/env bash
# credential-guard.sh - PreToolUse guard keeping the native file tools out of
# credential files.
#
# This is the replacement for the `Read(...)` permission deny rules loom used
# to write into settings. Claude Code's Bash path validator (verified against
# 2.1.259) refuses `rg`, `grep`, `egrep`, `fgrep`, `diff`, `git`, `cp` and `mv`
# with a bypass-immune operator prompt whenever ANY settings file carries ANY
# `permissions.deny` entry beginning with `Read(`, if the command names a
# relative path in a compound command containing `cd`. Loom emitted seven such
# rules, so every stage session paid that prompt; the rules are gone.
#
# What is NOT gone is the boundary they described. `sandbox.filesystem.denyRead`
# stays exactly as it is - it is an OS-level sandbox list, not a permission
# rule, it does not trigger the Bash path check, and it keeps Bash out of the
# credentials. It binds Bash and nothing else, though: the native file tools
# (Read, Glob, Grep, Edit, MultiEdit, Write, NotebookEdit) never touch the
# sandbox. This hook applies the same boundary to them, so the two layers
# together cover what the `Read(...)` denies used to cover alone.
#
# Three rules, in order:
#   (a) hardcoded: capability tokens and `completion-attestation.key` directly
#       under a state root
#       (`.loom/work`). Hardcoded so a missing, renamed or
#       hand-edited settings file can never let an orchestrator secret through.
#   (b) hardcoded, confined sessions only (a loom session, or an operator
#       session whose LOOM_OPERATOR_CAPSULE names its capsule): the saved
#       terminal histories under a state root's `terminal-history/`, and a Grep or Glob that would walk into
#       the state root: rooted at it or at the directory holding it, or carrying
#       a glob filter while rooted above it. Every capsule denies the
#       directory to Bash through `denyRead`; this rule is what keeps the file
#       tools out of it, so one stage cannot read what another showed. The
#       operator's own claude is not refused, so a person can still read a
#       transcript to diagnose a stage.
#   (c) the project's own `sandbox.filesystem.denyRead` list, applied to the
#       file tools. A confined session reads its capsule and is blocked when
#       that is missing or unparsable, or LOOM_OPERATOR_CAPSULE is set empty; otherwise the checkout's settings file is
#       read, and a missing or unparsable one contributes nothing here.
#
# A relative path, and a Grep or Glob with no path, resolve against the
# payload's `cwd`, the directory the tool itself uses: the persistent cwd of a
# checkout-rooted session moves with a Bash `cd`, so the project directory is
# not the search root. Without an absolute `cwd` the hook's own directory is.
#
# Input: JSON from stdin (Claude Code passes tool info via stdin)
# Exit codes: 0 = allow, 2 = block (including jq not installed - fail closed)

set -euo pipefail
source "$(dirname "$0")/_common.sh"
loom_require_jq "credential-guard.sh"

source "$(dirname "${BASH_SOURCE[0]}")/_bounded.sh"
loom_read_payload_or_block 5 credential-guard.sh

TOOL_NAME=$(printf '%s' "$INPUT_JSON" | jq -r '.tool_name // empty' 2>/dev/null || true)

case "$TOOL_NAME" in
Read | Glob | Grep | Edit | MultiEdit | Write | NotebookEdit) ;;
*) exit 0 ;;
esac

PROJECT_DIR="${CLAUDE_PROJECT_DIR:-$PWD}"

PAYLOAD_CWD=$(printf '%s' "$INPUT_JSON" | jq -r '.cwd // empty' 2>/dev/null || true)
case "$PAYLOAD_CWD" in
/*) SEARCH_BASE="$PAYLOAD_CWD" ;;
*) SEARCH_BASE="$PWD" ;;
esac

# --- Canonicalization --------------------------------------------------------
#
# Copied from worktree-file-guard.sh rather than factored into _common.sh: the
# two are the only callers, they differ in leaf handling (that guard REFUSES a
# symlink leaf, this one must FOLLOW it), and a helper with one other caller
# earns nothing. Resolve the deepest existing ancestor and re-append the
# missing remainder, so a worktree's `.loom/work/admin.token` resolves THROUGH the state-root symlink to the main
# repo's real file - which is the whole point of rule (a).

# split_path <path> - What `dirname` and `basename` would print, left in
# PATH_PARENT and PATH_LEAF without forking: the walk up a missing path runs
# once per component for every denyRead reading.
PATH_PARENT=""
PATH_LEAF=""
split_path() {
	local path="$1"
	while [[ "$path" == ?*/ ]]; do path="${path%/}"; done
	case "$path" in
	*/*)
		PATH_LEAF="${path##*/}"
		PATH_PARENT="${path%/*}"
		while [[ "$PATH_PARENT" == ?*/ ]]; do PATH_PARENT="${PATH_PARENT%/}"; done
		PATH_PARENT="${PATH_PARENT:-/}"
		;;
	*)
		PATH_LEAF="$path"
		PATH_PARENT="."
		;;
	esac
}

canonical_existing() {
	local path="$1"
	if command -v realpath &>/dev/null; then
		realpath "$path" 2>/dev/null
		return
	fi
	if command -v readlink &>/dev/null; then
		local resolved
		resolved=$(readlink -f "$path" 2>/dev/null || true)
		if [[ -n "$resolved" ]]; then
			printf '%s' "$resolved"
			return 0
		fi
	fi

	if [[ -d "$path" ]]; then
		(cd "$path" 2>/dev/null && pwd -P)
	else
		local parent
		split_path "$path"
		parent=$(cd "$PATH_PARENT" 2>/dev/null && pwd -P) || return 1
		printf '%s/%s' "$parent" "$PATH_LEAF"
	fi
}

# Resolve an existing target completely. For a not-yet-created Write target,
# resolve the nearest existing ancestor and retain only plain child components.
canonical_target() {
	local path="$1"
	if [[ -e "$path" || -L "$path" ]]; then
		canonical_existing "$path"
		return
	fi

	local ancestor="$path"
	local suffix=""
	local parent leaf
	while [[ ! -e "$ancestor" && ! -L "$ancestor" ]]; do
		split_path "$ancestor"
		parent="$PATH_PARENT"
		leaf="$PATH_LEAF"
		[[ "$leaf" != "." && "$leaf" != ".." && -n "$leaf" ]] || return 1
		if [[ -n "$suffix" ]]; then
			suffix="$leaf/$suffix"
		else
			suffix="$leaf"
		fi
		[[ "$parent" != "$ancestor" ]] || return 1
		ancestor="$parent"
	done

	local resolved
	resolved=$(canonical_existing "$ancestor") || return 1
	if [[ -n "$suffix" ]]; then
		printf '%s/%s' "$resolved" "$suffix"
	else
		printf '%s' "$resolved"
	fi
}

# normalize_lexical <absolute-path> - Collapse `.` and `..` components the way
# Node's path.resolve does, matching how Claude Code's Write tool has already
# normalized the path by the time it opens the file. Without this, a target
# with a `..` after a component that does not yet exist (e.g.
# `~/.ssh/missing/../authorized_keys`) makes canonical_target below give up
# entirely - TARGET comes back empty and the "unresolvable is allowed" case a
# few lines down waves it through, even though the tool itself resolves the
# same string to `~/.ssh/authorized_keys`. Prints the normalized path on
# success; a `..` with no component left to pop climbs above the filesystem
# root and returns 1 instead, for the caller to block outright.
normalize_lexical() {
	local path="$1"
	local -a parts=() raw_components
	local component

	IFS='/' read -ra raw_components <<<"$path"
	for component in "${raw_components[@]}"; do
		case "$component" in
		"" | ".") continue ;;
		"..")
			[[ ${#parts[@]} -gt 0 ]] || return 1
			parts=("${parts[@]:0:$((${#parts[@]} - 1))}")
			;;
		*)
			parts+=("$component")
			;;
		esac
	done

	local result="/" part
	# Guarded: bash 3.2 treats an empty array's expansion as unbound under set -u.
	for part in ${parts[@]+"${parts[@]}"}; do
		result="$result$part/"
	done
	[[ "$result" == "/" ]] || result="${result%/}"
	printf '%s' "$result"
}

# split_pattern <absolute-pattern> - Split at the FIRST path component holding a
# glob metacharacter, leaving the wildcard-free head in SPLIT_PREFIX and the
# rest in SPLIT_REMAINDER (empty when the pattern has no wildcard at all). Only
# the head can be canonicalized; the remainder has to stay a pattern.
SPLIT_PREFIX=""
SPLIT_REMAINDER=""
split_pattern() {
	local pattern="$1"
	local prefix="" rest="$pattern" component
	SPLIT_PREFIX=""
	SPLIT_REMAINDER=""

	if [[ "$pattern" == /* ]]; then
		prefix="/"
		rest="${pattern#/}"
	fi

	while [[ -n "$rest" ]]; do
		component="${rest%%/*}"
		case "$component" in
		*'*'* | *'?'* | *'['*)
			SPLIT_PREFIX="$prefix"
			SPLIT_REMAINDER="$rest"
			return 0
			;;
		esac
		if [[ -z "$prefix" || "$prefix" == "/" ]]; then
			prefix="$prefix$component"
		else
			prefix="$prefix/$component"
		fi
		if [[ "$rest" == */* ]]; then
			rest="${rest#*/}"
		else
			rest=""
		fi
	done

	SPLIT_PREFIX="$prefix"
	SPLIT_REMAINDER=""
}

block_target() {
	local original="$1"
	local resolved="$2"
	local reason="$3"
	cat >&2 <<EOF

============================================================
  LOOM: BLOCKED - Credential path is closed to file tools
============================================================

Tool: $TOOL_NAME
Path: $original
Resolved: $resolved
Reason: $reason

This path is denied at both layers that reach it: the OS sandbox keeps Bash
out of it (sandbox.filesystem.denyRead in .claude/settings.local.json) and
this hook keeps the file tools out of it. There is no permission to approve
and no prompt to accept - the file is simply not readable from a session.
Use a different path.
============================================================

EOF
}

# block_state_root <original> <resolved> <why> - Refuse a Grep or Glob that would
# walk into the state root: one rooted at it, at the directory holding it, or
# filtered so as to reach it from above. Its own message, since the root is open
# to Bash and only the histories and tokens under it are not, which the
# credential text above would misstate.
block_state_root() {
	local original="$1"
	local resolved="$2"
	local why="$3"
	cat >&2 <<EOF

============================================================
  LOOM: BLOCKED - This search would walk into the state root
============================================================

Tool: $TOOL_NAME
Path: $original
Resolved: $resolved
Why: $why

The state root holds the saved terminal histories (terminal-history/) and the
orchestrator's token files, which a loom session cannot read. Search a
subdirectory instead, for example .loom/work/memory or .loom/work/signals, or
search the project root with no glob filter and no absolute or ".." pattern.
To narrow a project-wide Grep by file kind, use its type parameter (for
example type "rust"), which keeps ignored directories out of the search.
============================================================

EOF
}

# --- Target extraction -------------------------------------------------------

RAW_TARGET=$(printf '%s' "$INPUT_JSON" |
	jq -r '.tool_input.file_path // .tool_input.notebook_path // .tool_input.path // empty' \
		2>/dev/null || true)

if [[ -z "$RAW_TARGET" ]]; then
	case "$TOOL_NAME" in
	# A search with no explicit root searches the session's current directory.
	Glob | Grep) RAW_TARGET="$SEARCH_BASE" ;;
	# Anything else without a path is not a path decision this guard owns;
	# worktree-file-guard.sh is the hook that rejects missing metadata.
	*) exit 0 ;;
	esac
fi

if [[ "$RAW_TARGET" == /* ]]; then
	LEXICAL_TARGET="$RAW_TARGET"
elif [[ "$RAW_TARGET" == "~" ]]; then
	[[ -n "${HOME:-}" ]] || {
		block_target "$RAW_TARGET" "<unresolved>" "HOME is unavailable for tilde expansion"
		exit 2
	}
	LEXICAL_TARGET="$HOME"
elif [[ "$RAW_TARGET" == "~/"* ]]; then
	[[ -n "${HOME:-}" ]] || {
		block_target "$RAW_TARGET" "<unresolved>" "HOME is unavailable for tilde expansion"
		exit 2
	}
	LEXICAL_TARGET="$HOME/${RAW_TARGET#\~/}"
else
	LEXICAL_TARGET="$SEARCH_BASE/$RAW_TARGET"
fi

# Strip a trailing slash so a directory target compares as its own path rather
# than as an empty child of itself.
if [[ "$LEXICAL_TARGET" != "/" ]]; then
	LEXICAL_TARGET="${LEXICAL_TARGET%/}"
fi

# Resolve `.`/`..` lexically before canonicalization, since the Write tool
# already has by the time it opens the file - see normalize_lexical above. A
# `..` that climbs above `/` is blocked here outright.
if ! LEXICAL_TARGET=$(normalize_lexical "$LEXICAL_TARGET"); then
	block_target "$RAW_TARGET" "<unresolved>" "path climbs above the filesystem root"
	exit 2
fi

# An unresolvable path is ALLOWED here on purpose, for the corner cases that
# remain after the normalization above - an empty leaf, or an ancestor that is
# itself unreadable. `..` is no longer among them: normalize_lexical already
# resolved every `..` component lexically, or blocked a climb above `/`.
# worktree-file-guard.sh still blocks anything that reaches this guard
# unresolvable; this guard must never be the one that stops an ordinary edit
# over a remaining path-resolution corner case.
TARGET=$(canonical_target "$LEXICAL_TARGET" 2>/dev/null || true)
[[ -n "$TARGET" ]] || exit 0

# --- Rule (a): orchestrator secrets -------------------------------------------

# WORK_ROOT is the real state root of a confined session; it stays empty in any
# other, which leaves only the `.loom/work` spelling.
WORK_ROOT=""

# token_target - Return 0 when TARGET is an orchestrator secret directly under a
# state root.
token_target() {
	case "${TARGET##*/}" in
	admin.token | user.token | completion-attestation.key) ;;
	*) return 1 ;;
	esac
	local parent="${TARGET%/*}"
	case "$parent" in
	*/.loom/work) return 0 ;;
	esac
	[[ -n "$WORK_ROOT" && "$parent" == "$WORK_ROOT" ]]
}

if token_target; then
	block_target "$RAW_TARGET" "$TARGET" "orchestrator secrets are never readable by a session"
	exit 2
fi

# --- Rule (b): saved terminal histories, in a confined session -----------------

# in_loom_session - Return 0 when this hook runs inside a session loom launched.
# The session wrapper starts claude under `env -i` and exports LOOM_SESSION_ID,
# LOOM_STAGE_ID and LOOM_WORK_DIR for every session kind, so a hook process
# inherits them and the agent cannot change them. A person's own claude has none
# of them. Same test as teammate-idle.sh and pre-compact.sh;
# it is a presence test, so an operator who exported all three into a shell would
# be refused here too, and read the transcript from that shell instead.
in_loom_session() {
	[[ -n "${LOOM_SESSION_ID:-}" && -n "${LOOM_STAGE_ID:-}" && -n "${LOOM_WORK_DIR:-}" ]]
}

# confined_session - Return 0 in a loom session, or in a foreground session loom
# prepared for the operator, which carries only its capsule's path.
confined_session() {
	[[ -n "${LOOM_OPERATOR_CAPSULE+set}" ]] || in_loom_session
}

# session_state_root - Print the state root as the session names it. The
# operator's capsule lies in its `capsules/` directory.
session_state_root() {
	if [[ -n "${LOOM_OPERATOR_CAPSULE+set}" ]]; then
		printf '%s' "${LOOM_OPERATOR_CAPSULE%/capsules/*}"
	else
		printf '%s' "$LOOM_WORK_DIR"
	fi
}

# TARGET is fully resolved, so the worktree's `.loom/work` symlink has already
# become the real state root. WORK_ROOT carries no `.loom/work` component when
# the state root itself is a symlink; it is compared next to that spelling.

# history_target - Return 0 when TARGET is the history directory or lies under it.
history_target() {
	case "$TARGET" in
	*/.loom/work/terminal-history | */.loom/work/terminal-history/*)
		return 0
		;;
	esac
	[[ -n "$WORK_ROOT" ]] || return 1
	[[ "$TARGET" == "$WORK_ROOT/terminal-history" || "$TARGET" == "$WORK_ROOT/terminal-history/"* ]]
}

# state_root_target - Return 0 when TARGET is the state root directory itself.
state_root_target() {
	case "$TARGET" in
	*/.loom/work) return 0 ;;
	esac
	[[ -n "$WORK_ROOT" && "$TARGET" == "$WORK_ROOT" ]]
}

# state_root_parent_target - Return 0 when TARGET is the directory holding the
# state root: `.loom`, or the parent of the real state directory when LOOM_WORK_DIR
# names a symlinked one. An explicitly named search root is walked whatever the
# ignore files say, so the `.loom` entry `loom init` writes to .gitignore does not
# prune a search rooted at `.loom` itself.
state_root_parent_target() {
	local parent
	case "$TARGET" in
	*/.loom) return 0 ;;
	esac
	[[ -n "$WORK_ROOT" ]] || return 1
	parent="${WORK_ROOT%/*}"
	[[ "$TARGET" == "${parent:-/}" ]]
}

# state_root_below_target - Return 0 when the state root lies strictly below
# TARGET, so a search rooted at TARGET can descend into it.
state_root_below_target() {
	[[ -n "$WORK_ROOT" && "$WORK_ROOT" == "${TARGET%/}"/* ]]
}

# glob_alternatives <pattern> - Print the pattern with one `{a,b}` group
# expanded, one alternative per line. Returns 1 when it cannot be expanded
# safely (a second or nested group, more than 32 alternatives), for the caller
# to treat as reaching a secret.
glob_alternatives() {
	local pattern="$1" head inner tail part
	local -a parts
	case "$pattern" in
	*'{'*'}'*) ;;
	*)
		printf '%s\n' "$pattern"
		return 0
		;;
	esac
	head="${pattern%%\{*}"
	inner="${pattern#*\{}"
	tail="${inner#*\}}"
	inner="${inner%%\}*}"
	case "$inner$tail" in *'{'* | *'}'*) return 1 ;; esac
	# The extra comma keeps a trailing empty alternative (`x{y,}`), which read
	# would otherwise drop.
	IFS=, read -r -a parts <<<"$inner,"
	[[ ${#parts[@]} -le 32 ]] || return 1
	for part in "${parts[@]}"; do
		printf '%s\n' "$head$part$tail"
	done
}

# glob_extglob <pattern> - Return 0 when the pattern holds an extglob form, which
# is not parsed here. A literal parenthesis after one of these characters
# (`*(1).rs`) reads the same, so it counts too.
glob_extglob() {
	case "$1" in
	*'@('* | *'+('* | *'!('* | *'*('* | *'?('*) return 0 ;;
	esac
	return 1
}

# alternative_names_secret <alternative> - Return 0 when a brace-free pattern has
# a `.loom` or `terminal-history` component, or a last component that, as a bash
# glob, matches a secret's name and not the neutral `a.rs`. The caller sets
# nocasematch.
alternative_names_secret() {
	local alternative="$1" last sample
	# A backslash only escapes the character after it: `\.loom` names `.loom`.
	case "/${alternative//\\/}/" in
	*/.loom/* | */terminal-history/*) return 0 ;;
	esac
	while [[ "$alternative" == */ ]]; do alternative="${alternative%/}"; done
	last="${alternative##*/}"
	# The unquoted right-hand sides below are the pattern match itself.
	# shellcheck disable=SC2053
	[[ a.rs != $last ]] || return 1
	for sample in admin.token user.token completion-attestation.key x.terminal; do
		# shellcheck disable=SC2053
		[[ $sample != $last ]] || return 0
	done
	return 1
}

# glob_names_secret <pattern> - Return 0 when a relative Glob pattern can name a
# state-root secret in any of its brace alternatives, or cannot be parsed.
# Matched without case, since macOS volumes are case-insensitive. Limit: a
# wildcard in a directory component that hides those names (`**/terminal-h*/*`,
# `.lo?m/**`) is not parsed; only the root rules reach it. Revisit with a glob
# matcher that models dotfile and `**` semantics.
glob_names_secret() {
	local alternatives alternative hit=1
	case "$1" in *$'\n'*) return 0 ;; esac
	if glob_extglob "$1"; then
		return 0
	fi
	alternatives=$(glob_alternatives "$1") || return 0
	shopt -s nocasematch
	while IFS= read -r alternative; do
		if alternative_names_secret "$alternative"; then
			hit=0
			break
		fi
	done <<<"$alternatives"
	shopt -u nocasematch
	return "$hit"
}

# glob_pattern - Print the Glob call's pattern.
glob_pattern() {
	printf '%s' "$INPUT_JSON" | jq -r '.tool_input.pattern // empty' 2>/dev/null || true
}

# filtered_search - Return 0 when the call carries a filter that can walk into a
# gitignored directory: a Grep `glob`, which ripgrep lets override .gitignore (and
# the ripgreprc exclusions) for any directory it matches, or a Glob `pattern`
# that is absolute, climbs with `..`, or names a state-root secret. A Grep glob
# is not parsed; any such filter counts, since a glob can name a directory in
# more ways than a check can list.
filtered_search() {
	local filter
	case "$TOOL_NAME" in
	Grep)
		filter=$(printf '%s' "$INPUT_JSON" | jq -r '.tool_input.glob // empty' 2>/dev/null || true)
		[[ -n "$filter" ]]
		;;
	Glob)
		filter=$(glob_pattern)
		if [[ "$filter" == /* || "$filter" == *..* ]]; then
			return 0
		fi
		glob_names_secret "$filter"
		;;
	*) return 1 ;;
	esac
}

# state_root_inside_target - Return 0 when TARGET lies strictly inside the
# state root.
state_root_inside_target() {
	case "$TARGET" in
	*/.loom/work/*) return 0 ;;
	esac
	[[ -n "$WORK_ROOT" && "$TARGET" == "$WORK_ROOT"/* ]]
}

# head_reaches_state_root <absolute-pattern> - Return 0 when the pattern, with
# `..` collapsed, names by its wildcard-free head the state root, a directory
# above it, the history directory, or a secret. The head stops before the first
# component holding a brace group too, since split_pattern does not treat `{` as
# a wildcard. A `..` climbing above `/` counts as reaching it.
head_reaches_state_root() {
	local joined head reached=1 saved="$TARGET"
	joined=$(normalize_lexical "$1") || return 0
	split_pattern "$joined"
	head="$SPLIT_PREFIX"
	if [[ "$head" == *'{'* ]]; then
		head="${head%%\{*}"
		head="${head%/*}"
	fi
	TARGET=$(canonical_target "${head:-/}" 2>/dev/null || true)
	[[ -n "$TARGET" ]] || TARGET="${head:-/}"
	if history_target || state_root_target || state_root_parent_target ||
		state_root_below_target || token_target; then
		reached=0
	fi
	TARGET="$saved"
	return "$reached"
}

# pattern_root_reaches_state_root - Return 0 when a Glob pattern that is absolute
# or climbs with `..` reaches the state root from where it escapes to, which the
# search root (a directory beside the state root, say) does not show. A `..`
# pattern is joined onto the root as spelled and as resolved, which differ under
# a symlink. An extglob form, or a `..` in or after a brace group, is not parsed
# and counts as reaching it.
pattern_root_reaches_state_root() {
	local filter
	filter=$(glob_pattern)
	case "$filter" in
	/* | *..*) ;;
	*) return 1 ;;
	esac
	if glob_extglob "$filter"; then
		return 0
	fi
	case "$filter" in
	*'{'*..*) return 0 ;;
	/*) head_reaches_state_root "$filter" ;;
	*) head_reaches_state_root "$LEXICAL_TARGET/$filter" || head_reaches_state_root "$TARGET/$filter" ;;
	esac
}

# walks_into_state_root - Return 0 when the search would descend into the state
# root, leaving the reason in WALK_WHY. A plain search rooted above it (the repo
# root, as a knowledge stage runs it) is left alone: it relies on .gitignore
# pruning `.loom`.
WALK_WHY=""
walks_into_state_root() {
	if state_root_target; then
		WALK_WHY="the search is rooted at the state root"
	elif state_root_parent_target; then
		WALK_WHY="the search is rooted at the directory holding the state root, and no ignore file prunes an explicit root"
	elif state_root_below_target && filtered_search; then
		WALK_WHY="a glob filter, or an absolute or \"..\" pattern, on a search rooted above the state root reaches into it"
		if [[ "$TOOL_NAME" == Glob ]]; then
			WALK_WHY="the last part of the pattern can match a token or .terminal file name, or the pattern is absolute, holds \"..\", names .loom or uses a form this check cannot parse; search a narrower path such as src"
		fi
	elif [[ "$TOOL_NAME" == Glob && "$(glob_pattern)" == *..* ]] && state_root_inside_target; then
		WALK_WHY="a \"..\" pattern from a root inside the state root can climb out of it to the token files"
	elif [[ "$TOOL_NAME" == Glob ]] && pattern_root_reaches_state_root; then
		WALK_WHY="an absolute or \"..\" pattern names the state root, a directory above it, or a file in it that a session cannot read"
	else
		return 1
	fi
}

if confined_session; then
	WORK_ROOT=$(canonical_target "$(session_state_root)" 2>/dev/null || true)
	if token_target; then
		block_target "$RAW_TARGET" "$TARGET" "orchestrator secrets are never readable by a session"
		exit 2
	fi
	if history_target; then
		block_target "$RAW_TARGET" "$TARGET" \
			"saved terminal history is not readable by a loom session"
		exit 2
	fi
	# A Grep or Glob that walks down into the state root reaches terminal-history
	# and the token files without naming either, which neither the history check
	# above nor a path-prefix test catches. worktree-file-guard.sh lets the exact
	# `.loom/work` link through as a read root, so this is where it is refused.
	case "$TOOL_NAME" in
	Grep | Glob)
		if walks_into_state_root; then
			block_state_root "$RAW_TARGET" "$TARGET" "$WALK_WHY"
			exit 2
		fi
		;;
	esac
fi

# --- Rule (c): the project's own sandbox deny-read list ------------------------

# expand_deny_entry <entry> - Print each absolute path a denyRead entry names,
# one per line. A leading `//` is absolute; a single leading `/` is read BOTH as
# absolute and as project-relative: the capsule writes absolute single-slash
# entries (a plan's deny_read, the hidden host sockets), while older Claude Code
# read `/p` as project-relative and an operator's settings may rely on that.
# Denying under both readings can only deny more. `~` forms are home-relative;
# bare and `./` entries are project-relative. Returns 1 for a `~` entry that
# cannot be expanded, so the caller skips it instead of rooting it at `/`.
expand_deny_entry() {
	local entry="$1"
	case "$entry" in
	"~")
		[[ -n "${HOME:-}" ]] || return 1
		printf '%s\n' "$HOME"
		;;
	"~/"*)
		[[ -n "${HOME:-}" ]] || return 1
		printf '%s/%s\n' "$HOME" "${entry#\~/}"
		;;
	//*) printf '/%s\n' "${entry#//}" ;;
	/*) printf '%s\n%s/%s\n' "$entry" "$PROJECT_DIR" "${entry#/}" ;;
	./*) printf '%s/%s\n' "$PROJECT_DIR" "${entry#./}" ;;
	*) printf '%s/%s\n' "$PROJECT_DIR" "$entry" ;;
	esac
}

# pattern_matches <target> <canonical-prefix> <remainder>
#
# A wildcard-free pattern, and a `/**` or `/*` tail, both name a directory AND
# everything under it - the containment test. Any other remainder is matched as
# a bash glob, where `*` deliberately crosses `/`: these are deny rules, so the
# wider reading is the safe one.
#
# Containment is also what gives Glob/Grep the right answer for free: the
# SEARCH ROOT is the target, so a search rooted ABOVE a denied directory is not
# contained by it and runs, exactly as the old `Read(...)` denies behaved.
pattern_matches() {
	local target="$1" prefix="$2" remainder="$3" joined child_prefix
	case "$remainder" in
	"" | "**" | "*")
		# A root prefix would otherwise build the child test as `//*` and
		# match nothing - the unsafe direction for a deny rule.
		child_prefix="$prefix"
		if [[ "$child_prefix" == "/" ]]; then
			child_prefix=""
		fi
		[[ "$target" == "$prefix" || "$target" == "$child_prefix"/* ]]
		return
		;;
	esac
	if [[ "$prefix" == "/" ]]; then
		joined="/$remainder"
	else
		joined="$prefix/$remainder"
	fi
	[[ "$target" == $joined ]]
}

# deny_read_blocks <target> - Return 0 when some `sandbox.filesystem.denyRead`
# entry covers <target>, publishing the offending entry in DENY_ENTRY.
DENY_ENTRY=""
deny_read_blocks() {
	local target="$1"
	local settings="$PROJECT_DIR/.claude/settings.local.json"
	if [[ -n "${LOOM_OPERATOR_CAPSULE+set}" ]]; then
		settings="$LOOM_OPERATOR_CAPSULE"
		[[ -f "$settings" && -r "$settings" ]] || return 2
	elif in_loom_session; then
		# The capsule is generated by Loom in its protected state directory;
		# checkout settings alone omit mandatory and per-session denies.
		case "$LOOM_SESSION_ID" in
		*[!a-zA-Z0-9_-]* | "") return 2 ;;
		esac
		settings="$LOOM_WORK_DIR/capsules/$LOOM_SESSION_ID.settings.json"
		[[ -f "$settings" && -r "$settings" ]] || return 2
	fi
	[[ -f "$settings" && -r "$settings" ]] || return 1

	local entries
	entries=$(jq -er '(.sandbox.filesystem.denyRead // []) | if type == "array" then .[] | select(type == "string") else error("invalid denyRead") end' \
		"$settings" 2>/dev/null) || {
		# jq exits 4 for an empty array; distinguish it from malformed JSON.
		if ! jq -e '(.sandbox.filesystem.denyRead // []) | type == "array"' "$settings" >/dev/null 2>&1; then
			confined_session && return 2
			return 1
		fi
	}
	[[ -n "$entries" ]] || return 1

	local entry expansions expanded canonical_prefix
	while IFS= read -r entry; do
		[[ -n "$entry" ]] || continue
		# Loom never emits a parent-traversal entry
		# (`sandbox::settings::policy::deny_read_patterns` filters `../` out),
		# and one cannot be resolved meaningfully against a pattern root here.
		case "$entry" in *"../"*) continue ;; esac

		expansions=$(expand_deny_entry "$entry") || continue
		# A here-string, not a pipeline: the loop must set DENY_ENTRY in this shell.
		while IFS= read -r expanded; do
			[[ -n "$expanded" ]] || continue
			split_pattern "$expanded"
			canonical_prefix=$(canonical_target "$SPLIT_PREFIX" 2>/dev/null || true)
			[[ -n "$canonical_prefix" ]] || canonical_prefix="$SPLIT_PREFIX"
			if pattern_matches "$target" "$canonical_prefix" "$SPLIT_REMAINDER"; then
				DENY_ENTRY="$entry"
				return 0
			fi
		done <<<"$expansions"
	done <<<"$entries"

	return 1
}

deny_status=0
deny_read_blocks "$TARGET" || deny_status=$?
if [[ "$deny_status" -eq 0 ]]; then
	block_target "$RAW_TARGET" "$TARGET" \
		"sandbox.filesystem.denyRead entry '$DENY_ENTRY' covers this path"
	exit 2
fi
if [[ "$deny_status" -eq 2 ]]; then
	block_target "$RAW_TARGET" "$TARGET" "session credential policy is unavailable or invalid"
	exit 2
fi

exit 0
