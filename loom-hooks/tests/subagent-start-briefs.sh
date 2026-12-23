#!/usr/bin/env bash
# The briefs of a live stage session reach a typed subagent through SubagentStart
# additionalContext, never through a rewritten Agent call:
# - spawn-guard.sh computes the worker brief at PreToolUse and leaves it in the
#   brief handoff; it prints no updatedInput or permissionDecision.
# - Every gated typed spawn leaves one entry, a marker (null brief) when it has
#   no brief; a judge's spawn leaves none and asks for no brief.
# - subagent-start.sh delivers and removes the entry of its key only when it is
#   the one pending and none is mid-claim; with more it removes them all, every
#   one renamed before any is deleted, and delivers none. For a
#   loom-code-reviewer (which gets no worker brief) adds the
#   `loom hook reviewer-brief` brief, and prints one context within 10,000 bytes.
# - A resumed agent (an agent_id already in starts.jsonl) gets nothing again and
#   claims nothing.
# A bad envelope, a failing or slow stub, or no stage gate adds nothing.
set -euo pipefail
unset LOOM_HOOK_PATH LOOM_SESSION_TYPE LOOM_WORK_DIR LOOM_SESSION_ID LOOM_STAGE_ID

d=$(mktemp -d "${TMPDIR:-/tmp}/subagent-start-briefs.XXXXXX") && [[ -n "$d" ]]
d=$(cd "$d" && pwd -P)
trap 'rm -rf "$d"' EXIT

HOOKS="$(cd "$(dirname "$0")/.." && pwd)"
PREAMBLE=$(cat "$HOOKS/_subagent-preamble.txt")
HOME_DIR="$d/home" CWD="$d/cwd" WORK="$d/work" STUB="$d/loom-stub" CALLS="$d/calls"
STDIN_LOG="$d/stub-stdin" REPLY="$d/reviewer-reply" WORKER_REPLY="$d/worker-reply"
HANDOFF="$WORK/subagents/test-stage/brief-handoff"
SLOWBIN="$d/slowbin"
NONCE=fedcba9876543210fedcba9876543210
WORKER_NONCE=0123456789abcdef0123456789abcdef
MARKER="<!-- loom-reviewer-brief nonce=$NONCE -->"
BRIEF=$(printf '%s\n## Test-integrity events\n\n### TI-edit-src/a_tests.rs (accepted)\n\nbody' "$MARKER")
WORKER_BRIEF=$(printf '<!-- loom-worker-brief nonce=%s -->\n## Scoped\n\nfact' "$WORKER_NONCE")

fail() {
	echo "FAIL: $*" >&2
	exit 1
}

mkdir -p "$HOME_DIR" "$CWD/.claude/agents" "$WORK" "$d/tmp"
# The stub's configured pair; a reviewer spawn off it is refused.
printf -- '---\nname: loom-code-reviewer\nmodel: opus\neffort: high\n---\n' >"$CWD/.claude/agents/loom-code-reviewer.md"

cat >"$STUB" <<'STUB_EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$CALLS"
case "$1 $2" in
"hook worker-brief")
	cat >/dev/null
	[[ ! -f "$WORKER_REPLY" ]] || cat "$WORKER_REPLY"
	;;
"hook reviewer-brief")
	cat >"$STDIN_LOG"
	# sleep must not inherit stdout: an orphaned sleep holding the pipe would keep
	# the hook's $(...) open past loom_run_bounded's bound.
	[[ -z "${REVIEWER_SLEEP:-}" ]] || sleep "$REVIEWER_SLEEP" >/dev/null 2>&1
	[[ ! -f "$REVIEWER_REPLY" ]] || cat "$REVIEWER_REPLY"
	exit "${REVIEWER_EXIT:-0}"
	;;
"hook reviewer-model") printf 'model=opus effort=high\n' ;;
esac
exit 0
STUB_EOF
chmod +x "$STUB"

# A mv that holds a start's second claim rename until $d/go exists, so another
# start lists the handoff mid-claim (test 15).
PAUSEBIN="$d/pausebin"
mkdir -p "$PAUSEBIN"
cat >"$PAUSEBIN/mv" <<PAUSE_EOF
#!/usr/bin/env bash
case "\${3:-}" in
*.claimed-*)
	n=\$((\$(cat "$d/mv-count" 2>/dev/null || echo 0) + 1))
	printf '%s' "\$n" >"$d/mv-count"
	if [[ \$n == 2 ]]; then
		: >"$d/paused"
		for _ in \$(seq 1 200); do [[ ! -e "$d/go" ]] || break; sleep 0.05; done
	fi
	;;
esac
exec $(command -v mv) "\$@"
PAUSE_EOF
chmod +x "$PAUSEBIN/mv"

# A jq that pauses in the read of a handoff claim, so concurrent starts all list
# the entries before any claim ends (test 11).
mkdir -p "$SLOWBIN"
cat >"$SLOWBIN/jq" <<SLOW_EOF
#!/usr/bin/env bash
case "\$*" in *'.session_id == \$sid'*) sleep 0.3 ;; esac
exec $(command -v jq) "\$@"
SLOW_EOF
chmod +x "$SLOWBIN/jq"

envelope() { jq -nc --arg n "$1" --arg b "$2" '{nonce: $n, brief: $b}'; }
set_reply() { printf '%s\n' "$1" >"$REPLY"; }
set_worker() { envelope "$WORKER_NONCE" "$1" >"$WORKER_REPLY"; }
reset() { rm -rf "$REPLY" "$WORKER_REPLY" "$CALLS" "$STDIN_LOG" "$HANDOFF"; }
fresh_id() { printf 'agent-%s' "$(sh -c 'echo $$')"; }

# run_hook <gate|nogate> <hook> <payload> - The hook's stdout; its exit code goes to
# $d/rc. env -i drops the session that runs this test; this shell is the live
# main agent ancestor the gate needs.
run_hook() {
	local gate_env=() rc=0
	if [[ "$1" == gate ]]; then
		gate_env=(LOOM_STAGE_ID=test-stage LOOM_MAIN_AGENT_PID=$$ LOOM_WORK_DIR="$WORK" LOOM_SESSION_ID=test-session
			LOOM_SESSION_TYPE="${SESSION_TYPE:-stage}")
	fi
	(cd "$CWD" && printf '%s' "$3" | env -i PATH="${PATH_PREFIX:-}$PATH" HOME="$HOME_DIR" TMPDIR="$d/tmp" LOOM_BIN="$STUB" \
		CALLS="$CALLS" STDIN_LOG="$STDIN_LOG" REVIEWER_REPLY="$REPLY" WORKER_REPLY="$WORKER_REPLY" \
		REVIEWER_SLEEP="${REVIEWER_SLEEP:-}" REVIEWER_EXIT="${REVIEWER_EXIT:-0}" \
		${gate_env[@]+"${gate_env[@]}"} bash "$HOOKS/$2" 2>"$d/stderr") || rc=$?
	printf '%s' "$rc" >"$d/rc"
}
exit_ok() { [[ $(<"$d/rc") == 0 ]] || fail "$1: exited $(<"$d/rc"): $(<"$d/stderr")"; }

# spawn <gate|nogate> <type> [prompt json] [session] [prompt_id] - PreToolUse for one Agent call.
spawn() {
	run_hook "$1" spawn-guard.sh "$(jq -nc --arg t "$2" --argjson p "${3:-\"Review the diff.\"}" \
		--arg s "${4:-parent}" --arg pid "${5:-turn-1}" \
		'{tool_name: "Agent", session_id: $s, prompt_id: $pid, transcript_path: "/x/parent.jsonl", cwd: "/x",
		  tool_input: {subagent_type: $t, description: "d", prompt: $p}}')"
}
# start <gate|nogate> <type> [session] [prompt_id] [agent_id] - SubagentStart for a
# new agent (or the named one); prints the context string.
start() {
	run_hook "$1" subagent-start.sh "$(jq -nc --arg t "$2" --arg s "${3:-parent}" --arg pid "${4:-turn-1}" \
		--arg id "${5:-$(fresh_id)}" \
		'{hook_event_name: "SubagentStart", agent_id: $id, agent_type: $t, session_id: $s, prompt_id: $pid,
		  transcript_path: "/x/parent.jsonl"}')" |
		jq -j '.hookSpecificOutput.additionalContext // empty'
}
no_rewrite() {
	exit_ok "$1"
	[[ "$2" != *updatedInput* && "$2" != *permissionDecision* ]] || fail "$1: spawn-guard rewrote the call: $2"
}
count_marker() { printf '%s\n' "$1" | grep -c "^<!-- loom-$2-brief nonce=" || true; }
called_brief() { [[ -f "$CALLS" ]] && grep -q 'hook reviewer-brief' "$CALLS"; }
called_worker() { [[ -f "$CALLS" ]] && grep -q 'hook worker-brief' "$CALLS"; }
entries() { find "$HANDOFF" -type f 2>/dev/null | wc -l | tr -d ' '; }
# is_marker - Whether the handoff holds exactly one entry and its brief is null.
is_marker() { [[ $(entries) == 1 ]] && [[ $(jq -c .brief "$HANDOFF"/*.json) == null ]]; }
# The name part of the default key: cksum's CRC and length of its three fields.
KEY=$(printf '%s\n%s\n%s' parent turn-1 loom-software-engineer | cksum | { read -r crc len _ && printf '%sx%s' "$crc" "$len"; })
# entry <age-seconds> <brief> - Write a pending entry of the default key.
entry() {
	mkdir -p "$HANDOFF"
	jq -nc --arg b "$2" '{session_id: "parent", prompt_id: "turn-1", agent_type: "loom-software-engineer", brief: $b}' \
		>"$HANDOFF/$(($(date +%s) - $1))-$KEY-1-$RANDOM.json"
}

# 1. A reviewer: no worker-brief call and no handoff at PreToolUse; the start
# context is the preamble and the reviewer brief, blank-line separated.
reset
set_reply "$(envelope "$NONCE" "$BRIEF")"
set_worker "$WORKER_BRIEF"
out=$(spawn gate loom-code-reviewer)
no_rewrite 1 "$out"
! called_worker || fail "1: a reviewer spawn ran hook worker-brief"
[[ $(entries) == 0 ]] || fail "1: a reviewer spawn left a handoff entry"
ctx=$(start gate loom-code-reviewer)
exit_ok "1 start"
[[ "$ctx" == "$PREAMBLE"$'\n\n'"$BRIEF" ]] || fail "1: wrong start context: $ctx"

# 2. The handoff is claimed once: a second agent of the same key gets no worker brief.
reset
set_worker "$WORKER_BRIEF"
spawn gate loom-software-engineer >/dev/null
[[ $(count_marker "$(start gate loom-software-engineer)" worker) == 1 ]] || fail "2: first start got no brief"
[[ $(entries) == 0 ]] || fail "2: the claimed entry was not deleted"
[[ $(start gate loom-software-engineer) == "$PREAMBLE" ]] || fail "2: second start got a brief"

# 3. Other agent types never call reviewer-brief; a worker gets the preamble and its brief.
for t in loom-software-engineer Explore; do
	reset
	set_reply "$(envelope "$NONCE" "$BRIEF")"
	set_worker "$WORKER_BRIEF"
	no_rewrite "3 $t" "$(spawn gate "$t")"
	ctx=$(start gate "$t")
	! called_brief || fail "3: $t start called hook reviewer-brief"
	[[ "$ctx" == "$PREAMBLE"$'\n\n'"$WORKER_BRIEF" ]] || fail "3: $t context: $ctx"
done

# 4. A non-string prompt gets no worker brief: its entry is a marker, claimed
# and removed by its start, which gets the preamble alone.
reset
set_worker "$WORKER_BRIEF"
no_rewrite 4 "$(spawn gate loom-software-engineer 5)"
is_marker || fail "4: a non-string prompt left no marker entry, or was handed a brief"
[[ $(start gate loom-software-engineer) == "$PREAMBLE" ]] || fail "4: a marker delivered a brief"
[[ $(entries) == 0 ]] || fail "4: the claimed marker was not removed"

# 5. The key holds: another session, turn or agent type claims nothing.
reset
set_worker "$WORKER_BRIEF"
spawn gate loom-software-engineer >/dev/null
[[ $(count_marker "$(start gate loom-software-engineer other-parent)" worker) == 0 ]] || fail "5: another session claimed"
[[ $(count_marker "$(start gate loom-software-engineer parent turn-2)" worker) == 0 ]] || fail "5: another turn claimed"
[[ $(count_marker "$(start gate Explore)" worker) == 0 ]] || fail "5: another type claimed"
[[ $(entries) == 1 ]] || fail "5: a mismatched start consumed the entry"

# 5b. Two pending entries of one key are ambiguous (a refused spawn's leftover and
# a new spawn, or a parallel wave): the start delivers neither and removes both.
reset
set_worker "$(printf '%s\nfirst spawn' "$WORKER_BRIEF")"
spawn gate loom-software-engineer >/dev/null
set_worker "$(printf '%s\nsecond spawn' "$WORKER_BRIEF")"
spawn gate loom-software-engineer >/dev/null
[[ $(entries) == 2 ]] || fail "5b: two spawns left $(entries) entries"
[[ $(start gate loom-software-engineer) == "$PREAMBLE" ]] || fail "5b: an ambiguous entry was delivered"
[[ $(entries) == 0 ]] || fail "5b: the ambiguous entries were not removed"
[[ $(start gate loom-software-engineer) == "$PREAMBLE" ]] || fail "5b: a later start got a brief"

# 5c. One pending entry for each of two keys: each start gets its own.
reset
set_worker "$(printf '%s\nengineer brief' "$WORKER_BRIEF")"
spawn gate loom-software-engineer >/dev/null
set_worker "$(printf '%s\nexplore brief' "$WORKER_BRIEF")"
spawn gate Explore >/dev/null
[[ $(start gate Explore) == *$'\nexplore brief' ]] || fail "5c: Explore did not get its own brief"
[[ $(start gate loom-software-engineer) == *$'\nengineer brief' ]] || fail "5c: the engineer did not get its own brief"
[[ $(entries) == 0 ]] || fail "5c: a claimed entry was not deleted"

# 5d. Concurrent puts of one key leave one entry each, none overwritten.
reset
set_worker "$WORKER_BRIEF"
for k in 1 2 3 4; do spawn gate loom-software-engineer >/dev/null & done
wait
[[ $(entries) == 4 ]] || fail "5d: four concurrent puts left $(entries) entries"

# 6. An expired entry is never claimed and the next handoff write purges it.
reset
entry 3600 stale
[[ $(start gate loom-software-engineer) == "$PREAMBLE" ]] || fail "6: an expired entry was claimed"
set_worker "$WORKER_BRIEF"
spawn gate Explore >/dev/null
[[ $(entries) == 1 ]] || fail "6: the expired entry was not purged on write"
ls "$HANDOFF" | grep -Eq '^[0-9]+-[0-9]+x[0-9]+-[0-9]+-[0-9]+\.json$' || fail "6: the entry is not named <epoch>-<key>-<pid>-<random>.json"

# 7. Without the gate, or in a session kind that keeps no ledger: no worker-brief
# call or claim, no reviewer brief.
reset
set_reply "$(envelope "$NONCE" "$BRIEF")"
set_worker "$WORKER_BRIEF"
no_rewrite 7 "$(spawn nogate loom-software-engineer)"
! called_worker || fail "7: hook worker-brief ran outside a stage"
[[ $(start nogate loom-code-reviewer) == "$PREAMBLE" ]] || fail "7: a brief reached a session outside a stage"
! called_brief || fail "7: hook reviewer-brief ran outside a stage"
spawn gate loom-software-engineer >/dev/null
[[ $(SESSION_TYPE=adjudication start gate loom-software-engineer) == "$PREAMBLE" ]] || fail "7: a judge claimed a brief"
[[ $(entries) == 1 ]] || fail "7: a judge consumed the entry"
reset
set_worker "$WORKER_BRIEF"
SESSION_TYPE=adjudication spawn gate loom-software-engineer >/dev/null
! called_worker || fail "7: hook worker-brief ran for a judge"
[[ $(entries) == 0 ]] || fail "7: a judge's spawn left a handoff entry"

# 7b. A merge resolver's spawn hands its brief over like a stage session's.
reset
set_worker "$WORKER_BRIEF"
SESSION_TYPE=merge spawn gate loom-software-engineer >/dev/null
[[ $(entries) == 1 ]] || fail "7b: a merge session's spawn left no handoff entry"
[[ $(SESSION_TYPE=merge start gate loom-software-engineer) == "$PREAMBLE"$'\n\n'"$WORKER_BRIEF" ]] ||
	fail "7b: a merge session's start did not deliver the brief"
[[ $(entries) == 0 ]] || fail "7b: a merge session's start left the entry"

# 8. Bad reviewer envelopes, a failing stub and a slow stub add nothing.
reset
other_nonce=0000000000000000000000000000ffff
cases=(
	"marker nonce differs from nonce|$(envelope "$other_nonce" "$BRIEF")"
	"extra key|$(jq -nc --arg n "$NONCE" --arg b "$BRIEF" '{nonce: $n, brief: $b, extra: 1}')"
	"two lines|$(envelope "$NONCE" "$BRIEF")"$'\n'"$(envelope "$NONCE" "$BRIEF")"
	"nonce not 32 hex|$(envelope abc123 "<!-- loom-reviewer-brief nonce=abc123 -->")"
	"empty brief|$(envelope "$NONCE" "")"
	"not JSON|garbage"
	"marker not first line|$(envelope "$NONCE" $'## Title\n'"$MARKER")"
	"second loom marker line|$(envelope "$NONCE" "$BRIEF"$'\n<!-- loom-other nonce=1 -->')"
	"marker twice|$(envelope "$NONCE" "$BRIEF"$'\n'"$MARKER")"
)
for c in "${cases[@]}"; do
	set_reply "${c#*|}"
	[[ $(start gate loom-code-reviewer) == "$PREAMBLE" ]] || fail "8: ${c%%|*}: context changed"
	exit_ok "8: ${c%%|*}"
done
set_reply "$(envelope "$NONCE" "$BRIEF")"
[[ $(REVIEWER_EXIT=1 start gate loom-code-reviewer) == "$PREAMBLE" ]] || fail "8: a failing stub added a brief"
begin=$SECONDS
[[ $(REVIEWER_SLEEP=7 start gate loom-code-reviewer) == "$PREAMBLE" ]] || fail "8: a slow stub added a brief"
(($((SECONDS - begin)) <= 6)) || fail "8: a slow stub held the hook past the bound"

# 8b. A worker envelope is validated as strictly: its marker first, no other
# `<!-- loom-` line, so nothing in it reads as the reviewer brief's marker.
for bad in $'## Title\n'"$WORKER_BRIEF" "$WORKER_BRIEF"$'\n'"$MARKER"; do
	reset
	set_worker "$bad"
	spawn gate loom-software-engineer >/dev/null
	is_marker || fail "8b: a malformed worker brief was handed over: $bad"
done

# 9. reviewer-brief gets an empty stdin.
reset
set_reply "$(envelope "$NONCE" "$BRIEF")"
start gate loom-code-reviewer >/dev/null
[[ -e "$STDIN_LOG" && ! -s "$STDIN_LOG" ]] || fail "9: the stub received data on stdin"

# 10. An oversized brief is cut at a line boundary with a note, so the context
# never passes 10,000 bytes and the marker stays.
reset
big="$WORKER_BRIEF"
for _ in $(seq 1 400); do big="$big"$'\n'"- a retrieved line of knowledge for the worker brief"; done
set_worker "$big"
spawn gate loom-software-engineer >/dev/null
ctx=$(start gate loom-software-engineer)
(($(printf '%s' "$ctx" | wc -c) <= 10000)) || fail "10: the context passed 10,000 bytes"
[[ "$ctx" == *"brief was cut to fit the 10000-character hook context limit]" ]] || fail "10: the worker brief was not cut"
[[ $(count_marker "$ctx" worker) == 1 ]] || fail "10: the cut dropped the worker marker"
set_reply "$(envelope "$NONCE" "${big//loom-worker-brief nonce=$WORKER_NONCE/loom-reviewer-brief nonce=$NONCE}")"
ctx=$(start gate loom-code-reviewer)
(($(printf '%s' "$ctx" | wc -c) <= 10000)) || fail "10: the reviewer context passed 10,000 bytes"
[[ $(count_marker "$ctx" reviewer) == 1 && "$ctx" == *"hook context limit]" ]] || fail "10: the reviewer brief was not cut"

# 11. Concurrent starts of one key: one entry is delivered exactly once, two are
# delivered never, and nothing is left. The slow jq holds every start in the read
# of its claim, so a claim that reads before it takes the entry hands it out more
# than once, and a start that claims under ambiguity delivers one.
concurrent_starts() {
	local round="$1" k total=0
	for k in 1 2 3 4; do
		PATH_PREFIX="$SLOWBIN:" start gate loom-software-engineer parent turn-1 "r$round-$k" >"$d/c$k" &
	done
	wait
	for k in 1 2 3 4; do total=$((total + $(count_marker "$(<"$d/c$k")" worker))); done
	printf '%s' "$total"
}
for round in 1 2 3; do
	for pending in 1 2; do
		reset
		set_worker "$WORKER_BRIEF"
		for _ in $(seq 1 "$pending"); do spawn gate loom-software-engineer >/dev/null; done
		total=$(concurrent_starts "$round-$pending")
		[[ $total == $((pending == 1 ? 1 : 0)) ]] || fail "11: round $round, $pending pending: delivered $total times"
		[[ $(entries) == 0 ]] || fail "11: round $round, $pending pending: $(entries) entries left"
	done
done

# 12. A resumed agent (SubagentStart again for its agent_id) gets no context and
# leaves a pending entry to the agent it belongs to.
reset
set_worker "$WORKER_BRIEF"
spawn gate loom-software-engineer >/dev/null
[[ $(count_marker "$(start gate loom-software-engineer parent turn-1 resumed-1)" worker) == 1 ]] || fail "12: first start got no brief"
spawn gate loom-software-engineer >/dev/null
[[ -z $(start gate loom-software-engineer parent turn-1 resumed-1) ]] || fail "12: a resumed agent got its context again"
exit_ok "12 resumed"
[[ $(entries) == 1 ]] || fail "12: a resumed agent claimed a pending entry"
[[ $(count_marker "$(start gate loom-software-engineer)" worker) == 1 ]] || fail "12: the new agent lost its brief"
[[ $(start nogate loom-software-engineer parent turn-1 resumed-1) == "$PREAMBLE" ]] ||
	fail "12: outside a stage the preamble is sent on every start"

# 13. A refused spawn's leftover beside the marker of a spawn with no brief: the
# start delivers neither and removes both.
reset
entry 0 leftover
spawn gate loom-software-engineer >/dev/null
[[ $(entries) == 2 ]] || fail "13: the spawn with no brief left no marker entry"
[[ $(start gate loom-software-engineer) == "$PREAMBLE" ]] || fail "13: the leftover brief was delivered"
[[ $(entries) == 0 ]] || fail "13: the leftover and the marker were not removed"

# 14. A pending entry beside one another start is claiming is ambiguous: it is
# removed undelivered and the other start's claimed file is left to it.
reset
entry 0 pending
: >"$HANDOFF/$(date +%s)-$KEY-1-1.claimed-99999"
[[ $(start gate loom-software-engineer) == "$PREAMBLE" ]] || fail "14: an entry beside a claim was delivered"
[[ $(entries) == 1 && -e $(echo "$HANDOFF"/*.claimed-99999) ]] || fail "14: wrong files left: $(ls "$HANDOFF")"

# 15. A start that drops two entries renames both before deleting either: a start
# listing between its renames sees a claimed name and delivers nothing.
reset
rm -f "$d/mv-count" "$d/paused" "$d/go"
entry 0 first
entry 0 second
PATH_PREFIX="$PAUSEBIN:" start gate loom-software-engineer parent turn-1 drop-1 >"$d/drop" &
dropper=$!
for _ in $(seq 1 200); do [[ ! -e "$d/paused" ]] || break; sleep 0.05; done
[[ -e "$d/paused" ]] || fail "15: the dropping start never reached its second rename"
late=$(start gate loom-software-engineer parent turn-1 late-1)
: >"$d/go"
wait "$dropper"
[[ "$late" == "$PREAMBLE" ]] || fail "15: a start delivered an entry another start was dropping: $late"
[[ $(<"$d/drop") == "$PREAMBLE" ]] || fail "15: the dropping start delivered a brief"
[[ $(entries) == 0 ]] || fail "15: $(entries) entries left"

echo "PASS"
