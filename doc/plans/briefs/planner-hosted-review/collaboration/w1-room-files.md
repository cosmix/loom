# W1: room posts carry uploaded files; uploads remember who sent them; more review candidates

Read `doc/plans/briefs/planner-hosted-review/common.md` first (decisions D11 and D13).

You are a codex unit (gpt-6.2-sol: this piece is security-sensitive). Run no git command that
changes state and touch no `.loom/` path. Run only the tests named below.

## Files you own

- `loom/src/plan_server/uploads/**`
- `loom/src/plan_server/collab/rooms/post.rs`, `loom/src/plan_server/collab/rooms/post/**`
  (except the new contract file below)
- `loom/src/plan_server/collab/reviews/candidates.rs` and its tests
- `loom/maintainability-baseline.txt` (lower your own rows only)

Do not edit `loom/src/plan_server/collab/rooms/file_attach_contract_tests.rs` (frozen contract).

## Current behaviour (read each before changing it)

- `collab/rooms/post.rs:33` `attachments: Vec<DocumentAttachmentInput>`; `:84-100` resolves them
  (at most `MAX_ATTACHMENTS`) and appends authorized thread lines. A file attachment cannot be
  posted to a room at all.
- `plan_session/attachments/mod.rs:62-109`: `FileMeta`, `AttachmentInput` (untagged: `File` or
  `Document`), `FileAttachmentInput { kind: file, id, name }`, `AttachmentError::UnknownFile`. Find
  how the solo chat resolves a `FileAttachmentInput` into an `Attachment` (`rg -n 'UnknownFile'
  loom/src`) and reuse that path.
- `uploads/mod.rs`: `POST /api/attachments` stores a file and answers its id; hosted access is
  `check_upload_access` (`:94-110`). Nothing records who uploaded a file.
- `collab/reviews/candidates.rs`: `people::suggest(.., 10)` filtered by role.

## Change

1. Uploads remember their uploader in hosted mode: store the uploading person's id with the file's
   stored metadata (read how metadata is stored now; extend that record, no new store). Solo
   uploads record no person.
2. Room posts take `attachments: Vec<AttachmentInput>`. A file input resolves through the solo
   path only when the stored file's uploader is the posting person; any other case (no such id, no
   recorded uploader, another person's upload) answers exactly as an unknown id does
   (`UnknownFile`), so a guessed id never reveals that a file exists. Document inputs behave as
   today. `MAX_ATTACHMENTS` counts both kinds.
3. Keep the post wire shape backward-identical for document inputs (the web sends the same JSON for
   them).
4. Raise the review candidate cap from 10 to 50.
5. Tests beside the code: a hosted post with the poster's own upload delivers a message whose
   attachment block names the file; a post with another person's upload id is refused with the
   unknown-file answer and nothing is queued; a mixed post of one file and one document; the
   candidate list returns more than 10 people when they exist.

## INVARIANTS

- A person can attach to a room only bytes they uploaded themselves.
- The refusal for another person's id and for a missing id is byte-identical.
- No path from the client ever reaches the filesystem; ids are validated in shape before lookup.

## Rules (loom-rust skill, quoted)

- No `unwrap`/`expect` outside tests; errors carry context.
- Functions at most 50 lines, files at most 400 lines.
- `cargo fmt` clean, `cargo clippy --all-targets -- -D warnings` clean.

## Verify

```bash
cargo test --manifest-path loom/Cargo.toml --lib plan_server::collab::
cargo test --manifest-path loom/Cargo.toml --lib plan_server::uploads::
```

Write `report.md` beside your work: what changed, the test output summary, anything unresolved.
