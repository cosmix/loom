# live-presence W1: server presence, colours, pointers and follow

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md`, the plan's D6
and Deferred points, and `doc/product/planner-collaboration/section_03.md` in full first. You
own only the files listed for W1. The main agent adds your registration lines to
`live/mod.rs`, `wire/mod.rs` and `schema.ts`; report them.

## What to build (`loom/src/plan_server/live/presence/`)

- `registry.rs`: `PresenceRegistry::new(clock)` with `join`, `leave`, `touch`, `tick`, `list`,
  `relay_pointer`, `follow` as the plan's CONTRACT SURFACE line names them. One entry per
  (feature, person) with its connections; location is the most recently touched connection's
  (`Location { kind: Page | Document { path, editing } | Chat { id, name }, label }`); after the
  last connection leaves the entry stays 30 s (`GRACE`), then goes; away after 5 minutes without
  input (`touch` with `input: true`) or when every connection reports hidden. Arrival order kept
  for the bar. A tab's `PresenceCommand::Here { feature, location, hidden, input }` drives it.
  Define `PresenceCommand` and `LivePresenceMessage` in `wire/live_presence.rs`; the main agent
  adds `ClientMessage::LivePresence(PresenceCommand)` and
  `PlanMessage::LivePresence(LivePresenceMessage)` to `wire/message.rs` and the dispatch arm to
  `ws/dispatch.rs` (the existing `PlanMessage::Presence` is solo mode's and stays).
  Joining and every relay require `Action::SeePresence` for the feature. Changes push
  `PresenceList { feature, entries }` with `hosted::push::to_members(ctx, feature, ..)` within
  1 second, coalesced at most every 100 ms.
- Claude as a participant: subscribe to `LiveEvent::TurnStarted` / `TurnEnded` and to the disk
  merger's Claude edits (`LiveEvent::Merged` with `Author::Claude`) to show Claude (colour index
  0, name "Claude") in the feature of the turn, located at the chat until it edits, then at the
  document it edits; removed on `TurnEnded`.
- `colours.rs`: `PALETTE_HSB: [(f32, f32, f32); N]` with N ≥ 12, index 0 Claude's orange, the
  same order as `web/src/plan/live/palette.ts` (W2; agree the list in your report);
  `hash_index(id) -> u8` (SHA-256 of the stable id, `sha2` is a dependency, modulo N-1, plus 1);
  `distance(a, b)` on hue (circular), saturation and brightness, weighted; `MIN_COLOUR_DISTANCE`
  chosen so the palette's 12 entries are pairwise above it; `assign(present, newcomer)`: the
  hashed colour if it is at least the minimum from everyone present, else the first palette entry
  after it that is; the person keeps the assigned colour for the visit (until their entry goes).
  Claude's orange is not reserved (section 03).
- `pointer.rs`: pointer and view records (kinds 2 and 3 of common.md's frame). Pointer payload
  from a client: `anchor_kind u8` (0 document source offset, 1 concept sentence, 2 diff side),
  `anchor_id u16` (a per-connection table entry the client registered with
  `PresenceCommand::Anchor { id, key }`), `offset varint`, optional `selection_end varint`;
  the server prepends the sender's presence slot (u16) and drops any sender field the client
  sent. Relay only to connections whose location is the same page, and never for a person with
  "Share my pointer" off (`PresenceCommand::SharePointer { on }`). View records (follow) are
  relayed only to that person's followers, whether sharing is on or off.
- `PresenceRegistry::colour_of(feature, person) -> Colour` as common.md pins it (plan 3's
  avatars use it).
- `follow.rs`: `follow(conn, target) -> FollowTarget` resolving chains to the front; ends a
  follow when the target leaves the feature; pushes `Following { count, names }` to the followed
  person.
- Editor cursors: `LiveDocs` (live-documents) rewrites awareness `user` fields; give it the
  person's presence colour through a `colour_of(feature, person)` lookup it calls (report the
  one-line change for the main agent if `docs/` needs it).

## Tests

`presence/tests.rs`: grace, away, hidden tabs, arrival order, coalescing, Claude join and leave,
colour assignment for 20 people with no pair below the minimum, pointer relay scoping, follow
end on leave. Contract tests in `presence/contract_tests.rs` exist before you start; never edit
them.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::presence::` passes.
