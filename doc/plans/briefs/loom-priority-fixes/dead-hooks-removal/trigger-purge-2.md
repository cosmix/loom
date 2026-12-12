# Brief: trigger-purge-2

Stage `dead-hooks-removal` of `doc/plans/PLAN-loom-priority-fixes.md`. Read `doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/stage.md` Design item 10 first. You are a Codex terra unit: the list below is settled and every decision is made. You delete 59 list items from the YAML frontmatter of 13 skill files (a quarter of the purge; three sibling units do the other files in parallel). Nothing else.

Rules you must follow (you open no other instructions): finish inside 1500 seconds; run no git command; touch nothing under `.loom/`; edit only the files in the table; write no new file inside the repository; no comments or notes in any file; keep every other byte of every file as it is.

## Why

`skills/*/SKILL.md` frontmatter holds a `triggers:` list that `loom skill-index` turns into the keyword index read by the prompt hook `loom-hooks/skill-trigger.sh`. Ordinary engineering words in those lists (`search`, `testing`, `commit`, `try`) make unrelated prompts suggest a skill. The words below are removed from the one list they sit in; a skill stays reachable through its phrases and its domain words.

## Files you own (write)

The 13 files of the table, nothing else.

## Read-only

Everything else, including `skills/core-skills.txt`, the skill bodies and the other frontmatter fields (`description`, `trigger-keywords`, `keywords`).

## The edit

In each listed file, inside the YAML frontmatter between the first two `---` lines, in the list under `triggers:`, delete every whole line that is a list item equal to one of the listed words. A list item looks like `  - word`; compare ignoring case and ignoring surrounding quotes (`  - DRY`, `  - String`, `  - POST` count; they are deleted). Delete only the line itself; leave blank lines, indentation of neighbours and the file's line endings alone.

Never delete: a list item with more than one word (`full-text search`, `git branch`, `sequence diagram`), an item that merely contains the word, a line outside the `triggers:` list, a line in the body after the closing `---`.

Every listed word appears exactly once as a list item in its file. If one is missing or appears twice, change nothing for that word and name it in your report.

## The list (file | words to delete)

| File | Words |
| --- | --- |
| `skills/loom-debugging/SKILL.md` | broken, diagnose, diagnosis, failing, investigate, regression, unexpected, why |
| `skills/loom-dependency-scan/SKILL.md` | safety |
| `skills/loom-diagramming/SKILL.md` | chart, diagram, draw, flow |
| `skills/loom-docker/SKILL.md` | cache, environment, network, orchestration, port, tag |
| `skills/loom-documentation/SKILL.md` | documentation, guide, reference, tutorial |
| `skills/loom-elixir/SKILL.md` | ex, hex, mix |
| `skills/loom-error-handling/SKILL.md` | catch, fallback, raise, recover, retry, throw, try |
| `skills/loom-event-driven/SKILL.md` | message, orchestration |
| `skills/loom-feature-flags/SKILL.md` | experiment, split |
| `skills/loom-fluxcd/SKILL.md` | flux |
| `skills/loom-frontend-design/SKILL.md` | redesign, restyle, styling |
| `skills/loom-git-workflow/SKILL.md` | branch, checkout, clone, commit, conflict, fetch, history, merge, remote, reset, revert, switch |
| `skills/loom-grafana/SKILL.md` | dashboard, panel, row, table, template, variable |

Total: 59 items in 13 files.

## Steps

1. Before editing, copy the 13 files to a scratch directory outside the repository (`${TMPDIR:-/tmp}/trigger-purge-before/<skill-directory-name>.md`).
2. Write a throwaway script outside the repository (for example `${TMPDIR:-/tmp}/trigger-purge-2.py`) that holds the table, deletes the matching lines as described and prints each file with the count of lines it removed. Run it once. Do not commit or keep it in the repository.
3. Verify with a second throwaway script, `${TMPDIR:-/tmp}/trigger-purge-2-verify.py`: for each file, the set of lines missing from the new file compared with the saved copy equals exactly the expected list items, no line was added or changed, and the total of removed lines is 59. A word still present as a list item in its file, or a count other than 59, is a failure you fix before reporting.

## Check commands

```bash
python3 "${TMPDIR:-/tmp}/trigger-purge-2-verify.py"
rg -n -x -i -e '  - (search|testing|documentation|caching|logging|refactor|diagram|draw|retry|conflict|wiring|flux)' skills/loom-debugging/SKILL.md skills/loom-dependency-scan/SKILL.md skills/loom-diagramming/SKILL.md skills/loom-docker/SKILL.md skills/loom-documentation/SKILL.md skills/loom-elixir/SKILL.md skills/loom-error-handling/SKILL.md skills/loom-event-driven/SKILL.md skills/loom-feature-flags/SKILL.md skills/loom-fluxcd/SKILL.md skills/loom-frontend-design/SKILL.md skills/loom-git-workflow/SKILL.md skills/loom-grafana/SKILL.md
```

The first prints the per-file counts and `total 59`. The second prints nothing. Do not run cargo or the loom binary; the main agent builds the real index and runs the contract after your row returns.

## Traps

- Several words sit in more than one file (`retry` in three, `merge` in two): delete the item in each file the table names, not elsewhere.
- Case variants are real (`DRY`, `SOLID`, `EXPLAIN`, `POST`, `PUT`, `PATCH`, `REST`, `STRIDE`, `String`).
- The skills `loom-search` and `loom-testing` keep their other triggers (`full-text search`, `unit test`, tool names).

## Report

Files changed (count), the total removed (59 expected), every word you could not find or found twice, anything else surprising. No summary of the edit rules.
