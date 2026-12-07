# W2: product spec, README and design record

Read `doc/plans/briefs/findings-rethink/common.md` first, then `doc/plans/findings-rethink.md`
section 4.6 (the spec sections to rewrite). Claude worker (loom-software-engineer, sonnet). This
stage runs after the implementation merged: describe the merged behaviour, reading the code for each
claim. `loom memory show --all` lists the decisions the earlier stages recorded.

## Files you own

- `doc/product/feat-planner/**`, `doc/product/planner-collaboration/**`
- `README.md`: the planner findings paragraphs (the "**Review.**" step near line 140 still
  describes "Review the feature" and `loom-plan:review`), the `plan.findings_sort` key beside
  `plan.summary_backend`, and the `loom plan` command list (near lines 700-707) with
  `loom plan findings set|add` and one line each (there is no `apply` subcommand: the server
  applies the sort's result, common.md D11 and D14)
- `web/src/plan/ui/DESIGN.md` (the Findings page and selection paragraphs; the primary-button
  exception for Discuss in chat; fold in the design decisions the stages recorded)

## Required outcome

1. Every spec section in proposal 4.6 states how findings work now: the ledger format (D1), Where
   (D2), import and past-run import with the top-level-archive limit (D4, D5), Resolves (D6),
   attention (D7), availability (D8), the deleted sessions (D9), routes (D10), CLI (D11), apply
   rules and the audit guarantee (D12: closures and duplicates carry reason, citation and
   `Decided-by:`; groupings and grades carry only `Sorted:` and are reversed by Move or regrade),
   the chat (D13), the sort session (D14, the server applying its result), the page (D15). Keep
   each document's voice
   and structure; never append a change log.
2. `rg -n "Verify with Claude|Address the findings|Review the feature|loom-plan:review|address-findings" doc/product README.md web/src/plan/ui/DESIGN.md`
   prints nothing.
3. `rg -qF 'Discuss in chat' web/src/plan/ui/DESIGN.md`, `rg -qF 'plan.findings_sort' README.md`,
   `rg -qF 'loom plan findings' README.md` and
   `rg -qF 'Resolves:' doc/product/feat-planner/section_03.md` each succeed.
4. Every fenced code block names a language; lint every changed file with
   `bun web/node_modules/.bin/markdownlint-cli2 <files>` from the repository root.

Report every file and section you changed, and each spec claim you could not match to code.
