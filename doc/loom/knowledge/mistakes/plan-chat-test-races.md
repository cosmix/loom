# Plan Chat Test Races

> Chat tests asserting before the publisher thread or bridge delivery

## A Chat Test Asserted What a Session's End Cleared Before the Publisher Thread Ran

**What happened:** `text_proposals_are_broadcast_replayed_on_open_and_cleared_at_session_end` failed on the macOS lib lane: a tab opened right after the session ended still replayed the `kickoff` frame. Three sibling tests in `plan_server/chat/tests_dispatch/` (`start.rs` twice, `team.rs`) had the same shape.

**Why:** the fixture's `ended()` reads events its own `bridge.subscribe` listener records on the bridge's emitting thread. The kickoff, the draft team and the authoring hold are cleared by `session_event` on the `loom-chat-publisher` thread (`hosted_publish.rs`), which receives `BridgeEvent::Ended` over a channel, so `ended()` turns non-empty first.

**Prevention:** after `ended()`, wait with `wait_until` on the published effect itself (`state.kickoff` empty, `state.team` empty, `authoring().holder()` none) before asserting on anything `clear_session` or `release_ended` writes. To find every such site, add a temporary sleep at the top of the `Work::Event` arm of `hosted_publish::publish` and run `cargo test --lib plan_server::chat::`: each test that fails only with the sleep has this race.

**Fix:** the four tests wait on the cleared state.

## A Chat Test Read a Session's Owner Before the Bridge Delivered It

**What happened:** `test_unwritten_plan_stays_private_until_discovery` failed once in the Linux `Test` job of a release run: after the plan file existed, `scope_of` still returned `Person` where `Doc` was expected. It had passed in every run that day.

**Why:** `Bridge::set_owner` queues the `Session` delta and calls `flush`, which returns at once when another thread holds the flush claim (`plan_session/bridge/flush.rs`). The driver thread flushes on every tick, so when it holds the claim the delta reaches `ChatState::chat_published` later, on the driver's thread, and `SessionAccess::target` still sees no plan. The test's first assertion (`Person` while the document is absent) passed for the wrong reason whenever the owner had not arrived.

**Prevention:** a bridge call that publishes a delta is delivered eventually, never before it returns: after `set_owner` and similar calls, wait until `session_access` shows the value before asserting on scope. To make the interleaving deterministic, add a temporary sleep at the top of the `drain_outbox` loop in `flush.rs` on the driver thread; tests that fail only then read state ahead of delivery (a test that must win the flush claim itself fails under that probe for an unrelated reason).

**Fix:** the test waits until the session's access names the plan.
