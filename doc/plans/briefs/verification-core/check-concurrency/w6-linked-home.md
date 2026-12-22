Read doc/plans/briefs/verification-core/common.md first, in full: decisions D2.3, D2.4, D2.7 and D2.8 and the rules bind you. This brief is otherwise self-contained.

# check-concurrency / w6-linked-home

Statements about the repository were read at 3d7d3271f, before plan 1 (`PLAN-tail-and-shape`) and this plan's `verification-skeleton` stage ran. Both rewrite files named here. Before you edit, run `loom map --outline <file>` on every file you own and read the ranges again; anchor every edit by symbol or sentinel, never by line number. A name this brief takes from plan 1 or from the skeleton that you do not find at the stage base: stop and report the name you found; change no decision on your own.

Rules that bind every worker of this stage: production files at most 400 lines and functions at most 50 (`loom/tests/maintainability.rs`); no compatibility code; comments, test names and messages hold for a project in any language (a check command, a checkout, its build output), with a toolchain named only where a test needs one; errors are `anyhow::Result` with `.context(..)`; log through `tracing`, never `println!`; no names of people, no home or scratch paths. You write no git and nothing under `.loom/`. A test that spawns or signals a process owns it through `crate::test_stand_in` and passes `cargo test --manifest-path loom/Cargo.toml --test integration stand_in_signal_guard`.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. Independent of the other workers: no API of theirs, none of yours that they call.

## Problem

D2.3 runs a stage's criteria at the same time, and a test job (stage `worker-tests`) runs beside a gate job in the same worktree. Commands of one tree then race on per-tree state loom prepares for each command. At 3d7d3271f one such state exists: the persistent Linked Cargo home of a tree, used where the host's tool home overlaps the tree and so cannot be remapped (`os_confine/scratch.rs::CargoScratch::build`, `CargoHome::Linked` with `stable_cargo_home(tree)`, one directory per canonical tree under the first scratch root). Each command's `populate` (`scratch/linked_home.rs::populate`, called from `CargoScratch::populate` in `confine.rs::spawn_retaining_resources`) deletes every entry it does not manage, which removes what a sibling command running at that moment wrote there (downloads land in the home when the host lacks a source, as the module doc says), and `link_source` notes the race ("Concurrent commands for one tree may race here"). The reset exists for security: an agent of the same user can write the home between commands, and a planted `config.toml` would change what every later command for the tree runs.

Other per-command setup was read and needs nothing: the bubblewrap or Seatbelt arguments, the scratch directory, `TMPDIR` and the sccache socket are fresh per command (`confine_host.rs::wrap`, `scratch.rs`); the stage cache root's `ensure` is idempotent; `DeveloperTools::detect` is cached behind a mutex; the scratch reclaim sweep runs once per process; pass-cache writes take a file lock; each anchor's control FIFO has its own random name.

## Files you own

- loom/src/os_confine/scratch.rs
- loom/src/os_confine/scratch/linked_home.rs
- loom/src/os_confine/scratch/linked_home_tests.rs (new; declared at the end of linked_home.rs as `#[cfg(all(test, unix))] #[path = "linked_home_tests.rs"] mod tests;`)

## The design (settled)

1. A lock file beside the home: `<home>.lock` (same parent, the scratch root), opened `O_RDWR | O_CREAT | O_NOFOLLOW | O_CLOEXEC`, mode 0600; an entry that is not a regular file owned by this user is an error, as `open_home` treats the home itself.
2. `populate` for a Linked home takes `LOCK_EX` on it, blocking, before the reset, and returns the locked descriptor; `CargoScratch` keeps it (a field `home_lock: std::sync::OnceLock<OwnedFd>`, set in `populate(&self)`) until the scratch is dropped, which happens after the command's processes are retired and its output collected. So commands sharing one Linked home run one at a time, across threads of one job and across processes (a gate job and a test job), and each still starts from a reset home. A Mounted home (a private directory per command) and a Host home take no lock.
3. The wait on this lock is a shared resource wait like a build tool's own lock: D2.3, "two commands that share a lock wait on it by themselves". It happens while the command holds its check slot (the slot is taken first, in `run_prepared_live`, before the spawn); every command takes the slot first and this lock second, so the order cannot cycle. The slot-wait clock does not see this wait, so it counts against the job's deadline, though not against the command's own timeout; a test job, whose deadline is its timeout plus 120 s, can therefore end as timed out without having run when a gate job holds the home that long. It happens only on a host whose package home lies in the tree or is unknown (the Linked case). Say so in the module doc as a known limit. An agent that holds the lock file open can stall its own stage's commands; it gains nothing it could not already do to its own gate, and the reset still runs before every command loom starts.
4. Rewrite the comment of `link_source` and the module doc's "Residual" paragraph to the new truth: the reset and the command run under the home's lock; entries an agent writes while a command runs are still not removed until the next command's reset.

## Tests (names pinned)

linked_home_tests.rs, with a temporary home and lock path:
- `a_second_populate_waits_until_the_first_holder_drops`: thread A populates and holds the lock; thread B's populate does not return until A drops it (poll a flag for a bounded time; then drop A; B returns).
- `a_planted_lock_symlink_is_refused`: `<home>.lock` as a symlink to a file elsewhere makes `populate` an error and writes nothing through it.
- `a_reset_still_removes_an_unmanaged_entry`: an unmanaged file written after A dropped is gone after B's populate.

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --edition 2021 --check loom/src/os_confine/scratch.rs loom/src/os_confine/scratch/linked_home.rs loom/src/os_confine/scratch/linked_home_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib os_confine::scratch
wc -l loom/src/os_confine/scratch.rs loom/src/os_confine/scratch/linked_home.rs
```

## Traps

- `populate` takes `&self`; keep it so (`confine.rs`, at 400 lines, calls it and is not yours).
- Never hold the lock across a call that can block on another loom lock.
- `scratch.rs` keeps non-unix builds compiling: the lock is `#[cfg(unix)]` as `linked_home` is.

## Report

Files changed with line counts; each command and its result; anything left undone.
