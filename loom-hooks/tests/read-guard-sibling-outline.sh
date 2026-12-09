#!/usr/bin/env bash
# read-guard-sibling-outline.sh - when `loom map --outline` covers a file that a
# sibling agent already requested whole, unchanged since, the sibling-read
# warning carries the outline rows inline and no longer tells the agent to run
# the outline itself. Without rows (read-guard-sibling-receipts.sh) the
# warning keeps its `run loom map --outline` wording.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
HOOK="$SCRIPT_DIR/../read-guard.sh"

TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
WORK="$TMP/work"
mkdir -p "$WORK" "$TMP/tmp" "$TMP/files"

fail() {
	echo "FAIL: $*"
	exit 1
}

# A stand-in loom binary: answers `map --outline <path>` with a header, two
# symbol rows and a coverage line, and prints nothing otherwise.
STUB="$TMP/loom"
cat >"$STUB" <<'EOF'
#!/usr/bin/env bash
if [[ "$1" == map && "$2" == --outline ]]; then
	printf 'call\n' >>"$(dirname "$0")/outline-calls"
	printf '%s\n' '-> Outline: stub' '  L1-L40  function  alpha_entry' '  L41-L250  struct  BetaState' 'coverage: full'
fi
exit 0
EOF
chmod +x "$STUB"

BIG="$TMP/files/big.rs"
: >"$BIG"
for ((i = 1; i <= 250; i++)); do printf 'line %d\n' "$i" >>"$BIG"; done
touch -t 202001010000 "$BIG"

HUGE="$TMP/files/huge.rs"
: >"$HUGE"
for ((i = 1; i <= 450; i++)); do printf 'line %d\n' "$i" >>"$HUGE"; done
touch -t 202001010000 "$HUGE"

# read_as <agent_id> [file] - whole-file Read of $BIG (or [file]) as one agent of stage session
# sess-1 with no live loom main agent. Prints stdout; fails on a non-zero exit
# or any stderr.
read_as() {
	local agent="$1" file="${2:-$BIG}" input out err code
	input=$(jq -nc --arg a "$agent" --arg fp "$file" \
		'{tool_name:"Read",tool_input:{file_path:$fp},agent_id:$a,session_id:"payload-sess"}')
	set +e
	out=$(printf '%s' "$input" | env -i HOME="$HOME" PATH="$PATH" TMPDIR="$TMP/tmp" \
		LOOM_WORK_DIR="$WORK" LOOM_SESSION_ID=sess-1 LOOM_STAGE_ID=stage-x \
		LOOM_BIN="$STUB" bash "$HOOK" 2>"$TMP/stderr")
	code=$?
	set -e
	err=$(<"$TMP/stderr")
	[[ $code -eq 0 ]] || fail "$agent exited $code: $err"
	[[ -z "$err" ]] || fail "$agent wrote stderr: $err"
	printf '%s' "$out"
}

[[ -z "$(read_as agent-a)" ]] || fail "first whole read must be silent"
CTX=$(jq -r '.hookSpecificOutput.additionalContext // empty' <<<"$(read_as agent-b)")

[[ "$CTX" == *"$BIG (250 lines) was requested whole by agent agent-a (an attempt, not proof of delivery) and is unchanged since. Outline: "* ]] ||
	fail "warning does not lead into the outline: $CTX"
[[ "$CTX" == *"  L1-L40  function  alpha_entry"* ]] || fail "outline row 1 missing: $CTX"
[[ "$CTX" == *"  L41-L250  struct  BetaState"* ]] || fail "outline row 2 missing: $CTX"
[[ "$CTX" != *"coverage: full"* && "$CTX" != *"-> Outline: stub"* ]] || fail "non-row outline lines leaked: $CTX"
[[ "$CTX" == *$'\nRead only the range you need with offset/limit.' ]] || fail "warning does not end with the ranged-read advice: $CTX"
[[ "$CTX" != *"loom map --outline"* ]] || fail "warning still tells the agent to run the outline: $CTX"

# A whole read of a file above the rule 1 limit already warns with its own
# outline; the sibling check must not spend a second `loom map --outline` on a
# message that is discarded.
read_as agent-a "$HUGE" >/dev/null
rm -f "$TMP/outline-calls"
CTX=$(jq -r '.hookSpecificOutput.additionalContext // empty' <<<"$(read_as agent-b "$HUGE")")
[[ "$CTX" == *"$HUGE is 450 lines. Outline: "* ]] || fail "rule 1 warning missing: $CTX"
[[ "$CTX" != *"was requested whole"* ]] || fail "sibling warning must yield to rule 1: $CTX"
CALLS=$(wc -l <"$TMP/outline-calls")
[[ "$CALLS" -eq 1 ]] || fail "expected one outline call on a rule 1 sibling hit, got $CALLS"

echo "PASS: the sibling-read warning inlines the outline rows"
