# agy-accounting w4: TUI tokens pane

Read doc/plans/briefs/agy-support/common.md first. This brief repeats nothing from it.
Load the loom-frontend-design skill before starting (this is UI work).

## Goal

The terminal ledger's tokens pane shows agy agents and agy jobs under their own
provider: label, colour, and a job join that never crosses providers.

## Files you own

loom/src/commands/status/ui/tui/ledger/mod.rs (one mod line only),
loom/src/commands/status/ui/tui/ledger/tokens_jobs.rs, tokens_jobs_tests.rs,
tokens_pane.rs, tokens_pane_tests.rs (same directory).

Read-only: everything else, including loom/src/commands/status/ui/theme.rs. Frozen
contract: loom/src/commands/status/ui/tui/ledger/tokens_agy_contract_tests.rs. Add
#[cfg(test)] mod tokens_agy_contract_tests; to ledger/mod.rs beside the other test
modules (:35-45) if the contract session did not.

w1 adds AgentKind::Agy (crate::tokens) and CodexJob.provider (crate::status::data,
type crate::native_worker::model::Provider) at the same time; until both are in, the
crate does not compile. Write against them and rerun later; report a compile error in a
file you do not own if it outlasts your work.

## Design brief

This text is identical in the w4 and w5 briefs. Keep the existing design language; add no
component, no dependency and no new colour token.

- agy is a third vendor beside Claude and OpenAI. Web: its mark is a capital letter A drawn
  as one path on the 24-unit grid in the current text colour, at the size and with the
  title pattern of the two marks in web/src/components/provider-mark.tsx, named "Agy" for
  screen readers and on hover. Path data:
  M10.2 2h3.6l7.4 20h-3.9l-1.7-4.9H8.4L6.7 22H2.8L10.2 2Zm-.7 11.9h5l-2.5-7.3-2.5 7.3Z
- Web lanes: an agy lane and an agy job row sit in the same well as Codex rows
  (web/src/components/stage-token-lanes.css:15-44); a run of adjacent rows joins into one
  well only within one provider, so an agy row next to a Codex row starts its own well.
- Wording: lowercase "agy" where Codex reads "codex" (the chip after a web lane or job
  label, the web fallback label "agy job", the TUI labels "agy docs-pass"); capitalised
  "Agy" where Codex reads "Codex" (lane names, filters, legends: "Agy", "Agy only", "Agy
  workers"). An agy job without a session reads "no session"; one
  whose session has no lane yet reads "awaiting usage". Codex wording stays as it is.
- Colour: in the agents-working series agy takes slot 2 (--series-2, the free slot in
  web/src/index.css:80-85 and :162-167); the statistics kind chip .st-kind-agy uses
  var(--series-2) the way .st-kind-codex uses its slot colour
  (web/src/components/statistics/statistics-insights.css:8-22). TUI: agy model text is
  Theme::dimmed().fg(Color::Cyan) where Codex uses Theme::dimmed().fg(Color::Magenta).
- A queued job reads "queued" in the dimmed tone in both views.
- The check of the stage dialog's Tokens section and the statistics page at 360, 768 and 1280 px,
  light and dark, with an agy lane next to a Codex lane, is the operator's step 25 of the plan;
  no worker or reviewer runs it.

## Tasks

1. tokens_jobs.rs: replace the single CODEX_ID_PREFIX (:15) with a private function
   giving each agent kind its id prefix and job provider: Codex -> ("codex-",
   Provider::Codex), Agy -> ("agy-", Provider::Agy), others none. job_of (:28-37) keeps its
   signature and returns the first job whose provider matches and for which
   format!("{prefix}{thread}") starts with the agent id; an agent id no longer than its
   prefix has no job. Update the module and function doc comments (they say Codex only).
   unmatched and has_open_job need no change beyond what job_of gives them.
2. tokens_pane.rs agent_label (:208-224): an Agy arm, "agy <unit>" or "agy <first 4
   characters after agy->", like the Codex arm. agent_line (:234-238): model_style is
   Magenta for Codex, Cyan for Agy (both on Theme::dimmed()), plain dimmed otherwise.
   job_line (:271-289): the label is "<provider> <unit_id>" using Provider's Display
   ("codex" stays byte-identical) and the model style follows the job's provider. Update
   the doc comment at :269-270.
3. state_text in tokens_jobs.rs (:84-109) already reads a queued phase; confirm it reads
   "queued" in a dimmed style and add a test if none pins it.
4. Tests in tokens_jobs_tests.rs: the job() helper (:15) takes a provider; an agy agent
   joins its agy job; a Codex agent never joins an agy job with the same thread, nor the
   reverse; an agy job with no agent is in unmatched. Tests in tokens_pane_tests.rs: an
   agy agent row is labelled "agy docs-pass" and its model span is Cyan; an unmatched agy
   job row reads "agy docs-index"; the existing Codex rows read as before.
5. rustfmt --edition 2021 <your edited .rs files>.

## Traps

- doc/loom/knowledge/mistakes/web-dashboard.md, "Visual work delegated without the design
  skill or a design brief": follow the design brief above; add no colour.
- doc/loom/knowledge/mistakes/retrieval-adoption-delivery.md, "Formatting Named Files With
  cargo fmt --manifest-path Is Blocked for a Subagent".
- The TUI and the web join a job to an agent the same way (web/src/lib/codex-jobs.ts,
  owned by w5); keep the rule identical: provider first, then the id prefix.

## Commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib commands::status::ui::tui::ledger
rustfmt --edition 2021 <your edited .rs files>
```

Never the full suite. Record mistakes and decisions with loom memory note / loom memory
decision; never edit doc/loom/knowledge.

## Report

Files changed; tests added, each with the wrong behaviour it rejects; the command's
result; any Codex text in a test that changed (none should).
