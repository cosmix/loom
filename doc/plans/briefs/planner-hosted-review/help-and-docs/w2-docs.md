# W2: product spec, README and design record

Read `doc/plans/briefs/planner-hosted-review/common.md` first; every decision D1 to D15 changes
something a document describes. This stage runs after the four implementation stages merged:
describe the merged behaviour, reading the code for each claim. `loom memory show --all` lists the
design decisions the earlier stages recorded.

## Files you own

- `doc/product/feat-planner/**`
- `doc/product/planner-collaboration/**`
- `README.md`
- `web/src/plan/ui/DESIGN.md`

## Changes

1. Find the spec text for each changed behaviour (`rg -n` in both product folders) and bring it to
   the merged behaviour; known homes:
   - findings triage: `doc/product/feat-planner/section_10.md:240-259` ("Triaging findings"),
     `section_11.md:403-435`; add bulk dismiss, the route `POST /api/findings/status-many`, Verify
     with Claude, Open the passage, word-boundary titles.
   - web fetch: `doc/product/feat-planner/section_12.md` (the `only` mode, the hosted pane, the
     hosted check of an unknown mode); the planner-collaboration section on operator settings.
   - kickoff drafts: the section that says when a draft clears (D1) and that Delete for good spares
     committed work (D2).
   - Home order (D3), presence (D7 to D10), rooms and attachments (D11, D12), reviews (D13), inbox
     (D14), help (D15) in the planner-collaboration and feat-planner sections that describe them.
   Keep each document's voice and structure; never append a change log; state how it works now.
2. `README.md`: the web fetch rows (`:184`, `:923-924`, `:944`): five values and what
   `plan.web_fetch_hosts` does in `listed` and `only`; that hosted planners show the commands to
   change them.
3. `web/src/plan/ui/DESIGN.md`: fold in the design decisions the stages recorded (Home lead band and
   Unfinished list, findings selection bar, presence avatars and person card, the room composer,
   inbox empty state), in the sections they belong to; keep its rules form.
4. Every fenced code block names a language. Lint every file you changed:
   `web/node_modules/.bin/markdownlint-cli2 <files>`.

Report every file and section you changed, and each spec claim you could not match to code.
