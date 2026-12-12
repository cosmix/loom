# Brief: trigger-purge-4

Stage `dead-hooks-removal` of `doc/plans/PLAN-loom-priority-fixes.md`. Read `doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/stage.md` Design item 10 first. You are a Codex terra unit: the list below is settled and every decision is made. You delete 50 list items from the YAML frontmatter of 13 skill files (a quarter of the purge; three sibling units do the other files in parallel). Nothing else.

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
| `skills/loom-refactoring/SKILL.md` | dry, extract, merge, modernize, refactor, rename, reorganize, rewrite, simplify, solid, split |
| `skills/loom-rust/SKILL.md` | derive, string |
| `skills/loom-scala/SKILL.md` | extension, given, implicit |
| `skills/loom-search/SKILL.md` | filtering, query, search |
| `skills/loom-security-scan/SKILL.md` | safety |
| `skills/loom-serialization/SKILL.md` | schema |
| `skills/loom-sql-optimization/SKILL.md` | analyze, explain, index, statistics |
| `skills/loom-technical-writing/SKILL.md` | clarity, concise, documentation, guide, tone, tutorial, voice |
| `skills/loom-terraform/SKILL.md` | apply, cloud, destroy, import, module, provider, resource, variable |
| `skills/loom-testing/SKILL.md` | coverage, expect, fake, regression, spec, testing |
| `skills/loom-threat-model/SKILL.md` | mitigation, stride |
| `skills/loom-webhooks/SKILL.md` | retry |
| `skills/loom-wiring-test/SKILL.md` | wiring |

Total: 50 items in 13 files.

## Steps

1. Before editing, copy the 13 files to a scratch directory outside the repository (`${TMPDIR:-/tmp}/trigger-purge-before/<skill-directory-name>.md`).
2. Write a throwaway script outside the repository (for example `${TMPDIR:-/tmp}/trigger-purge-4.py`) that holds the table, deletes the matching lines as described and prints each file with the count of lines it removed. Run it once. Do not commit or keep it in the repository.
3. Verify with a second throwaway script, `${TMPDIR:-/tmp}/trigger-purge-4-verify.py`: for each file, the set of lines missing from the new file compared with the saved copy equals exactly the expected list items, no line was added or changed, and the total of removed lines is 50. A word still present as a list item in its file, or a count other than 50, is a failure you fix before reporting.

## Check commands

```bash
python3 "${TMPDIR:-/tmp}/trigger-purge-4-verify.py"
rg -n -x -i -e '  - (search|testing|documentation|caching|logging|refactor|diagram|draw|retry|conflict|wiring|flux)' skills/loom-refactoring/SKILL.md skills/loom-rust/SKILL.md skills/loom-scala/SKILL.md skills/loom-search/SKILL.md skills/loom-security-scan/SKILL.md skills/loom-serialization/SKILL.md skills/loom-sql-optimization/SKILL.md skills/loom-technical-writing/SKILL.md skills/loom-terraform/SKILL.md skills/loom-testing/SKILL.md skills/loom-threat-model/SKILL.md skills/loom-webhooks/SKILL.md skills/loom-wiring-test/SKILL.md
```

The first prints the per-file counts and `total 50`. The second prints nothing. Do not run cargo or the loom binary; the main agent builds the real index and runs the contract after your row returns.

## Traps

- Several words sit in more than one file (`retry` in three, `merge` in two): delete the item in each file the table names, not elsewhere.
- Case variants are real (`DRY`, `SOLID`, `EXPLAIN`, `POST`, `PUT`, `PATCH`, `REST`, `STRIDE`, `String`).
- The skills `loom-search` and `loom-testing` keep their other triggers (`full-text search`, `unit test`, tool names).

## Report

Files changed (count), the total removed (50 expected), every word you could not find or found twice, anything else surprising. No summary of the edit rules.
