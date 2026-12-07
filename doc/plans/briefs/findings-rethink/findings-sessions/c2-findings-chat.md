# C2: a chat that starts with a findings chip runs loom-plan:findings

Read `doc/plans/briefs/findings-rethink/common.md` first: D11 and D13 are your spec. Rust.
Codex unit (gpt-6.2-sol). The findings-core stage has merged: `AttachmentKind::Findings`,
`Attachment.findings: Option<FindingsMeta { feature, ids, group, label }>`, the findings block
that `plan_session::attachments::format_message` writes and `parse_unwrapped` reads back, and the
`loom plan findings set|add` commands exist. Line numbers below are from the tree before this
plan; locate each site with `rg`, never by line.

## Files you own

- `loom/src/plan_server/guidance/provider.rs` (`authoring_start`, `authoring_in_feature`) and
  `loom/src/plan_server/guidance/tests/**`
- `loom/src/planning/guidance/brief.rs`, `loom/src/planning/guidance/start.rs`,
  `loom/src/planning/guidance/opening.rs` and their tests (`opening/tests*`, `start/tests/*`)
- `loom/src/plan_server/chat/guidance.rs`, `loom/src/plan_server/chat/message.rs`,
  `loom/src/plan_server/chat/dispatch.rs`, only if a start-path change needs them (the start is
  chosen in `provider.rs`; `message.rs` formats the attachments before the start and
  `dispatch.rs` passes `message.formatted` to the provider)

Do not edit `sandbox/**`, `planning/guidance/mod.rs`, `planning/guidance/plugin.rs` or
`planning/guidance/sort.rs` (L1's), nor `planning/guidance/tests.rs` or `tests/drafting.rs`
(W3's). L1 gives solo authoring sessions the `loom plan findings set *` and `add *` rules; a
hosted chat cannot write the ledger (common.md D11), so the opening tells a hosted chat to let the
person make the change on the Findings page.

Read-only, frozen at the contract phase: `loom/src/planning/guidance/findings_start_contract_tests.rs`
and `loom/src/plan_server/guidance/findings_start_contract_tests.rs`. If the contract session
left a `#[cfg(test)] mod findings_start_contract_tests;` line out, add it to
`plan_server/guidance/mod.rs` yourself; the one in `planning/guidance/mod.rs` is L1's file, so ask
the main agent to have L1 add it.

## Where things are

- `plan_server/guidance/provider.rs::authoring_start` (~140-159): `(Some(id), _)` builds the
  offer start; `(None, Some(text))` builds `AuthoringStart::Message { paths }` from
  `parse_unwrapped(text).1`.
- `provider.rs::authoring_in_feature` (~73-108): after rendering, `(None, Some(text))` replaces
  `guidance.opening_message` with the typed text, and `(Some(_), Some(text))` joins the generated
  opening and the typed text and calls `write_opening_typed(dir, text)`.
- `planning/guidance/brief.rs` (~73 `starting_point`), `start.rs` (~224, `label`, step class),
  `opening.rs` (~81 opening, ~347 skill name): `AuthoringStart::Message` is `loom-plan:refine`.

## Required outcome

1. `AuthoringStart::Findings { ids: Vec<String>, group: Option<String> }`, with arms in every
   exhaustive match (`start.rs` label and step class Spec, `opening.rs` both sites, `brief.rs`).
2. `authoring_start` checks `parse_unwrapped(text).1` for an attachment whose `findings` is
   `Some` BEFORE it matches the offer, and returns `AuthoringStart::Findings` from the first such
   attachment, whatever the offer field says (a findings chip wins over `offer: None` and over a
   follow-up offer).
3. `authoring_in_feature`: a Findings start joins its generated opening and the typed text and
   calls `write_opening_typed`, exactly as the offer arm does, whether or not an offer was given;
   the typed text is never dropped and the opening is never replaced.
4. The opening names the skill `loom-plan:findings`, lists the chosen entries (id, text,
   `Where:`, and the group's title and summary for a group scope) read from the feature's ledger
   at start, at most 40 in full and the rest by id, quoted as data, and says statuses change only
   through `loom plan findings set` and new findings through `loom plan findings add` (solo), or
   on the Findings page (hosted).
5. Tests beside the contracts: a start with a findings attachment and no offer; the same with
   `Some("plan-follow-ups")`; a start without one is unchanged; an id the ledger lacks fails the
   start with the same error a missing document gets.

## Verify

```bash
cargo test --manifest-path loom/Cargo.toml --lib planning::guidance
cargo test --manifest-path loom/Cargo.toml --lib plan_server::guidance
cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::
```
