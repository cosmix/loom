# w2-budget-and-tui: agy in the Model Budget section and the TUI quota line

Tier: sonnet (`loom-software-engineer`). Read doc/plans/briefs/agy-support/common.md first; this
brief repeats nothing it says. You are a leaf worker: spawn no subagents, run no git, edit only the
files you own. Load `loom-rust` and `loom-frontend-design` (through `/loom-skills`) before
starting. Record mistakes, decisions and surprises with `loom memory note` / `loom memory
decision` at once; never edit doc/loom/knowledge and never use Claude Code auto-memory.

## Goal

The `## Model Budget` signal section (also printed by `loom usage --quota`) gains an `Agy:` line
and routing text for agy pressure; the TUI quota line gains an agy group when a reading exists.
Every output produced today without an agy reading stays byte for byte the same.

## Files you own

- `loom/src/orchestrator/signals/format/budget.rs`, `loom/src/orchestrator/signals/format/budget_tests.rs`
- `loom/src/orchestrator/signals/tests_model_budget.rs`
- `loom/src/orchestrator/signals/budget_contract_tests.rs` (frozen contract: add `agy: None` to its
  two `QuotaSnapshot` literals at `:29` and `:52`, nothing else)
- `loom/src/commands/status/ui/tui/ledger/quota.rs`, `loom/src/commands/status/ui/tui/ledger/quota_tests.rs`
- `loom/src/commands/status/ui/tui/ledger/header.rs` (test module literal at `:270` only)
- `loom/src/commands/status/ui/tui/ledger/tests_tokens.rs` (literal at `:278` only)
- `loom/src/commands/status/ui/tui/ledger/tests_tokens_contracts.rs` (frozen contract: `agy: None`
  in the literals at `:165` and `:297`, nothing else)

Read-only (frozen contracts written before you start; keep their `#[cfg(test)] mod contract_tests;`
lines in `budget.rs` and `quota.rs`): `loom/src/orchestrator/signals/format/budget/contract_tests.rs`,
`loom/src/commands/status/ui/tui/ledger/quota/contract_tests.rs`.

From w1-quota-core (it lands these first): `QuotaSnapshot` gains `pub agy: Option<ProviderQuota>`
and `crate::tokens::QuotaProvider` gains `Agy`. Your first edit is `agy: None` in every
`QuotaSnapshot { .. }` literal of your files (quota_tests.rs `:48, :167, :185, :196, :224, :239,
:257, :323`, budget_tests.rs `:19, :35, :69`, and the four listed above); the crate's test build
compiles only when both of you have done this step.

## Design brief (shared verbatim with w3-web-meters)

agy is a third quota provider. It is drawn with the same marks as Claude and Codex, after them,
and only when a reading exists: a machine without agy sees exactly the quota line and meters it
sees today, and agy never gets a "no reading" placeholder. Keep the existing design language. In
the TUI (`loom/src/commands/status/ui/tui/ledger/quota.rs`): the provider name in
`Theme::header()`, `Theme::dimmed()` for separators, labels and countdowns, the `━` and `╌` bar
glyphs, the " │ " group separator, the layout tiers (`QUOTA_FULL_WIDTH` 120, `MEDIUM_WIDTH` 90)
and the fallback order of `fitting_meters`, all unchanged. In the web
(`web/src/components/quota-meters.tsx`, `web/src/components/quota-meters.css`): the
`ProviderGroup` markup, the `eyebrow` provider label, the tone from `quotaHealth`, and the
container breakpoints at 1100, 680 and 400 px, all unchanged. The provider reads "agy" where the
others read "claude" and "codex", and "Agy" where they read "Claude" and "Codex". No new colour,
glyph, component, breakpoint or dependency. With three readings the TUI line at 120 columns falls
back to the layout without bars (countdowns kept), and at 90 columns to percentages only; that is
accepted and pinned. Reference screens: the TUI quota line of `loom status --live` at 120, 90 and
64 columns, and the web dashboard footer at 1280, 768 and 360 px.

## 1. Model Budget (`budget.rs`)

Keep `CLAUDE_ROUTING`, `CODEX_ROUTING` and `BOTH_ROUTING` (`:8-10`) byte for byte: they are the whole
routing line whenever agy has no fresh reading. Add:

```rust
const AGY_ROUTING: &str = "Routing: Agy quota is under pressure. Give straightforward, well-specified pieces to codex where this stage licenses codex and its Codex Implementers section says codex is available, else to the matching Claude tier: helium- and neon-tier work to sonnet, boilerplate and simple unit tests to haiku.";
const CLAUDE_ROUTING_AGY: &str = "Routing: Claude quota is under pressure. Give each straightforward, well-specified piece to one lane: codex where this stage licenses codex and its Codex Implementers section says codex is available, or agy where this stage licenses agy and its Agy Implementers section says agy is available; choose by the nature of the piece and by quota. Give every piece whose brief settles every decision to haiku. Never move a piece below the tier Rule 7 names for it.";
const CODEX_ROUTING_AGY: &str = "Routing: Codex quota is under pressure. Give straightforward, well-specified pieces to agy where this stage licenses agy and its Agy Implementers section says agy is available, else to the matching Claude tier: terra- and sol-tier work to sonnet, boilerplate and simple unit tests to haiku.";
const BOTH_ROUTING_AGY: &str = "Routing: Claude and Codex quota are under pressure. Give straightforward, well-specified pieces to agy where this stage licenses agy and its Agy Implementers section says agy is available; otherwise allocate as Rule 7 says.";
```

Why four lines and no appended sentence: `CLAUDE_ROUTING` tells the agent to give *every*
straightforward piece to codex, so appending an agy offer to it would give the same piece two
unconditional owners, and `BOTH_ROUTING` says "both providers" beside a third healthy one. With a
fresh, unpressured agy reading the section carries exactly one routing decision, worded for the
three providers. Stage licensing is honoured by the text itself ("where this stage licenses ...
and its ... Implementers section says ... is available"), as the existing Codex line does; the
function sees only the quota snapshot and gets no new parameter.

`format_model_budget_section(quota: &QuotaSnapshot, now: i64) -> Option<String>` keeps its signature.

- `let agy = fresh(quota.agy.as_ref(), now);` The early `None` needs all three absent.
- `append_provider(&mut out, "Agy", agy, now)` after the Codex line.
- Routing, with c, x, a the `under_pressure` flags of claude, codex and agy (a is false when agy has
  no fresh reading), chosen by a function of its own (`fn routing_line(c: bool, x: bool, a: bool,
  agy_fresh: bool) -> Option<String>`, under 50 lines):
  - a false and `agy_fresh` false: today's match on (c, x): `BOTH_ROUTING`, `CLAUDE_ROUTING`,
    `CODEX_ROUTING` or none. Nothing else is added.
  - a false and `agy_fresh` true: (c, x) = (true, true) gives `BOTH_ROUTING_AGY`; (true, false)
    gives `CLAUDE_ROUTING_AGY`; (false, true) gives `CODEX_ROUTING_AGY`; (false, false) gives none.
    The agy-fresh line replaces the legacy line; the two are never concatenated and the section
    holds at most one `Routing:` line.
  - a true and c, x both false: `AGY_ROUTING`.
  - a true with c or x: `"Routing: <names> quota are under pressure. Allocate as Rule 7 says."`
    where names are the pressured providers in the order Claude, Codex, Agy joined as
    "Claude and Agy", "Codex and Agy" or "Claude, Codex and Agy".

Exact output the contracts pin (a reading with one window and `resets_at: None`; Claude 80, Codex 40,
a fresh agy at 10):

```text
## Model Budget

Claude: 5h 80% used.
Codex: 7d 40% used.
Agy: 5h 10% used.
Routing: Claude quota is under pressure. Give each straightforward, well-specified piece to one lane: codex where this stage licenses codex and its Codex Implementers section says codex is available, or agy where this stage licenses agy and its Agy Implementers section says agy is available; choose by the nature of the piece and by quota. Give every piece whose brief settles every decision to haiku. Never move a piece below the tier Rule 7 names for it.
```

Tests in `budget_tests.rs`:

- `agy_line_follows_codex_with_the_same_reset_text`.
- `an_agy_reading_alone_gives_a_section`.
- `a_stale_or_failed_agy_reading_is_left_out`: no `Agy:` line and the routing line is the legacy one.
- `claude_pressure_with_fresh_agy_gives_one_routing_decision`, `codex_pressure_with_fresh_agy_...`
  and `both_pressure_with_fresh_agy_...`: the last line equals the matching `*_AGY` constant, the
  section holds exactly one `Routing:`, and it contains neither "Give every straightforward" nor
  "both providers" (the two strings of the legacy lines that clash with a third lane).
- `agy_pressure_with_healthy_others_routes_to_codex_or_claude`: the last line is `AGY_ROUTING`.
- `agy_room_with_no_other_pressure_adds_no_routing`: fresh agy at 10, claude and codex at 40: no
  `Routing:` line.

In `tests_model_budget.rs`, one test writes `agy.json` with
`crate::quota::cache::write_provider(work_dir, "agy", ..)` (pattern `:9-21`) and checks the generated
stage signal holds `Agy: 5h`.

## 2. TUI quota line (`ledger/quota.rs`)

- `has_quota` (`:63-65`): any of the three. Fix its doc ("either").
- `meter_spans` (`:118-142`): build the provider list as today and push
  `("agy", QuotaProvider::Agy, &snapshot.agy)` only when `snapshot.agy.is_some()`, so agy never
  reaches `ghost_spans`.
- `suffix_texts` (`:247-262`): add `("agy", &snapshot.agy)` after Codex (stale and error notes).
- Thresholds and layouts stay as they are. Measured on the `quota_tests.rs` fixture plus the agy
  reading (observed `NOW - 60`, five-hour 22% resetting at `1_788_535_800`, seven-day 54% at
  `1_788_998_400`): the bar layouts need 147 and 137 cells, so 120 columns shows
  `" claude 5h 48% · 2h13m  7d 31% · 4d2h │ codex 5h —  7d 63% · 2d9h │ agy 5h 22% · 3h30m  7d 54% · 5d12h"`
  (102 cells) and 90 columns `" claude 5h 48% · 7d 31% │ codex 5h — · 7d 63% │ agy 5h 22% · 7d 54%"`
  (67 cells). The time-left label after a five-hour window shows only in bar layouts, so it is hidden
  at 120 columns while agy has a reading; record that as a decision with `loom memory decision`.
- Tests in `quota_tests.rs`: the 64-column line with three readings is cut by `cut_line` at the end
  and never wider than 64; an agy error note reads `⚠ agy: <text>`; a stale agy reading adds
  `· agy <age> old`; `has_quota_needs_either_provider` (`:321`) also accepts an agy-only snapshot.
  Check `ledger/layout.rs` `footer_height(has_quota)` needs no change.

## Traps

- doc/loom/knowledge/mistakes/plan-authoring.md, "Doctrine Surfaces Wrote Codex as the Default
  Lane": no routing text names a lane first, default or preferred beyond the strings above.
- doc/loom/knowledge/concerns/code-quality-and-hook-debt.md, "Budget and Routing Followups"
  (Rounding): `under_pressure` compares the raw percent while the line prints `{:.0}`; keep that rule
  for agy too and use whole percents in tests (`budget_tests.rs` pins 74.9 % as no pressure).
- doc/loom/knowledge/mistakes/verification-v2-delivery.md, "A Frozen Contract File Failed the
  Stage's Own Formatter": run rustfmt --edition 2021 on the two frozen files you touch and keep
  its result.

## Checks

```bash
rustfmt --edition 2021 <each .rs file you changed>
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format::budget
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::budget_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_model_budget
cargo test --manifest-path loom/Cargo.toml --lib commands::status::ui::tui::ledger
cargo test --manifest-path loom/Cargo.toml --lib commands::usage::quota
```

Never run the full suite. Report: files changed, each check with its result, anything unresolved.
