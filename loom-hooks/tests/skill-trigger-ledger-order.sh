#!/usr/bin/env bash
# skill-trigger.sh spawns `loom hook project-types` only after a keyword hit and
# asks the read-discipline library for its ledger path only when a skill
# qualifies; a failing ledger lookup never suppresses a match. One compound word
# is one hit, however many index keys its pieces reach.
set -euo pipefail
SRC="$(cd "$(dirname "$0")/.." && pwd)"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
for f in skill-trigger.sh _bounded_input.py _skill_tokens.py; do
	cp "$SRC/$f" "$TMP/$f"
done
HOOK="$TMP/skill-trigger.sh"
unset LOOM_CODEX_FORWARD LOOM_WORK_DIR LOOM_STAGE_ID LOOM_SESSION_ID LOOM_SKILL_DEBUG
export HOME="$TMP/home" LOOM_BIN="$TMP/bin/loom"
export MARK="$TMP/ledger-called" MARK_PT="$TMP/project-types-called" LEDGER="$TMP/ledger/skills"
mkdir -p "$TMP/bin" "$TMP/repo" "$HOME/.claude/hooks/loom" "$HOME/.claude/skills/loom-fixture"
printf '#!/usr/bin/env bash\n: >"$MARK_PT"\nexit 0\n' >"$LOOM_BIN"
chmod +x "$LOOM_BIN"
printf '%s\n' '{"fixture phrase":["loom-fixture"]}' >"$HOME/.claude/hooks/loom/skill-keywords.json"
printf '%s\n' '# Fixture skill' >"$HOME/.claude/skills/loom-fixture/SKILL.md"

# stub_library <body of _loom_ledger_file>
stub_library() {
	printf ': >"$MARK"\n_loom_ledger_file() { %s; }\n' "$1" >"$TMP/_read_discipline.sh"
}

run_hook() {
	printf '{"prompt":"%s","session_id":"order-test"}' "$1" | python3 "$HOOK"
}

suggests_fixture() {
	printf '%s' "$1" | jq -e '.hookSpecificOutput.additionalContext | contains("loom-fixture")' >/dev/null
}

fail() {
	echo "FAIL: $1"
	exit 1
}

cd "$TMP/repo"

stub_library 'printf "%s\n" "$LEDGER"'
OUT=$(run_hook "unrelated words only")
[[ -z "$OUT" ]] || fail "output for a prompt with no match"
[[ ! -e "$MARK" ]] || fail "ledger helper spawned with no skill to record"
[[ ! -e "$MARK_PT" ]] || fail "project-types spawned with no keyword hit"

OUT=$(run_hook "fixture phrase")
[[ -e "$MARK_PT" && -e "$MARK" ]] || fail "a matching prompt skipped a subprocess it needs"
suggests_fixture "$OUT" || fail "no suggestion for a matching prompt"
grep -q '^loom-fixture	' "$LEDGER" || fail "suggestion not recorded in the ledger"
OUT=$(run_hook "fixture phrase")
[[ -z "$OUT" ]] || fail "a recorded suggestion was repeated"

# A ledger path that is not valid UTF-8 means "no ledger".
rm -f "$LEDGER"
stub_library "printf '\377\376\n'"
OUT=$(run_hook "fixture phrase" 2>"$TMP/err") || {
	cat "$TMP/err"
	fail "hook exited non-zero on a bad ledger path"
}
suggests_fixture "$OUT" || fail "a failed ledger lookup suppressed the suggestion"

# A ledger file whose content is not valid UTF-8 is read as "nothing seen".
export BAD="$TMP/bad-skills-ledger"
printf '\377\376\n' >"$BAD"
stub_library 'printf "%s\n" "$BAD"'
OUT=$(run_hook "fixture phrase" 2>"$TMP/err") || {
	cat "$TMP/err"
	fail "hook exited non-zero on a ledger file with invalid UTF-8"
}
suggests_fixture "$OUT" || fail "an unreadable ledger file suppressed the suggestion"

printf '%s\n' '{"node":["loom-fixture"],"node:test":["loom-fixture"]}' >"$HOME/.claude/hooks/loom/skill-keywords.json"
rm -f "$LEDGER"
stub_library 'printf "%s\n" "$LEDGER"'
OUT=$(run_hook "node:test")
[[ -z "$OUT" ]] || fail "one compound word counted as two hits: $OUT"
OUT=$(run_hook "node node:test")
suggests_fixture "$OUT" || fail "two separate words no longer count twice"
printf '%s\n' PASS
