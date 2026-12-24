# returned-input: keep returned planner text until the browser connection has it

Read `common.md` beside this file first.

**Defect.** After a planner restart, `loom/src/plan_server/chat/returned.rs::on_open` removes the user's unsent text from disk and only then hands the frame to the socket. If the tab drops while it opens, the text is gone.

**Owns:** `loom/src/plan_server/ws/hub.rs`, `loom/src/plan_server/ws/conn.rs`, `loom/src/plan_server/chat/returned.rs`, `loom/src/plan_server/chat/publish.rs`, `loom/src/plan_server/chat/tests.rs`, `loom/src/plan_server/chat/tests_returned.rs`, `loom/src/plan_server/chat/returned_contract_tests.rs`, `loom/src/plan_server/collab/rooms/tests/solo_restart.rs`.

**Why this is above the floor.** Two tabs, a dropped socket and a concurrent return race over one list, and a duplicate is as visible as a loss: the browser appends the text again.

1. `ws/hub.rs`: `opened_hooks`, `pub fn on_opened(&self, f: Box<dyn Fn(&ConnCtx) + Send + Sync>)` and `pub fn opened(&self, conn: &ConnCtx)`, built like `on_close` and `closed`. `open_frames` and its hook type do not change.
2. `ws/conn.rs::serve_socket`: call `hub.opened(conn)` right after the loop that writes the open frames.
3. `returned.rs`: `Entry` gains `#[serde(skip)] claim: Option<ConnId>`.
   - `Returned` also keeps the connections that finished opening, `HashMap<ConnId, BrowserId>`: added by `opened`, removed by `release`.
   - `on_open` takes the connection. It selects entries for this browser that nobody has claimed, claims them, returns their texts, and removes and saves nothing.
   - `opened(ctx, state, conn: ConnId)` removes the entries this connection claimed and saves the list only if something was removed. It then hands over any unclaimed entry of the same browser that arrived meanwhile.
   - `release(state, conn: ConnId)` clears this connection's claims, then hands the freed entries to another finished connection of the same browser, if there is one: otherwise that tab would wait for a new tab to open.
   - `on_returned` hands over only when a finished connection belongs to the browser. A registered connection is not enough: it is still writing its open frames, and text queued for it is lost if that write fails. Otherwise the entry stays saved.
   - `drain` skips claimed entries. The three hand-overs share one helper, which sends first and saves after.
4. `publish.rs`: register `opened` with `on_opened` and `release` with `on_close`. A failed write returns from `serve_socket`, whose drop guard runs the close hooks.
5. Correct the doc comments to say what "sent" means here: written to the socket.

**Preserve.** Hosted mode returns `None` first. An entry with no holder goes to the first tab. An unreadable state file still reports `input_unsaved`. Lock order is the returned lock, then the hub; hooks run without the hub lock.

**Existing tests.** Helpers that call `open_frames` and then expect the list to be empty must also call `hub().opened(&conn)`. Change only those helpers. `returned_contract_tests.rs` is an earlier plan's contract file: change its helper and no assertion.

**New tests** in `tests_returned.rs`: the saved file still exists after `open_frames` without `opened`; a tab that closes while opening leaves the text for the next; two tabs opening at once deliver it once; after `opened` the saved list is empty; text returned while a tab is opening is delivered once it has opened; when the claiming tab drops, an open second tab receives the text. Not covered, and said so in the doc comment: a tab that drops with the frame still in its queue.

**Contract file (never write):** `loom/src/plan_server/chat/returned_open_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::` and `... --lib plan_server::ws::` pass.
