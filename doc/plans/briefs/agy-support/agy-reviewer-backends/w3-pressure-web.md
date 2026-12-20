# w3-pressure-web: the agy review in the planner pressure dialog, rail and activity pill

Read doc/plans/briefs/agy-support/common.md first; this brief repeats nothing from it. Record
every mistake and decision with loom memory note / loom memory decision; never edit
doc/loom/knowledge. Locate before reading: loom map --outline <file>, loom map --find-all
<symbol>, loom map --impact <symbol>.

UI WORK: load the loom-frontend-design skill before writing any code
(Skill(skill="loom-skills", args="loom-frontend-design")), then loom-typescript and loom-react.

## Design brief

DESIGN BRIEF (agy review in the pressure UI; quoted verbatim in every UI brief of this stage).
Keep the planner visual system of web/src/plan/ui/DESIGN.md: the rail grammar of
pressure-timeline.tsx and rail-step.tsx, the dot and arrow rules of its Status section, the
existing tokens (--tone-completed, --muted-foreground, --border, --type-ui, --type-title); add no
colour, font, surface, card or tile. Agy is a second reviewer drawn exactly as Codex is: its own
stop on the rail, named "Agy", in the round's split beside Codex, with its model id and outcome as
the muted line under its name; a running agy review turns one arrow; a written agy review shows
the quotation and the report chip a written Codex review shows. The line splits for every review
that runs and joins before the address step. A run without agy draws no agy stop. In the dialog,
an unavailable agy draws its review node as a step that will not run, with the server's reason
beside it, as a missing Codex is drawn, and an available agy adds one Agy row (model and effort
pickers) after the Codex row, whose effort list follows the chosen model. The activity pill
lists "Agy reviewing" with the LED Codex uses. Words that exist today for a Codex-only run stay
as they are.

## Problem

The planner shows a pressure run as a rail of steps (web/src/plan/chat/pressure) and lets the
holder start one from a dialog. The server (worker w2) now sends an agy reviewer beside Codex.
This worker mirrors the wire in zod and fixtures and draws agy everywhere Codex is drawn.

## Files you own

- web/src/plan/api/schema-pressure.ts, schema-pressure.test.ts,
  web/src/plan/api/fixtures/pressure-options.json, web/src/plan/api/fixtures/pressure-run.json
- web/src/plan/chat/pressure/** except contracts/agy-review.contract.test.tsx (frozen; never edit)
- web/src/plan/chat/composer-gate.ts, composer.tsx, resend-control.tsx and their tests
- web/src/plan/header/use-activities.ts, use-activities-test-kit.ts, use-activities.test.tsx
- web/src/plan/ui/activity-glyphs.tsx, activity-glyphs.test.tsx, web/src/plan/ui/DESIGN.md
- web/src/plan/help/pressure-scene.tsx, topics.ts and their tests

Read-only: loom/src/plan_server/wire/pressure.rs (the Rust side, w2), the wire block below.
Never run bun run build: the stage's main agent runs it once every worker is done and commits web/dist
before the gate (the gate's own bundle criterion builds into a temporary directory and writes
nothing into web/dist). The literal text "Agy reviewing" (the label of the agy kind in activity-glyphs.tsx, beside
"Codex reviewing") and the Agy row of the dialog (pressure-dialog.tsx) are checked by wiring
entries, so write them exactly.

## Wire (binding; w2 implements the Rust side)

```rust
pub enum PressureStepKind { ClaudePressure, Codex, Agy, ClaudeAddress }   // "agy"
pub enum AgyState { Running, ReviewWritten, NoReview, Failed }            // same spellings as CodexState
pub struct AgyStatus { pub model: String, pub state: AgyState,
    pub report_path: Option<String>, pub error: Option<String> }
// PressureStepView: agy: Option<AgyStatus>
// PressureSlots: agy_model: String, agy_effort: String
// PressureOptions: agy_missing: Option<String>, agy_models: Vec<String>,
//                  agy_efforts: BTreeMap<String, Vec<String>>   // model -> its efforts
// PressureRunView: agy: bool
```

The Rust test loom/src/plan_server/wire/tests_pressure.rs round-trips both fixtures through
serde and requires every enum value to appear in schema-pressure.ts, so the fixtures carry every
new key (agy false on the run, agy null on each step, agy_missing null, the three models with
their efforts, defaults gemini-4-carbon and high) and keep their current steps: the Rust test
pins two steps, the second Codex and running.

## What to build

1. schema-pressure.ts: agyStateSchema, agyStatusSchema and the new fields as strict zod, with the
   inferred types exported like the others.
2. steps.ts: STEP_LABELS gains agy: "Agy"; stepsPerRound = 1 + one per reviewer + 1 for the
   address step when any reviewer runs; add reviewerRunsAlone(run): "codex" | "agy" | null
   (run.step names a reviewer and the run has not ended) and keep codexRunsAlone for its callers
   or replace them. composer-gate.ts: an agy alone blocks with "Agy is reviewing; send when the
   next Claude step starts"; the Codex text stays.
3. rail-model.ts: RailRound's open and folded shapes gain agy: RailStop | null; stopOf returns
   null for codex when !run.codex, for agy when !run.agy, for the address step when neither runs;
   roundTook's closing step is the address step when any reviewer runs; lastFinishedClaude
   excludes agy; latestWrittenReview takes the reviewer kind. ROW_TEXT and WILL_TEXT gain agy
   ("Agy reviews the plan", "On its own, read-only."). The address row and the skipped row
   become functions of the run: Codex only keeps today's words ("Claude addresses both
   reviews", "Skipped: Codex wrote no review"); agy only says "Agy" where Codex stands; both say
   "Claude addresses the three reviews" and "Skipped: no reviewer wrote a review".
4. rail-step.tsx and a new agy-status.tsx (mirror codex-status.tsx): the agy stop, its muted model
   and outcome line, the review excerpt for review_written (review-excerpt.ts), the error for
   failed. pressure-timeline.tsx: the fold words keep "Both reviews addressed" and "Claude
   reviewed the plan; Codex wrote no review" for Codex-only rounds; agy-only rounds name Agy;
   rounds with both say "All reviews addressed" or "Claude reviewed the plan; neither Codex nor
   Agy wrote a review". pressure-done.tsx:62 counts agy as a reviewer.
5. Dialog (pressure-dialog.tsx, pressure-dialog-parts.tsx, round-diagram.tsx): the Agy row after
   the Codex row (lines 220-230 pattern) with agy_models and agy_efforts[agy_model]; choosing a
   model whose list lacks the current effort selects that model's last effort; AgyMissingNote
   beside CodexMissingNote; claudeOnly only when both reviewers are missing; the diagram draws an
   Agy line as it draws Codex (round-diagram.tsx:73).
6. Activity (use-activities.ts:82-89, activity-glyphs.tsx): kind "agy", label "Agy reviewing",
   the same LED pattern and verb as codex.
7. Help (pressure-scene.tsx, topics.ts:80) and DESIGN.md (the lines that describe the Codex
   review at 124, 203, 207, 210): say the second review is Codex, Agy or both.

## Traps

- One top-level it() per contract with the whole contract name; loom's -t filter selects
  nothing under a describe block (see contracts/codex-missing.contract.test.tsx:62).
- Untrusted text (report paths, error strings) renders as text, never as HTML
  (pressure-dialog-untrusted.test.tsx shows the pattern).

## Tests to add

- rail-model: agy only, both reviewers, the skipped row words for each.
- steps: pressureProgress totals 3 for agy only and 4 for both.
- pressure-dialog: the Agy row's effort list follows the model; an unavailable agy shows its
  reason and no pickers.
- use-activities: a running agy step lists one "agy" activity.
- composer-gate.test.ts (new; none exists today): the Codex text and the agy text.

## Check before reporting

```bash
cd web && bun run typecheck && bun run lint && bun run format:check
cd web && bun run test src/plan/chat/pressure src/plan/api/schema-pressure.test.ts src/plan/header src/plan/ui/activity-glyphs.test.tsx src/plan/help src/plan/chat/composer-gate.test.ts
```

## Report

Files changed; the words you chose for each state; anything in the wire you needed and did not
have; every place the tree differed from this brief.
