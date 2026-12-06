# Lead: the presence engine (pointers, colours, follow across features)

Read `doc/plans/briefs/planner-hosted-review/common.md` first (decisions D7, D8, D9 and "Design
direction"), then `doc/loom/knowledge/architecture/planner-live-collaboration.md` section "Presence
and pointers" and `doc/loom/knowledge/concerns/planner-live-collaboration-followups.md`.

You are a `loom-lead-engineer`. You own this sub-system end to end: explore, settle the design,
brief at most 3 Claude subagents (no codex: the operator asked that the presence engine stay on
Claude), then review and validate their work yourself. Every subagent that writes, fixes or reviews
UI code loads `loom-frontend-design` (with `loom-react` and `loom-typescript`) before starting,
through the `loom-skills` skill; Rust workers load `loom-rust`. Quote the design direction of
`common.md` verbatim in every brief that touches UI.

## Files you own (your team writes only these)

- `loom/src/plan_server/live/presence/**` except the new contract file
  `loom/src/plan_server/live/presence/review_contract_tests.rs`
- `loom/src/plan_server/live/frame.rs`, `loom/src/plan_server/ws/binary.rs`
- `loom/src/plan_server/wire/live_presence.rs`, `loom/src/plan_server/wire/tests_schema.rs`,
  `loom/src/plan_server/wire/fixtures/live-presence.json`
- `loom/src/plan_server/hosted/access/frames.rs` (only for the new variant's scope arm)
- `web/src/plan/live/pointer-*.ts`, `web/src/plan/live/pointer-display.tsx`,
  `web/src/plan/live/pointers.tsx`, `web/src/plan/live/pointers.css`,
  `web/src/plan/live/follow*.ts`, `web/src/plan/live/follow*.tsx`, `web/src/plan/live/follow.css`,
  `web/src/plan/live/presence-atoms.ts`, `web/src/plan/live/presence-sender.ts`,
  `web/src/plan/live/palette.json`, `web/src/plan/live/palette.ts`, `web/src/plan/live/presence.css`,
  `web/src/plan/live/source-map.ts`
- the non-contract tests beside those files (`*.test.ts`, `*.test.tsx`, `tests*.rs`)
- `web/src/plan/api/schema-live-presence.ts` and its test, `web/src/plan/api/socket-live-presence.test.ts`,
  `web/src/plan/api/fixtures/live-presence.json`, and the socket dispatch for the new message in
  `web/src/plan/api/socket.ts`
- `web/scripts/hosted/journey-live-presence.mjs`
- `loom/maintainability-baseline.txt` (lower your own rows only)

W2 of this stage owns `web/src/plan/live/presence-bar.tsx`, `web/src/plan/live/presence-card.tsx`,
`web/src/plan/live/tree-avatars.tsx`, `web/src/plan/hosted/nickname-dialog.tsx`,
`web/src/plan/header/**` and the new `web/src/plan/live/people.css`. It reads your atoms; never edit
its files. The interfaces between you (pin them in your briefs and tell the stage orchestrator if
you must change one):

- `showOthersPointersAtom`, `shareMyPointerAtom`, `followTargetAtom`, `followersAtom`,
  `presenceByFeatureAtom`, `personColour` keep their names and meaning.
- CSS custom properties `--live-colour-0` … `--live-colour-23` keep their names; you change their
  values. W2 draws avatar rings with `var(--live-colour-N)`; the ring rule (2 px ring, 2 px gap,
  image avatars included) is W2's, in `people.css`; you remove the old ring rules from
  `presence.css` (`:80-95`) in the same change.

## Root causes found by exploration (verify each before fixing)

1. Follow edges are feature-scoped. `State::here` with a new feature calls `State::leave`
   (`registry.rs:~201`); `relay_view` sends only to `followers_of(member.feature, B)` in the new
   feature; the old follow edge lingers 30 s and then sends `Follow { target: None }`. The web
   resets `followTargetAtom` on any feature change (`presence-atoms.ts:45-53`
   `clearPresenceOnNavigation`), `useFollowNavigation` calls `stopFollowing` on a non-follow
   navigation, and `follow-wire.ts readView` rejects a route in another feature.
2. `pointer-input.ts move`: `const sample = selection ?? pointer` sends the selection focus instead
   of the pointer while any selection exists.
3. Pointers vanish over non-text areas (no sample) and `pointerleave` sends nothing; the receiver
   freezes the pointer, fades the label after 3 s (`FADE_MS`) and hides after 30 s (`HIDE_MS`).
4. Silent location gating: the server's `Location::same_page` and the web's `onPage` require the
   same document and summary mode; `useChatPanel` (`presence-sender.ts`) switches the tab's
   location to `chat` when focus is in the chat panel, so pointers stop while the chat is open
   beside the document. A stationary pointer is never replayed to a late arrival.
5. `HostedPointers` remounts (key of feature, path, mode, page) on every follow navigation and
   drops all received pointers and the sender's `last`.
6. Smoothness: 8 Hz trailing-only sampling (`pointer-frames.ts INTERVAL = 125`), and `useGlide`
   (`pointer-display.tsx`) restarts a 100 ms ease-out cubic per sample: stop-and-go motion.
7. Label: neutral text, 12 px, `opacity: 0` after 3 s still (`pointers.css`, `data-faded`).
8. Likely: anchor registration desync (`anchorTable` marks an id registered when the command is
   written; the server drops it when the connection's membership is missing or in another feature;
   every `Here` that changes the feature makes a fresh `TabAnchors`). Prove or rule out with a test
   before fixing.
9. The 32-deep per-recipient pointer queue (`ws/binary.rs`) drops the newest frame when full; with
   per-sender latest-wins semantics a newer frame should replace an older one from the same sender.
10. Palette (`presence/colours.rs PALETTE_HSB`, `palette.json`, `presence.css`): 14 of 23 person
    hues within 250-350 degrees, lightness mostly 0.27-0.52 in the light theme, nine entries with
    chroma at most 0.065, `MIN_COLOUR_DISTANCE = 0.10`, and `assign` takes the first colour past the
    minimum from the hash start.

## Required behaviour (D7, D8, D9; the contracts are frozen before you start)

- The pointer position is never replaced by a selection; a selection is sent as its own range.
- A pointer that leaves the document, or moves over a part with no text, hides at once on every
  viewer (an explicit "gone" sample).
- A tab that arrives on a page sees each sharer's last pointer there (server replays it).
- 20 Hz sampling with leading and trailing samples; the receiver moves at constant speed across the
  sample interval; `prefers-reduced-motion` still jumps.
- The label shows the name on a chip filled with the person's colour (text contrast checked in both
  theme families) for as long as the pointer shows; whole pointer hides after 30 s still.
- An open chat panel beside a document does not stop pointers on that document; design how the
  location says both (for example a flag on the document location) and keep the follow mirror
  working.
- Following keeps pointers working; a follow navigation within one document does not remount the
  overlay.
- Colours: new palette, `assign` maximises the minimum distance to everyone present, minimum
  raised so that any 8 people assigned in sequence are at least 0.25 apart; server table,
  `palette.json` and `presence.css` agree (keep or extend the test that compares them).
- Follow across features: `LivePresenceMessage::FollowMoved { feature, target, to_feature }`
  (`feature` the old one, `target` the followed person's id), sent to each follower when the
  target's tab moves to another feature; a follower lacking `SeePresence` on `to_feature` gets
  `Follow { feature, target: None }` instead. The new variant needs a scope arm in
  `hosted/access/frames.rs::scope_of` (recipient-direct) and the wire schema tests and fixture on
  both sides. Web: navigate the follower to `/f/<to_feature>`, keep `followTargetAtom` through that
  navigation, and re-issue `follow` once the follower's `here` for `to_feature` lands.

## INVARIANTS (pass to every reviewer and to the prober)

- A pointer, view or presence frame reaches only connections whose person has `SeePresence` on the
  feature it describes; `FollowMoved` never names a feature the recipient cannot see.
- Binary relays keep their own access check (`PlanHub::send_binary_to_conns` bypasses the JSON
  frame filter).
- Lock order stays registry, then one entry; no hub send under a presence lock.
- A person stops sharing the moment "Share my pointer" goes off: no replay of their last pointer
  after that.

## Verify

```bash
cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::presence::
cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::
cd web && node_modules/.bin/vitest run src/plan/live src/plan/api
```

Update `web/scripts/hosted/journey-live-presence.mjs` for a cross-feature follow step (it cannot
run in the stage session; integration-verify runs the journeys). Report to the stage orchestrator:
what changed, each root cause with its fix or why it was not real, test results, and the INVARIANTS
you checked.
