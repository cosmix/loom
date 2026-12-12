# Brief: pressure-text

Stage `small-live-bugs` of `doc/plans/PLAN-loom-priority-fixes.md` (section "Stage: small-live-bugs", design S3, bug #3). Two literal edits in two markdown files; no other worker touches them.

## Rules you must follow (you read no CLAUDE.md and no skill)

- Never run git, never touch `.loom/`, `.claude/` or `.git/`. Edit only the two files below.
- Change nothing but the sentence named here. Keep every other byte, including line breaks and the other numbered items.
- No emoji, no mention of any AI.

## Files you own (write)

- `commands/pressure.md`
- `codex/skills/pressure/SKILL.md`

## Read-only

- The frozen contract `loom/tests/pressure_gate_policy_contracts.rs` (written by the contract session; read it first when present).
- `loom/src/plan/schema/validation_suite.rs` (`warn_full_suite_outside_integration_verify`): the live policy the sentence states.

## The edit

Each file has one line starting `4. VERIFICATION HONESTY.` It ends with this question, which is wrong (the validator warns on a full suite in a standard stage):

```text
Does every code stage run the repo's FULL canonical gate verbatim rather than a scoped subset?
```

Replace exactly that question, and nothing before it on the line, with these two sentences, byte for byte, the same in both files:

```text
Does each standard stage run scoped tests of the files it owns, with the one unfiltered full-suite run left to the integration-verify stage? A standard stage that runs the whole suite pays for it in every fix round, and `loom plan verify` warns on it.
```

## Steps

1. Edit `commands/pressure.md` line 16 as above.
2. Edit `codex/skills/pressure/SKILL.md` line 20 as above.
3. Check: `rg -n 'FULL canonical gate' commands/pressure.md codex/skills/pressure/SKILL.md` prints nothing; `rg -c 'Does each standard stage' commands/pressure.md codex/skills/pressure/SKILL.md` prints 1 for each file.

## Traps

- Both files must carry the identical sentence; the contract compares them.
- Do not add a sentence about exempting a plan with a single standard stage: the validator has no such exemption.

## Report

The two edited line numbers and the check output.
