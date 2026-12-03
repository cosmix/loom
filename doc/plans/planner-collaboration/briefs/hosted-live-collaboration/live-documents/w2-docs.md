# live-documents W2: the LiveDocs registry

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md`, the plan's
Decisions and D4, the "interface-drift:" memories and the "live-merge:" decision memory first.
You own only the files listed for W2. W1 changes the hub, the connection loop and the frame
codec in parallel; use `live::frame::{encode, decode, Kind}` and `PlanHub::send_binary_to_conn`
/ `send_binary_to_conns` as common.md and W1's brief pin them.

## Grounding

- Extension pattern: a route module contributes `routes()` and `install(&Arc<PlanContext>)`
  with one line each in `routes::all_routes()` / `routes::install_all()`; per-context state is a
  typed `Slot<T>` field in `loom/src/plan_server/services.rs`, reached through `ctx.services()`
  (there is no extension map: add a `live: Slot<Live>` field with a `live()` getter and a
  `set_live()` setter, copying how `text_store` is kept); batch hooks via `ctx.on_batch`; hub `on_close` hooks run when a
  connection ends (`ws/hub.rs`). Read `loom/src/plan_server/routes.rs` and one installer, e.g.
  `loom/src/plan_server/files/mod.rs`.
- Editability: `loom/src/plan_server/files/doc.rs` (`editable`, `lock_view`); path syntax:
  `planning::paths::check_relpath_syntax`; discovered documents: `TextStore::current`
  (`files/texts.rs`); no-follow writes: `fs::safe_replace::replace_no_follow(root, rel, bytes)`
  then `TextStore::refresh_path(root, rel)`.
- Wire: `plan_server/wire/message.rs` `PlanMessage` / `ClientMessage` (`deny_unknown_fields`,
  snake_case `type` tag) with fixtures round-tripped by `assert_fixture` and mirrored in
  `web/src/plan/api/schema.ts` (W3 mirrors; you add the Rust side and the fixture
  `wire/fixtures/live_opened.json`).
- yrs sync: the `yrs::sync` module (protocol messages, `Awareness`) of the version in
  `loom/Cargo.lock`; read its docs under `~/.cargo/registry`, never recall names.

## What to build

- `live/mod.rs`: `pub struct Live` (the service kept in `Services`' `live` slot: `docs: Arc<LiveDocs>`, `events:
  Arc<LiveEvents>`), `pub fn install(ctx: &Arc<PlanContext>)` (returns at once in solo mode),
  `pub fn on_binary(ctx, conn, bytes)` (looks up `Live` and calls `LiveDocs::frame`; solo: no-op),
  module declarations for `author`, `docs`, `frame` (+`frame_tests`), `merge`, `text`.
- `live/author.rs`: `Author` exactly as common.md.
- `live/docs/mod.rs` and siblings (`registry.rs`, `sync.rs`, `authorship.rs`, `events.rs`,
  `disk_io.rs`, `apply.rs`, `tests.rs`): every item of common.md's `LiveDocs` and `LiveEvents`,
  plus `LiveDocs::for_tests`, `open`, `frame`, `close`, `text` named in the stage's CONTRACT
  SURFACE line of the plan.
  - One entry per open path: `Mutex<Entry { doc: yrs::Doc, base: merge::Base, incarnation,
    subscribers: Vec<(ConnId, u16 channel, PersonId)>, spans: Vec<AuthorSpan>, dirty: bool }>`
    behind an outer `RwLock<HashMap<PathBuf, Arc<Mutex<Entry>>>>`. Never hold the outer lock
    while reading a file or sending; never hold an entry lock across disk I/O (read the file
    first, then take the lock and insert, re-checking for a racing open).
  - `open`: check syntax, discovery, and `ctx.access().require(&person, &Target::of_doc(rel), Action::ReadDocuments, false)` (solo: no check); build from the
    file with `merge::new_doc`; assign the connection's next channel number; return
    `live_opened { path, channel, incarnation, editable }` plus sync step 1 and the server's
    step 2.
  - `frame`: decode; channel must belong to this connection; kind Sync: step 1 → reply step 2;
    update → `require(.., Action::EditDocuments, false)` and `doc::editable` (locked documents refuse) then apply,
    record authorship from the transaction's delta (D4: inserted runs take the person's author;
    deleted runs leave a zero-length marker), mark dirty, fan the update out to the other
    subscribers with `send_binary_to_conns`, call `subscribe_edits` listeners with an
    `EditBatch` in old-text byte coordinates; kind DocAwareness: decode the awareness update,
    replace each state's `user` field with the connection's person (`{ id, name, colour }`;
    colour from the presence registry when installed, else index 1), re-encode, fan out.
  - `close` and the hub `on_close` hook: remove the subscriber; when the last one leaves emit
    `Written { reason: LastClose }` through the writer if one is installed (live-writing adds it;
    until then a dirty document is written by `disk_io` directly) and drop the entry.
  - `apply_as`: compute `text::diff::hunks(current, new_text)` and apply them as one transaction
    with the author's origin (UTF-16 conversion as in `merge`), fan out, record authorship; when
    nobody has the document open, write the file through `disk_io::write_text` and emit
    `Written`.
  - `disk_io::write_text(root, rel, text) -> Result<String /*normalized hash*/>`:
    `replace_no_follow` + `TextStore::refresh_path`, and record the hash in
    `LiveDocs::own_writes` so the watcher merge can skip it.
  - `LiveEvents`: subscribers wrapped in `catch_unwind`.
- Role drop: register with `hosted::membership::on_change`. On a `MembershipChange` for
  `RoleSubject::Person(id)` whose `role` is below `FeatureRole::Editor`, send that person's open
  channels in the feature `LiveMessage::RoleChanged { feature, role }`; on one for
  `RoleSubject::Group(_)`, recompute `ctx.access().role_of_id(..)` for every subscriber in the
  feature and send the same message to each whose effective role fell below editor. Channels stay
  open (a lowered person still reads), and later updates are refused by the per-update
  `EditDocuments` check, which also covers a group change the hook could not attribute. Edits
  already applied stay.
- `wire/live.rs`: `LiveMessage { Opened, EditRefused, RoleChanged, Refused }` and
  `LiveCommand { Open { path }, Close { channel } }`; one variant each in `PlanMessage` /
  `ClientMessage` (`Live(LiveMessage)`, `Live(LiveCommand)`); `ws/dispatch.rs` gets the arm, and
  `hosted/access/frames.rs` `scope_of` gets the `PlanMessage::Live` arm (the one connection it is
  sent to: these messages are never broadcast). Push with `hub.send_to_conn`, not broadcast.
- `routes.rs`: one line in `install_all` calling `live::install`.

## Tests

`docs/tests.rs`: open/close lifecycle, two subscribers see each other's updates, awareness
identity is rewritten, apply_as with and without subscribers, own-write hashes recorded, a
panicking event subscriber does not stop others, solo mode installs nothing. Contract tests in
`docs/contract_tests.rs` exist before you start; never edit them.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib -- plan_server::live::docs::
plan_server::wire::` passes. Report every public signature and every deviation from common.md.
