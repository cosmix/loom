# C2: a chat that starts with a findings chip runs loom-plan:findings

Read `doc/plans/briefs/findings-rethink/common.md` first: D11 and D13 are your spec. Rust.
Codex unit (gpt-6.2-sol). The findings-core stage has merged: `AttachmentKind::Findings` and the
`loom plan findings set|add` commands exist.

## Files you own

- `loom/src/planning/guidance/brief.rs`, `loom/src/planning/guidance/start.rs`,
  `loom/src/planning/guidance/opening.rs` and their tests (`opening/tests*`, `start/tests/*`)
- `loom/src/plan_server/chat/guidance.rs`, `loom/src/plan_server/chat/message.rs`,
  `loom/src/plan_server/chat/dispatch.rs` (only the start path that picks `AuthoringStart`)

Do not edit `sandbox/**` (L1 owns it; it adds the `loom plan findings set *` and `add *` rules to
authoring sessions, pinned here so your opening text can name them).

## Where things are

- `guidance/brief.rs:73-75` and `start.rs:224`: a chat started with `offer: null` becomes
  `AuthoringStart::Message`, whose skill is `loom-plan:refine` (`opening.rs:81,347`).
- `chat/guidance.rs:34-45` `GuidanceProvider::authoring(ctx, dir, offer, first_message, feature)`.

## Required outcome

1. `AuthoringStart::Findings { ids, group }`: chosen whenever the first message carries a
   `findings` attachment, whatever the offer field says (a findings chip wins over `offer: null`
   and over a follow-up offer).
2. Its opening names the skill `loom-plan:findings`, lists the chosen entries (id, text, `Where:`,
   group title and summary for a group scope) read from the ledger at start, at most 40 in full and
   the rest by id, and says that statuses change only through `loom plan findings set` and new
   findings through `loom plan findings add`.
3. Tests: a start with a findings attachment and no offer renders an opening with
   `loom-plan:findings` and the entry texts; a start without one is unchanged.

## Verify

```bash
cargo test --manifest-path loom/Cargo.toml --lib planning::guidance
cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::
```
