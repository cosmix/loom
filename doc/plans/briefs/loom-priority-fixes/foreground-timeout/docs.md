# Brief: docs

> README hand-over: `README.md` is not in this stage's `files:`. Do not edit it. Where this brief names a README sentence, put the old and new text in your report instead; the plan's `knowledge-distill` stage applies every README sentence once all stages have merged.

Stage `foreground-timeout` of `doc/plans/PLAN-loom-priority-fixes.md`. The new key `pressure.step_timeout_secs` (default 1800, at least 1, user and project tier) bounds time without progress of a Claude or Codex step. You edit the sentences that this makes false or incomplete. You are a Codex unit (gpt-6.1-terra, effort medium): every edit is given.

Rules you must follow (you open no skills and no CLAUDE.md): no git commands, no `.loom/` paths, plain declarative prose, no mention of any AI system, no personal data or absolute paths, keep markdown tables aligned (pad cells so the pipes line up with the neighbouring rows), every fenced block has a language. Edit only the lines named below. Finish inside 1500 seconds.

## Files you own (write)

`README.md`, `doc/product/feat-planner/section_11.md`.

## Read-only

Everything else.

## Steps

1. `README.md`, the `loom pressure` paragraph that begins "`loom pressure` hardens a plan before you run it" (about line 670): after the sentence "Claude stays interactive and auto-closes when done; Codex runs from the repo root." add: "A Claude step or Codex review that shows no progress for `pressure.step_timeout_secs` seconds (default 1800; Claude transcript growth, Codex log growth and terminal input count as progress, so a session you are using is never stopped) is killed, the run exits non-zero, no `## Pressure tests` record is written, and running `loom pressure <plan>` again resumes." Keep the rest of the paragraph.
2. `README.md`, the config key table (about lines 905-935): insert after the `pressure.rounds` row the row `` | `pressure.step_timeout_secs`        | `1800`        | integer, at least 1                                                      | per key       | `` (match the column widths of the `pressure.rounds` row exactly).
3. `README.md`, the settings paragraph (about line 1032): "forty-three base configuration keys" becomes "forty-four"; "plus `pressure.rounds`," becomes "plus `pressure.rounds` and `pressure.step_timeout_secs`,".
4. `README.md` (about line 1043): "Forty of the forty-two keys have a project tier" becomes "Forty-one of the forty-three keys have a project tier". Before editing, read the sentence in context: if the surrounding text counts differently at HEAD (the numbers must stay consistent with each other and with step 3), raise each count by exactly one and say so in your report.
5. `README.md`, the `loom knowledge bootstrap` paragraph (about line 1355): after "...followed by an interactive foreground Claude session that writes knowledge only through `loom knowledge ...`," add "which is stopped, with no receipt written, when it shows no progress for `pressure.step_timeout_secs` seconds (default 1800)," and keep the rest of the sentence grammatical; read the full sentence first.
6. `doc/product/feat-planner/section_11.md`, the bullet "**A step fails**" (about line 170): append to it one sentence: "A step that shows no progress for `pressure.step_timeout_secs` (default 1800 seconds; transcript growth and bridge events count as progress, and a session waiting for a permission answer does not run the clock) fails the same way, with the reason \"the session made no progress for 30 minutes (pressure.step_timeout_secs); it was stopped\", and no record is written." (Use plain double quotes in the file, no backslashes.)

## Traps

- Do not edit any other README row, and do not reformat the table.
- The numbers in steps 3 and 4 must agree with the web settings page: the key is one more row in the `pressure` section.

## Check commands

```text
rg -n 'step_timeout_secs' README.md doc/product/feat-planner/section_11.md
```

## Report

Files changed; the line numbers you edited; any count in step 4 that differed at HEAD.
