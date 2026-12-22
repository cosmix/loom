# Logic probe

The orchestrator's procedure for review-loop step 0: one `loom-logic-prober` run beside the
first review round.

## When to spawn

Spawn one prober when the stage description carries an `INVARIANTS:` line, or when the stage's
change touches a logic-risk area:

- parsing, serialization and format handling;
- state machines and lifecycle transitions;
- trust, permission and authorization decisions;
- a check on one copy of a resource followed by a use of another copy (check-then-use);
- numeric width, boundary and unit rules;
- concurrency, retry and partial failure;
- a rule written for one case and applied to a sibling case.

It runs once per stage, when the last writing worker returns, in the same message as the first review round, never on a re-review round. Its snapshot and restore cover its scope, the files its brief lists. Its report goes into the fix worker's brief with the round's findings and into the follow-up reviewer's brief; the first-round reviewers do not wait for it and never receive it. Integration-verify runs one over the
plan's changed files in those areas, beside its reviewers.

## The brief

Give the prober the changed files and state which source the list came from:

- Standard stage: `git diff --name-only "$(git merge-base HEAD <target>)"` (committed and
  uncommitted tracked changes; `<target>` is the signal's `**Target Branch**`) plus
  `git ls-files -o --exclude-standard` (new files).
- Integration-verify: the files its description names. A description that names none falls back
  to the standard stages' `files:` entries expanded with `git ls-files -- <entries>`, and the
  brief says the list is the declared scope.

Add the stage description's `INVARIANTS:` line, the acceptance criteria and the build command.
Spawn it by agent type, without `name`, as a foreground call (no `run_in_background`); a prober started in the background is waited on with `loom subagents watch`. Name `loom-logic-prober` in the brief, so `loom usage` never attributes the prober's transcript to an agent type its `INVARIANTS:` line quotes.

## Snapshot and restore

The stage's work is still uncommitted, so the snapshot is what protects it. It covers the
prober's scope only: the files its brief lists, never empty, because an empty `xargs` input
would list the whole tree. Take it from the worktree root once the last writing worker has
returned:

```bash
snap="$LOOM_SCRATCH_DIR/pre-probe"; mkdir -p "$snap"
printf '%s\0' <scope file> ... > "$snap/scope"
sum='command -v sha256sum >/dev/null && exec sha256sum -- "$@"; exec shasum -a 256 -- "$@"'
xargs -0 git ls-files -z -c -o --exclude-standard -- < "$snap/scope" | xargs -0 sh -c "$sum" sh > "$snap/before.sha" 2>/dev/null
{ xargs -0 git diff -z --name-only HEAD -- < "$snap/scope"; xargs -0 git ls-files -z -o --exclude-standard -- < "$snap/scope"; } > "$snap/dirty"
tar --null -T "$snap/dirty" -cf "$snap/dirty.tar" 2>/dev/null
```

The snapshot hides errors, so verify it from the same directory:

```bash
snap="$LOOM_SCRATCH_DIR/pre-probe"
{ xargs -0 git diff -z --name-only HEAD -- < "$snap/scope"; xargs -0 git ls-files -z -o --exclude-standard -- < "$snap/scope"; } 2>/dev/null | cmp - "$snap/dirty"
if check=$(mktemp -d "$snap/check.XXXXXX") && tar -xf "$snap/dirty.tar" -C "$check"; then
  xargs -0 sh -c 'check=$1; shift
    for p; do
      [ -f "$p" ] && [ ! -L "$p" ] || continue
      cmp -s -- "$p" "$check/$p" || printf "not in snapshot: %s\n" "$p"
    done' sh "$check" < "$snap/dirty"
  rm -rf -- "$check"
else
  echo "snapshot did not extract"
fi
```

Any output means the snapshot is incomplete: do not spawn the prober; follow `## Failure` with
`loom memory note "logic-probe: failed: snapshot incomplete"` and `none: snapshot incomplete`.
With no output, record `loom memory note "logic-probe: started"` and spawn the prober.

After the prober returns:

```bash
snap="$LOOM_SCRATCH_DIR/pre-probe"
sum='command -v sha256sum >/dev/null && exec sha256sum -- "$@"; exec shasum -a 256 -- "$@"'
xargs -0 git ls-files -z -c -o --exclude-standard -- < "$snap/scope" | xargs -0 sh -c "$sum" sh > "$snap/after.sha" 2>/dev/null
diff "$snap/before.sha" "$snap/after.sha"
```

Restore every path the diff names by the first rule that matches:

1. listed by `tar -tf "$snap/dirty.tar"`: `tar -xf "$snap/dirty.tar" -- <path>`;
2. listed in `dirty` and in `before.sha`: never check it out; tell the operator (note and brief);
3. present in `before.sha` (a tracked file that matched `HEAD`): `git checkout HEAD -- <path>`;
4. else (it did not exist before the probe): `rm -- <path>`.

Never run `git checkout` on a file the stage had already changed. A path the workers deleted is in
`dirty` but not in the tar or `before.sha`, so a prober that recreates it gets it removed.
Gitignored files (build output) and files outside the scope are outside the snapshot by design: the prober writes only to its scratch workspace, so a path it creates elsewhere is not detected.

When a path was restored, record
`loom memory note "mistake: loom-logic-prober changed <paths> in the worktree; restored from the pre-probe snapshot"`
and name the paths in the fix worker's brief and the follow-up reviewer's brief. After the restore, record
`loom memory note "logic-probe: done"`, or `loom memory note "logic-probe: failed: <reason>"`.

The first review round, and possibly the daemon's gate job, run while the prober works, so a stray prober write can change the tree under them. Restore the moment the prober returns, and dismiss a finding that cites a line the restore removed. A gate job that ended with a tree-moved error runs again at the gate.

## Failure

A prober that fails, stalls (`loom subagents watch` exit 2, 3, 5 or 6) or returns no
`## Probe Report` never blocks the review. Record it with `loom memory note` and do not respawn
it. Both the fix worker's brief and the follow-up reviewer's brief carry `## Probe Report` with the line `none: <reason>`. A prober still running after watch exit 2 or 6 is stopped with `TaskStop` and confirmed stopped before the after-hash and restore run, so it cannot write after the restore.

## Recovery

A session resuming the stage before its first review round reads the notes; it never reruns a probe:

- `logic-probe: started` without `logic-probe: done` or `logic-probe: failed`: do not respawn
  the prober, because its scratch snapshot belonged to the dead session. Run
  `git status --porcelain`, name any path you cannot attribute to the workers in the fix
  worker's brief and the follow-up reviewer's brief, and give both `## Probe Report` with
  `none: prober interrupted at a session handoff`.
- `logic-probe: done` with no recorded review round: both briefs carry `## Probe Report` with
  `none: report lost at a session handoff`; `logic-probe: failed: <reason>` with no recorded round: `none: <reason>`.

## Pasting the report

Paste the prober's whole `## Probe Report` section, under the same heading, into
the fix worker's brief with the round's findings and into the follow-up reviewer's brief. The follow-up reviewer is a `loom-code-reviewer`: never paste the report into a brief for another agent type, such as an integration-verify dimension run by an engineer agent, whose output records no review round. First-round reviewers never receive it. Do not name the prober's agent type in the follow-up reviewer's brief:
`loom usage` cannot attribute a reviewer prompt that names two agent types.
