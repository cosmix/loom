#!/bin/sh
# LOOM_REFERENCE_TRANSACTION_HOOK
#
# Installed into .git/hooks by `loom init`, which overwrites it on update. Each move
# of a target loom guards (a `ref` line of .loom/work/target-guard.refs) is appended
# to .loom/work/target-guard.ledger: `attest <from> <to> <ref>` when git prepares it,
# `abort <from> <to> <ref>` when git aborts it. A loom session's sandbox cannot write
# the ledger, so its move of a guarded ref is refused. With no session id and no
# write access the move is allowed without a line, and the daemon holds it.
# Silent on success: git shows hook output.

skip() { cat >/dev/null; exit 0; }

phase=$1
case "$phase" in prepared | aborted) ;; *) skip ;; esac
# Ignore replace refs and grafts, as loom's own git does.
export GIT_NO_REPLACE_OBJECTS=1 GIT_GRAFT_FILE=/dev/null/loom-no-grafts

# git, sed and dirname resolve through PATH, which a session controls. A fake one can
# skip this hook, but then no ledger line exists, and the daemon holds a move without one.
common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || skip
work="$(dirname "$common")/.loom/work"
refs="$work/target-guard.refs"
ledger="$work/target-guard.ledger"
[ -f "$refs" ] || skip

nl='
'
guarded=''
while IFS= read -r line; do
	case "$line" in
	"ref "*) guarded="$guarded$nl${line#"ref "}" ;;
	esac
done <"$refs"

refuse() {
	printf 'loom: refusing to move %s from loom session %s: %s %s %s\n' \
		"$ref" "$LOOM_SESSION_ID" \
		'this session cannot record the move for the operator.' \
		"Loom merges your stage branch into the target after 'loom stage complete';" \
		'a move made outside loom holds every merge until the operator reviews it.' >&2
	refused=1
}

# Append a `$1 <from> <to> <ref>` line; fails when the ledger is not writable.
append() {
	(printf '%s %s %s %s\n' "$1" "${cur:-$zero}" "$new" "$ref" >>"$ledger") 2>/dev/null
}

refused=0
# Git passes the all-zero id as the old value (`_`) when the caller gave none
# (`update-ref <ref> <new>`, `branch -f`), so a line carries the ref's current
# value instead; after an abort the ref still holds that value.
while read -r _ new ref; do
	case "$new" in ref:*) continue ;; esac
	case "$guarded$nl" in *"$nl$ref$nl"*) ;; *) continue ;; esac
	cur=$(git rev-parse -q --verify "$ref^{commit}" 2>/dev/null)
	zero=$(printf '%s\n' "$new" | sed 's/[0-9a-f]/0/g')
	if [ "$phase" = aborted ]; then
		append abort
	elif ! append attest && [ -n "$LOOM_SESSION_ID" ]; then
		refuse
	fi
done
exit "$refused"
