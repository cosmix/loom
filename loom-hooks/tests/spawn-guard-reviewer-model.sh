#!/usr/bin/env bash
# spawn-guard.sh compares a loom-code-reviewer spawn with the model and effort
# printed by `loom hook reviewer-model`: a match passes with no rewrite, a
# difference is denied naming the values to re-issue with; a failing or
# malformed reply lets the call through with a warning; other agent types are
# untouched.
set -euo pipefail

unset LOOM_STAGE_ID LOOM_SESSION_ID LOOM_WORK_DIR LOOM_SESSION_TYPE LOOM_MAIN_AGENT_PID
d=$(mktemp -d "${TMPDIR:-/tmp}/spawn-reviewer.XXXXXX") && [[ -n "$d" ]]
d=$(cd "$d" && pwd -P)
trap 'rm -rf "$d"' EXIT

HOOK="$(cd "$(dirname "$0")/.." && pwd)/spawn-guard.sh"
HOME_DIR="$d/home"
CWD="$d/cwd"
STUB="$d/loom-stub"

fail() {
	echo "FAIL: $*" >&2
	exit 1
}

mkdir -p "$HOME_DIR/.claude/agents" "$CWD/.claude/agents" "$d/tmpdir"
printf -- '---\nname: loom-code-reviewer\nmodel: opus\neffort: high\n---\n' >"$CWD/.claude/agents/loom-code-reviewer.md"
printf -- '---\nname: other-agent\nmodel: haiku\n---\n' >"$CWD/.claude/agents/other-agent.md"

# set_stub <reviewer-model reply> <exit code>
set_stub() {
	cat >"$STUB" <<STUB_EOF
#!/usr/bin/env bash
if [[ "\$1 \$2" == "hook reviewer-model" ]]; then
	printf '%s\n' '$1'
	exit $2
fi
exit 1
STUB_EOF
	chmod +x "$STUB"
}

# spawn <agent-type> [model] [effort] - the hook's stdout, then "rc=<exit>" and
# its stderr on the following lines, for a spawn from $CWD.
spawn() {
	local payload
	payload=$(jq -nc --arg t "$1" --arg m "${2:-}" --arg e "${3:-}" \
		'{tool_name:"Task",tool_input:({subagent_type:$t,description:"d",prompt:"p"} + (if $m != "" then {model:$m} else {} end) + (if $e != "" then {effort:$e} else {} end))}')
	# The hook keeps the reviewer-model stderr in a TMPDIR file; with none it
	# falls back to /tmp, which a sandboxed caller may not be able to write.
	local rc=0
	(cd "$CWD" && printf '%s' "$payload" | env -i PATH="$PATH" HOME="$HOME_DIR" LOOM_BIN="$STUB" \
		TMPDIR="$d/tmpdir" bash "$HOOK" 2>"$d/stderr") >"$d/stdout" || rc=$?
	printf '%s\nrc=%s\n' "$(cat "$d/stdout")" "$rc"
}
rc_of() { sed -n 's/^rc=//p' <<<"$1"; }
field() { sed '/^rc=/d' <<<"$out" | jq -r "$1 // empty"; }
no_rewrite() { [[ -z $(field .hookSpecificOutput.updatedInput) ]] || fail "$1: the call was rewritten"; }

# The definition's model and effort equal the configured pair: allowed, call unchanged.
set_stub 'model=opus effort=high' 0
out=$(spawn loom-code-reviewer)
[[ $(rc_of "$out") == 0 ]] || fail "matching definition was refused"
no_rewrite "matching definition"
out=$(spawn loom-code-reviewer opus high)
[[ $(rc_of "$out") == 0 ]] || fail "matching explicit pair was refused"
no_rewrite "matching explicit pair"

# A model that differs is refused with the exact values; stdout carries no rewrite.
out=$(spawn loom-code-reviewer sonnet)
[[ $(rc_of "$out") == 2 ]] || fail "explicit sonnet was not refused"
grep -q "re-issue the spawn with model: opus and effort: high" "$d/stderr" || fail "refusal does not name the configured values"
grep -q "runs on model opus at effort high for this round (models.code_reviewer_\* config;" "$d/stderr" || fail "refusal text changed"
grep -q "models.standard_code_reviewer_model and models.standard_code_reviewer_effort" "$d/stderr" || fail "refusal omits the standard-stage keys"
no_rewrite "refused spawn"

# An effort that differs, or a configured pair the definition does not match, is refused too.
out=$(spawn loom-code-reviewer opus low)
[[ $(rc_of "$out") == 2 ]] || fail "explicit effort low was not refused"
set_stub 'model=sonnet effort=medium' 0
out=$(spawn loom-code-reviewer)
[[ $(rc_of "$out") == 2 ]] || fail "definition opus/high accepted against configured sonnet/medium"
grep -q "model: sonnet and effort: medium" "$d/stderr" || fail "refusal does not name sonnet/medium"
out=$(spawn loom-code-reviewer sonnet medium)
[[ $(rc_of "$out") == 0 ]] || fail "explicit pair matching the config was refused"

# An empty configured effort is not compared.
set_stub 'model=opus effort=' 0
out=$(spawn loom-code-reviewer opus low)
[[ $(rc_of "$out") == 0 ]] || fail "effort compared though the configured effort is empty"

# A failing or malformed delegate lets the call through with a warning, no rewrite.
set_stub 'garbage here' 0
out=$(spawn loom-code-reviewer)
[[ $(rc_of "$out") == 0 ]] || fail "malformed output refused the spawn"
no_rewrite "malformed output"
[[ $(field .hookSpecificOutput.additionalContext) == *"loom hook reviewer-model failed; loom-code-reviewer runs the model the call names, else its frontmatter model"* ]] || fail "malformed output warning missing"

set_stub 'model=opus effort=high' 1
out=$(spawn loom-code-reviewer sonnet)
[[ $(rc_of "$out") == 0 ]] || fail "non-zero exit refused the spawn"
no_rewrite "non-zero exit"
[[ $(field .hookSpecificOutput.additionalContext) == *"loom hook reviewer-model failed"*"models.code_reviewer_model"* ]] || fail "non-zero exit warning missing"

# stderr's first line reaches the warning with control characters stripped.
cat >"$STUB" <<'STUB_EOF'
#!/usr/bin/env bash
printf 'bad config\033[31m line\nsecond\n' >&2
exit 1
STUB_EOF
chmod +x "$STUB"
out=$(spawn loom-code-reviewer)
[[ $(field .hookSpecificOutput.additionalContext) == *"failed (bad config[31m line);"* ]] || fail "stderr not in warning"

# Another agent type is neither refused nor rewritten.
set_stub 'model=opus effort=high' 0
out=$(spawn other-agent)
[[ $(rc_of "$out") == 0 ]] || fail "non-reviewer agent was refused"
[[ -z "$(sed '/^rc=/d' <<<"$out")" ]] || fail "non-reviewer agent produced a rewrite"

echo "PASS"
