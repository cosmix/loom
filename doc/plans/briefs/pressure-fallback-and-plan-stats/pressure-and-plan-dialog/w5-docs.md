# W5: README and product specification

Read `common.md` in this directory first. Every edit below is settled; if a sentence to replace is not where this
brief says, stop and report it.

## Files you own

- `README.md`
- `doc/product/feat-planner/section_01.md`
- `doc/product/feat-planner/section_11.md`

Edit with the Edit tool. Change nothing else in any of the three. Keep each file's line wrapping style. Another
plan may have edited `section_11.md` since this brief was written: every edit below is found by its sentence,
never by a line number.

## README.md

1. In the paragraph that starts "Then read it yourself and check that it captured your intent", replace the sentence

   ```text
   Without the `codex` CLI, run `/pressure doc/plans/PLAN-<name>.md` inside a Claude Code session for a Claude-only pressure test.
   ```

   with

   ```text
   Without the `codex` CLI or its pressure skill, `loom pressure` runs the Claude review alone and says so.
   ```

2. In the prerequisites table, the `codex` CLI row: replace the purpose cell text
   "the codex implementer lane and `loom pressure`" with
   "the codex implementer lane and the second review of `loom pressure`". Keep the column alignment.

3. In the paragraph that starts "`loom pressure` hardens a plan before you run it", replace the sentence

   ```text
   Requires both the `claude` and `codex` CLIs on PATH.
   ```

   with

   ```text
   Requires the `claude` CLI on PATH. When the `codex` CLI or its pressure skill (`~/.codex/skills/pressure/`) is missing, the run is Claude-only: each round is `/pressure` alone, no `/address` runs, and the terminal, the dry run and the record say so. When Codex runs but leaves no review, for example because its model is unavailable to the account, that round's `/address` is skipped and the record names the round.
   ```

4. In the paragraph that starts "When the codex model is unavailable to the account", replace the sentence

   ```text
   When every model in the family is unavailable the run fails and shows the codex error.
   ```

   with

   ```text
   When no model in the family is available, the terminal names the model, the round continues without a Codex review and its `/address` is skipped.
   ```

5. In the paragraph that starts "A run that finishes all its rounds appends one line", add after its first sentence:

   ```text
   A Claude-only run records `Claude review only (Codex not installed)` in place of the Codex model.
   ```

## doc/product/feat-planner/section_11.md

1. Under "### Where it is offered", in the list after "The offer is disabled, with the reason, when:", delete the
   whole first bullet (it starts "the `codex` CLI is missing" and ends with the sentence in parentheses that starts
   "(My call: a Claude-only test"). After the list add this paragraph:

   ```text
   A missing `codex` CLI (`find_codex_path`, `loom/src/codex.rs`) or a missing Codex `pressure` skill under
   `$CODEX_HOME/skills/pressure/` (default `~/.codex`) does not disable the offer. The run is then the Claude review
   only: each round is Claude `/pressure` alone, with no Codex step and no `/address`, and its record line reads
   "Claude review only (Codex not installed)". `loom pressure` does the same in the terminal.
   ```

2. Under "### The dialog", after the paragraph that describes the dashed "Each round, N times" frame, add:

   ```text
   When Codex is missing, the dialog says why and adds "This run is the Claude review only: no second review and no
   address step."; the Second review and Address nodes are drawn as steps that will not run, and Start stays enabled.
   ```

3. In the bullet that describes the Codex step ("the Codex step is one status item"), add at its end:

   ```text
   When Codex leaves no review, the round's `/address` does not run and its row reads "Skipped: Codex wrote no review".
   ```

4. Under "### How the server runs it", after the paragraph that ends "(My call: one pipeline, so the app and the
   terminal cannot drift.)", add this paragraph:

   ```text
   Without Codex a round is the report deletion and Claude `/pressure` alone. With Codex, `/address` runs only when
   the round's review exists and holds text; otherwise that step is skipped and the run goes on.
   ```

5. Under "**The line.**", replace the last bullet of the list, which reads

   ```text
   - the outcome: `review addressed` when every round's Codex report existed when its `/address` ran;
     otherwise `Codex review missing in round <k>` (comma-separated when several), since `/address`
     changes nothing without a report (`commands/address.md:8`) and that round's only review was
     Claude's.
   ```

   with

   ```text
   - the outcome: `review addressed` when every round's Codex review existed, with text in it, when its
     `/address` was due; otherwise `Codex review missing in round <k>` (comma-separated when several):
     that round's `/address` did not run and its only review was Claude's.

   A run without Codex writes `- <date>: Claude <model>; <n> round(s), Claude review only (Codex not installed)`:
   no Codex model and no outcome.
   ```

## doc/product/feat-planner/section_01.md

All three edits are in the passage that starts "When a pressure run completes".

1. Replace `When a pressure run completes (both reviews and the address step), the` with
   `When a pressure run completes, the`.

2. In the fenced block under it, after the line that starts `- 2026-11-02: Claude opus, Codex gpt-6-sol;`, add the
   line

   ```text
   - 2026-11-09: Claude opus; 1 round, Claude review only (Codex not installed)
   ```

3. Replace `the Codex model that ran after any fallback, the` with
   `the Codex model that ran after any fallback (a run without Codex names none and says so), the`.

## Check before reporting

```bash
web/node_modules/.bin/markdownlint-cli2 README.md doc/product/feat-planner/section_01.md doc/product/feat-planner/section_11.md
```

## Report

The edits made, and any sentence this brief names that you did not find.
