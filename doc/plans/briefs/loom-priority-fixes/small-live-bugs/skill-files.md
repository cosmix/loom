# Brief: skill-files

Stage `small-live-bugs` of `doc/plans/PLAN-loom-priority-fixes.md` (section "Stage: small-live-bugs", design S2, bug #14). Two other workers run beside you in other files (cache names in `loom/src/verify/**`, two prompt files); you share no file with them.

Problem: `loom-hooks/worktree-file-guard.sh` exempts from containment only `<root>/<name>/SKILL.md` for Read, Glob and Grep (function `is_skill_md_path`, called near the end of the file). Every `<skill>/references/*.md` and `<skill>/scripts/*` read from a stage worktree exits 2. Fix: admit any uid-owned, single-link, regular, non-symlink file under `<root>/<name>/`, in the existing hook, in shell. No Rust port, no new hook.

## Files you own (write)

- `loom-hooks/worktree-file-guard.sh`
- `loom-hooks/tests/worktree-file-guard-skill-files.sh` (new)
- `loom-hooks/tests/worktree-file-guard-scratchpad.sh`
- `loom-hooks/tests/run-all.sh` (one added `run_test` line)

## Read-only

- Frozen contract `loom/tests/skill_reference_read_contracts.rs` (contract session; read it first when present: it runs the real hook against a fixture and fixes the observable behaviour).
- `loom-hooks/tests/worktree-file-guard-harness-output.sh` (the model for the new script), `loom-hooks/tests/_fixture_base.sh`, `loom-hooks/_read_discipline.sh` (`_loom_is_skill_md_path` keeps its looser glob: it gates a warning, leave it).

## Interfaces pinned

- `allow_skill_file <resolved-path>` replaces `is_skill_md_path`, same call site: `case "$TOOL_NAME" in Read | Glob | Grep) if allow_skill_file "$RESOLVED_PATH"; then exit 0; fi ;; esac`. Write, Edit, MultiEdit and NotebookEdit never reach it.
- Roots, unchanged: `$HOME/.claude/loom-skill-catalog` and `$HOME/.claude/skills`; an unset HOME disables the exemption.
- Rule, per root: `canon_root=$(canonical_existing "$raw_root")`, non-empty; `owned_by_uid "$canon_root"`; `[[ "$path" == "$canon_root"/*/* ]]`; `rest=${path#"$canon_root"/}`; `name=${rest%%/*}`; `sub=${rest#*/}`; skip an empty, `.` or `..` name; return 0 when `owned_plain_file "$canon_root/$name" "$sub"` succeeds. `owned_plain_file` (defined earlier in the hook, used by `allow_tool_results`) is the whole ownership rule: every component uid-owned and not a symlink, no empty, `.` or `..` component, intermediate components directories, the target a regular file with link count 1. A directory target fails its `-f`, so Glob and Grep reach files only.
- Behaviour changes beyond the finding, both intended: `SKILL.md` is now owner-checked, and `<root>/a/b/SKILL.md` is readable (a file under skill `a`). `<root>/SKILL.md` (no skill component) stays blocked.

## Steps

1. Rewrite the hook: replace the function and rewrite the comment block above it to the new rule (which roots, which tools, what must hold, why the path tested is the canonical `RESOLVED_PATH` and why a symlink leaf never reaches it). Keep the file under 400 lines. Acceptance: `bash -n loom-hooks/worktree-file-guard.sh`; `bash scripts/check-hook-syntax.sh`.
2. Write `worktree-file-guard-skill-files.sh` from `worktree-file-guard-harness-output.sh`: same header discipline (`set -euo pipefail`, `SCRIPT_DIR`, `HOOK`, `source "$SCRIPT_DIR/_fixture_base.sh"`, `TMP=$(mktemp -d "$(fixture_base)/loom-skill-files.XXXXXX")` then physical `pwd -P`, cleanup trap, `fail`, `run_hook`/`expect_allowed`/`expect_blocked` with `env -i PATH=... HOME=...`, the `LOOM_HOOK_TEST_BSD` shim handling). It must not depend on the harness's per-uid temp root and must not call the `loom` binary: it has to pass in loom's confined criteria runner. Fixture HOME holds `.claude/skills/demo/{SKILL.md,references/x.md,references/deep/y.md,scripts/run.sh}`, `.claude/loom-skill-catalog/bar/{SKILL.md,references/z.md}`, a sibling `.claude/sibling/foo/x.md`, another HOME with `.claude/skills/foo/x.md`, a hard link to a skill file, a symlink leaf to a file outside, a symlinked directory `demo/linked -> outside`, and `<root>/SKILL.md`. Cases (rule tag on the first stderr line as the harness-output script asserts it):
   - allowed: Read of `SKILL.md`, `references/x.md`, `references/deep/y.md`, `scripts/run.sh` in both roots; Grep and Glob with the file path as `path`; `skills/a/b/SKILL.md` (moved here from the scratchpad script, now allowed).
   - blocked: Write, Edit, MultiEdit of `references/x.md`; Read of the `references` directory, Glob and Grep of a directory; Read of a symlink leaf (`symlink-leaf`); Read below the symlinked directory; `demo/references/../../../outside.md` and `demo/./references/x.md` lexical forms; the hard-linked file; the sibling root; the other HOME's skills; `<root>/SKILL.md` with no skill component; a file whose owner the `stat` stub reports as another uid (copy the shim technique of the harness-output script, section 3); an unset-HOME run (`env -i` without HOME).
   - a block lands in the stage block ledger like the harness-output script's section 4 (optional: one case).
   Acceptance: `bash loom-hooks/tests/worktree-file-guard-skill-files.sh` prints `PASS`, also with `LOOM_HOOK_TEST_BSD=1`.
3. `worktree-file-guard-scratchpad.sh`: delete section 5 and its fixtures (`SKILLS` and the four `expect_*` lines plus the `mkdir`/`printf` loop); the cases now live in the new script. Update the header comment only if it names skills. Acceptance: `bash loom-hooks/tests/worktree-file-guard-scratchpad.sh` prints `PASS`.
4. `run-all.sh`: add after the scratchpad line: `run_test "worktree-file-guard: skill files are readable, links, directories and escapes are not" "$SCRIPT_DIR/worktree-file-guard-skill-files.sh"`. The other test scripts are mode 0644 and run through `bash <path>`; do the same.

## Patterns

- `owned_plain_file` and `allow_tool_results` in the hook itself: copy their style, and their `local` variable discipline.
- Not to copy: `is_skill_md_path`'s `name != */*` single-component rule (it is what blocks `references`).

## Traps

- Bash 3.2 (macOS): no `${var,,}`, no associative arrays, no `mapfile`, no `[[ -v ]]`. BSD tools: `stat -c` fails and `stat -f` is the fallback the helpers already use; do not add `readlink -f` or GNU-only flags; do not call `stat` yourself, use `owned_by_uid`.
- `set -euo pipefail` is on: a failing `[[ ]]` inside a function used in `if` is fine, a bare failing command is not.
- Never run `bash loom-hooks/tests/run-all.sh`: it runs every hook test, takes minutes and is refused in loom's confined runner. Run only the focused scripts above.
- Never `git add`, `git commit`, `loom stage commit`.

## Check commands

```bash
bash -n loom-hooks/worktree-file-guard.sh
bash scripts/check-hook-syntax.sh
bash loom-hooks/tests/worktree-file-guard-skill-files.sh
LOOM_HOOK_TEST_BSD=1 bash loom-hooks/tests/worktree-file-guard-skill-files.sh
bash loom-hooks/tests/worktree-file-guard-scratchpad.sh
bash loom-hooks/tests/worktree-file-guard-harness-output.sh
```

## Report

Files changed; the line count of the hook; the output of each check command; whether the new script needed anything beyond `bash`, `jq`, `python3` and `mktemp` (report it if it did); surprises; anything unresolved.
