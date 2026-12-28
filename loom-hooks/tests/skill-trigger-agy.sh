#!/usr/bin/env bash
# skill-trigger.sh --agy reads the tree under ~/.gemini/config, names resident
# and catalogued SKILL.md paths there, and is silent in a forwarded worker.
set -euo pipefail
HOOK_DIR="$(cd "$(dirname "$0")/.." && pwd)"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
unset LOOM_CODEX_FORWARD LOOM_WORK_DIR LOOM_STAGE_ID LOOM_SESSION_ID
export HOME="$TMP/home"
export LOOM_BIN="$TMP/bin/loom"
mkdir -p "$TMP/bin" "$TMP/repo"
printf '#!/usr/bin/env bash\nexit 0\n' >"$LOOM_BIN"
chmod +x "$LOOM_BIN"
GEMINI="$HOME/.gemini"
INSTALLED="$GEMINI/config/hooks/loom"
mkdir -p "$INSTALLED" "$GEMINI/config/skills/loom-resident" \
	"$GEMINI/loom-skill-catalog/loom-catalogued"
cp "$HOOK_DIR/skill-trigger.sh" "$HOOK_DIR/_bounded_input.py" "$HOOK_DIR/_skill_tokens.py" "$INSTALLED/"
printf '%s\n' '{"fixture phrase":["loom-resident","loom-catalogued"]}' >"$INSTALLED/skill-keywords.json"
printf '%s\n' '# Fixture skill' >"$GEMINI/config/skills/loom-resident/SKILL.md"
printf '%s\n' '# Fixture skill' >"$GEMINI/loom-skill-catalog/loom-catalogued/SKILL.md"
cd "$TMP/repo"
INPUT='{"prompt":"fixture phrase","session_id":"agy-test"}'
CTX=$(printf '%s' "$INPUT" | python3 "$INSTALLED/skill-trigger.sh" --agy |
	jq -r '.hookSpecificOutput.additionalContext')
[[ "$CTX" == *"/.gemini/config/skills/loom-resident/SKILL.md"* ]]
[[ "$CTX" == *"/.gemini/loom-skill-catalog/loom-catalogued/SKILL.md"* ]]
FORWARDED=$(printf '%s' "$INPUT" | LOOM_CODEX_FORWARD=1 python3 "$INSTALLED/skill-trigger.sh" --agy 2>&1)
[[ -z "$FORWARDED" ]]
printf '%s\n' PASS
