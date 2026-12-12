# Brief: shell-hooks

Stage `dead-hooks-removal` of `doc/plans/PLAN-loom-priority-fixes.md`. Read `doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/stage.md` Design items 8, 9 and 10 and the INVARIANTS line first. You remove two invisible notices from `post-tool-use.sh`, gate the two subprocesses of `skill-trigger.sh` and fix its ordering defect with a test that fails at HEAD (Design 9), make a single word stop qualifying a skill and turn the hint into one line with the installed path (Design 10), delete the tests of the removed hooks, and fix the test runner, the syntax check and the comments that named the removed scripts. You are a `loom-software-engineer` because the proof is running the hook scripts under macOS Bash 3.2 rules and iterating.

Owner decision you must respect: the skills mechanism stays whole. `skill-trigger.sh` stays registered and keeps its thresholds, stopwords, roots and Codex forward rule; its scorer, ranking qualification and rendering change only as Design 9 and 10 say; `_skill_tokens.py`, `_bounded_input.py`, `tests/bounded-stdin.py` and the Python handling of `scripts/check-hook-syntax.sh` stay. The skills' trigger frontmatter is purged by the sibling row `trigger-purge`; never edit a `skills/` file.

## Files you own (write)

`loom-hooks/post-tool-use.sh`, `loom-hooks/skill-trigger.sh` (Design items 9 and 10 only), `loom-hooks/tests/skill-trigger-forward.sh` (fixture key only), `loom-hooks/_common.sh` (comment), `loom-hooks/stage-terminal-guard.sh` (comments), `loom-hooks/tests/run-all.sh`, `loom-hooks/tests/worktree-guards-inherited-env.sh`, `scripts/check-hook-syntax.sh`, new `loom-hooks/tests/skill-trigger-ledger-order.sh`, and delete: `loom-hooks/tests/commit-guard-contract-session.sh`, `commit-guard-memory-reminder.sh`, `commit-guard-nested-worktree.sh`, `commit-guard-sigpipe-many-dirty-files.sh`, `learning-validator-stage-journal.sh`, `post-tool-use-large-output-notice.sh`, `post-tool-use-commit-reminder-tokenized.sh`.

## Read-only

`loom-hooks/credential-guard.sh` (another stage owns it), `loom-hooks/user-prompt-context.sh` (its comment naming `skill-trigger.sh` stays true), `loom-hooks/codex-apply-patch.sh` and `tests/codex-apply-patch.sh` (untouched: the `post` branch stays), `loom-hooks/loom-relay-stop.sh`, `loom-hooks/read-guard.sh`, `_read_ledger.sh`, `_read_discipline.sh` (stay), the `loom-hooks/tests/post-tool-use-*-record.sh` tests (they stub `loom context record-edit` to assert it is never called; they stay valid). The frozen contract `loom/tests/skill_trigger_precision_contracts.rs` (never edit it; it needs the compiled library and the purged skills, so the main agent runs it after phase 1), every `skills/` file, and the integration tests `loom/tests/integration/hooks_skill_*.rs` (`pin-convergence-integration` owns their edits). `_skill_tokens.py`, `keyword_index.rs` and the index format are unchanged. Rust files belong to other rows; `commit-guard.sh` and `learning-validator.sh` are deleted by the registry-core row.

## Steps

1. `post-tool-use.sh`: delete `LOOM_BIGOUT_THRESHOLD_CHARS` and `LOOM_BIGOUT_MAX_NOTICES`, `_loom_bash_output_size`, `_loom_bash_output_notice`, its call and its comment, the POST-COMMIT block with `remind_memory_capture`, and `source _git-command.sh` if `rg -n 'strip_embedded_content|loom_tokenize_command|_git-command' loom-hooks/post-tool-use.sh` shows nothing else uses it. Keep `_read_ledger.sh` and `_read_discipline.sh` sourcing and `_loom_main_edit_advisory` unchanged. Keep the file Bash 3.2 clean (no associative arrays, `mapfile`, `${v,,}`).
2. Write `loom-hooks/tests/skill-trigger-ledger-order.sh` first and run it against the unchanged hook: it must fail. The cases (Design item 9): a prompt with no keyword hit prints nothing and spawns neither subprocess (a stub `_read_discipline.sh` beside the copied hook touches a marker file when sourced; the stub `LOOM_BIN` touches a second marker file); the prompt `fixture phrase` prints the suggestion, runs both subprocesses and records it in the ledger; the same prompt again prints nothing; with the stub's `_loom_ledger_file` printing the bytes `\377\376`, the matching prompt exits 0 and still prints the suggestion. The fixture index key is the phrase `fixture phrase` (a single word scores 1 and no longer qualifies). Copy `skill-trigger.sh`, `_bounded_input.py` and `_skill_tokens.py` into a `mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"` directory (never a bare `mktemp -d`), set `HOME` to a temp directory holding `.claude/hooks/loom/skill-keywords.json` and `.claude/skills/loom-fixture/SKILL.md`, unset `LOOM_CODEX_FORWARD LOOM_WORK_DIR LOOM_STAGE_ID LOOM_SESSION_ID LOOM_SKILL_DEBUG`, and read output with `jq`. It must not need the loom binary, `ps` or network. A reference version is quoted under "Reference test" below; adapt its style to the neighbouring tests.
3. `skill-trigger.sh` `main` (Design 9): directly after `scores, matched = _score_keywords(...)` add `if not scores:` / `return`; directly after `top = _rank(scores, matched, keyword_scores)` add `if not top:` / `return`. In `_ledger_path`, the `except` becomes `except (OSError, ValueError, subprocess.SubprocessError):`. Rerun the new test (passes). In `tests/skill-trigger-forward.sh` change the fixture index to `{"fixture phrase":["loom-fixture"]}` and the prompt (`INPUT`) to `fixture phrase`; run it (passes).
3b. Precision and output, in `skill-trigger.sh` (Design 10). Read the contract file `loom/tests/skill_trigger_precision_contracts.rs` and the pinned-test table of `stage.md` first for the prompts and the line format they expect. (1) `_score_keywords`: `weight = 2 if " " in token else 1`. (2) `_rank`: a skill qualifies when `keyword_scores.get(name, 0) >= MIN_SCORE` or `_name_hit_with_own_marker(name, matched)`, a new helper returning true when the skill has a `repo:` entry in `matched` and some other matched token satisfies `_is_name_match(token, name)`; update the `_rank` and module docstrings (a repo marker never qualifies a skill by itself: it counts only beside that skill's own name-matching hit). (3) `_render_one(skill, matched, roots)` returns `  - <skill> (matched: <sorted first four tokens joined by ", ">) -- <json.dumps(path)>` or `None` when `_locate_skill_md` finds nothing, for Claude and Codex alike; `_render` joins the lines under the unchanged header (`SKILL MATCH: skills matching this request (keyword hits shown; repo: markers are context, not a reason to load).`). Delete what the output no longer uses: the Codex `in full` and `if the task touches` forms, `_has_high_confidence_keyword_match`, `_repo_kind`, `_parse_description`, the catalogued flag (`_locate_skill_md` returns the path or `None`; fix its callers, including `_add_project_matches`), the loader line, the combined line, the `/<skill>` form, the `keyword_scores` parameters of `_render` and `_render_one` (`main` still computes `keyword_scores` for `_rank`). (4) Do not touch `STOPWORDS`, `MIN_SCORE`, `_is_name_match`, `_skill_tokens.py` or any Rust file. The file shrinks; keep it under 400 lines.
3c. Prove it without cargo and without the purge (the sibling row purges the skills in parallel). If `test -x loom/target/debug/loom`, or the installed `loom` runs `loom skill-index`: build the real index in a temp `HOME` (copy `skills/loom-*/SKILL.md` into `$HOME/.claude/loom-skill-catalog/<name>/SKILL.md`, run `HOME=<temp> loom skill-index`), install the hook and its helpers (`_skill_tokens.py`, `_bounded_input.py`, `_read_discipline.sh`, `_read_ledger.sh`) under `$HOME/.claude/hooks/loom/`, and run the hook with `LOOM_BIN` set to that binary on: `search`, `testing`, `kubernetes` (each prints nothing), `add structured logging when a worker exits unexpectedly` (one line naming `loom-logging-observability` and its `SKILL.md` path), `docker` in an empty cwd (nothing) and in a cwd holding an empty `Dockerfile` (one `loom-docker` line), `stage` in a cwd holding `.github/workflows/ci.yml` (nothing), and the same with `--codex` (the line holds the `.codex` path only when a `.codex` tree was built; otherwise skip the Codex run). Never build the binary; when none is available, say so in the report. Do not edit `hooks_skill_*.rs`: `pin-convergence-integration` owns the pins this breaks, and the main agent runs the cargo contract.
4. Delete the seven test files; remove their `run_test` lines from `tests/run-all.sh`; add one `run_test` line for `skill-trigger-ledger-order.sh` beside the `skill-trigger-forward.sh` line.
5. `tests/worktree-guards-inherited-env.sh`: remove the `commit-guard.sh` cases (header comment, the two `run commit-guard.sh` calls and their asserts, about lines 59-60 and 69-70); keep the others. This script uses the prebuilt `loom/target/debug/loom` and prints a skip and exits 0 when it is missing; do not run it unless that binary exists (`test -x loom/target/debug/loom`), and never build it.
6. `scripts/check-hook-syntax.sh`: keep its Python handling. Add one check: every file named as `$SCRIPT_DIR/<name>` in a `run_test` line of `loom-hooks/tests/run-all.sh` exists; a missing file prints its name and fails the script. Bash 3.2 compatible, no pipelines that hide the exit code.
7. Comments: `stage-terminal-guard.sh` (lines ~6, ~20) name `loom-relay-stop.sh` instead of `commit-guard.sh`; `_common.sh` (~58) loses the `commit-guard.sh` name.

## Check commands (run all; none builds the binary; all use TMPDIR)

```bash
bash scripts/check-hook-syntax.sh
bash loom-hooks/tests/skill-trigger-ledger-order.sh
bash loom-hooks/tests/skill-trigger-forward.sh
bash loom-hooks/tests/bounded-stdin.sh
bash loom-hooks/tests/post-tool-use-main-edit-advisory.sh
bash loom-hooks/tests/post-tool-use-empty-output.sh
bash loom-hooks/tests/post-tool-use-tool-event.sh
bash loom-hooks/tests/post-tool-use-ceiling-warn-once.sh
bash loom-hooks/tests/loom-relay-stop.sh
bash loom-hooks/tests/stage-terminal-guard.sh
bash loom-hooks/tests/codex-apply-patch.sh
rg -n -e remind_memory_capture -e 'POST-COMMIT REMINDER' -e _loom_bash_output_notice loom-hooks
```

The last command must print nothing. Never run `loom-hooks/tests/run-all.sh`.

## Traps

- The syntax check fails while a deleted test is still named in `run-all.sh`: do step 4 before running it.
- `post-tool-use.sh` under `set -u`: removing a variable's definition can leave a later use unbound; `rg` each deleted name afterwards.
- In the test, `printf '\377\376\n'` must reach the stub file with single backslashes; check the stub's bytes with `od -c` once.
- Search the tree with `rg`; inside the hook test scripts, `grep -q` is what the neighbouring tests use and is fine. Edit with the edit tool, not `sed`.

## Reference test

```bash
#!/usr/bin/env bash
# skill-trigger.sh spawns loom hook project-types only after a keyword hit and
# asks the read-discipline library for its ledger path only when a skill
# qualifies; a failing ledger lookup never suppresses a match.
set -euo pipefail
SRC="${HOOK_SRC:-$(cd "$(dirname "$0")/.." && pwd)}"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
for f in skill-trigger.sh _bounded_input.py _skill_tokens.py; do cp "$SRC/$f" "$TMP/$f"; done
HOOK="$TMP/skill-trigger.sh"
unset LOOM_CODEX_FORWARD LOOM_WORK_DIR LOOM_STAGE_ID LOOM_SESSION_ID LOOM_SKILL_DEBUG
export HOME="$TMP/home" LOOM_BIN="$TMP/bin/loom" MARK="$TMP/ledger-called" MARK_PT="$TMP/project-types-called" LEDGER="$TMP/ledger/skills"
mkdir -p "$TMP/bin" "$TMP/repo" "$HOME/.claude/hooks/loom" "$HOME/.claude/skills/loom-fixture"
printf '#!/usr/bin/env bash\n: >"$MARK_PT"\nexit 0\n' >"$LOOM_BIN"
chmod +x "$LOOM_BIN"
printf '%s\n' '{"fixture phrase":["loom-fixture"]}' >"$HOME/.claude/hooks/loom/skill-keywords.json"
printf '%s\n' '# Fixture skill' >"$HOME/.claude/skills/loom-fixture/SKILL.md"
stub_library() { # $1: body of _loom_ledger_file
	printf ': >"$MARK"\n_loom_ledger_file() { %s; }\n' "$1" >"$TMP/_read_discipline.sh"
}
run_hook() { printf '{"prompt":"%s","session_id":"order-test"}' "$1" | python3 "$HOOK"; }
cd "$TMP/repo"

stub_library 'printf "%s\n" "$LEDGER"'
OUT=$(run_hook "unrelated words only")
[[ -z "$OUT" ]] || { echo "FAIL: output for a prompt with no match"; exit 1; }
[[ ! -e "$MARK" ]] || { echo "FAIL: ledger helper spawned with no skill to record"; exit 1; }
[[ ! -e "$MARK_PT" ]] || { echo "FAIL: project-types spawned with no keyword hit"; exit 1; }

OUT=$(run_hook "fixture phrase")
[[ -e "$MARK_PT" && -e "$MARK" ]] || { echo "FAIL: a matching prompt skipped a subprocess it needs"; exit 1; }
printf '%s' "$OUT" | jq -e '.hookSpecificOutput.additionalContext | contains("loom-fixture")' >/dev/null ||
	{ echo "FAIL: no suggestion for a matching prompt"; exit 1; }
grep -q '^loom-fixture	' "$LEDGER" || { echo "FAIL: suggestion not recorded in the ledger"; exit 1; }
OUT=$(run_hook "fixture phrase")
[[ -z "$OUT" ]] || { echo "FAIL: a recorded suggestion was repeated"; exit 1; }

rm -f "$LEDGER"
stub_library "printf '\377\376\n'"
OUT=$(run_hook "fixture phrase" 2>"$TMP/err") || { echo "FAIL: hook exited non-zero on a bad ledger path"; cat "$TMP/err"; exit 1; }
printf '%s' "$OUT" | jq -e '.hookSpecificOutput.additionalContext | contains("loom-fixture")' >/dev/null ||
	{ echo "FAIL: a failed ledger lookup suppressed the suggestion"; exit 1; }
printf '%s\n' PASS
```

`HOOK_SRC` exists only so the author could point it at a patched copy; drop it and read the hooks from `$(dirname "$0")/..`.

## Report

Files changed or deleted, each check command's exit code, the 3c output per prompt (skill and path, or silent), the new test's result against the unchanged hook (must be a failure, with its message), and any other script that still names a removed hook (path:line).
