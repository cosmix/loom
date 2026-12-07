# 07 — Version history

Settled: 019714cc06cf stub 4d0939df7948

Part of the [Planner Collaboration — Product Vision](index.md).

This section covers the attributed version timeline of each document in a hosted feature: when a
version is made, how it names who changed what, comparing any two versions, and restoring one. It
leans on [section 04](section_04.md#writing-to-disk) for live edits and changes made on disk,
[section 02](section_02.md) for who may restore, [section 03](section_03.md) for identity colours,
and [section 06](section_06.md), whose approvals and threads point at versions. It refines
feat-planner [section 06](../feat-planner/section_06.md) ("Diffs") and
[section 10](../feat-planner/section_10.md) ("Undoing a turn's edit", "Changes since settled") for
hosted mode. Solo mode keeps feat-planner's turn diffs, uncommitted diff and comparisons unchanged.

## What a version is

A **version** is a saved state of one document's text, with the time it was made, what made it
and who contributed to it. Every document the feature shows under `doc/` has a **version
timeline**. The text of a version is the file's text at that moment: versions are states of the
Markdown file, never of a separate copy (vision, "The files are the documents").

## When a version is made

The planner makes a version of a document when, and only when, its text changed since the
document's last version and one of these happens:

| Moment | Kind shown | Contributors |
| --- | --- | --- |
| Nobody has edited the document for the version pause (45 seconds by default), or the last person editing closes it | Edit | everyone whose edits it holds |
| A Claude turn starts | Edit | everyone whose edits it holds, so the turn starts from a clean version |
| A Claude turn that changed the document ends | Claude turn | Claude, with the chat and the person whose message started the turn, plus anyone who edited meanwhile |
| An owner settles or unsettles it | Settle | the owner, plus anyone whose edits it holds |
| A commit that touches it appears on the checked-out branch | Commit | the commit's author as git records it, with its short id and message |
| A person restores an earlier version | Restore | the person who restored, naming the version restored |
| A change on disk, or an offline editor's buffered edits, is about to merge in | Edit | everyone whose edits it holds, so the text before the merge is recoverable |
| The file changed on disk outside the planner and Claude | Repository change | "repository change" |

The version pause is 45 seconds unless the operator sets another
([section 01](section_01.md#what-an-operator-configures)): shorter pauses fill the timeline with
versions a few words apart; longer ones merge separate people's work. A settle, restore or turn
end always makes a version, even after a few seconds of editing, so each of those moments can be
compared exactly.

A turn that edits several documents makes one version of each, all named after the same turn.
Commits made from the planner and commits made outside it, by the hosting environment or a person
at a shell, appear alike as Commit versions once the planner sees them on the branch it works on
([section 09](section_09.md) owns how the repository is handled). Commits on other branches do not
appear: they hold text the planner never shows.

## Who changed what

Each version names its contributors: people by display name and avatar ([section 01](section_01.md)),
Claude as "Claude" with the chat it worked in and the person who addressed it, and changes from
outside as "repository change" or the commit's author ([section 04](section_04.md#who-made-an-edit)).
Writes the planner makes on a person's behalf (the `Settled:` line, an accepted suggestion, a
restore) are that person's. An accepted suggested edit names the
suggester and the person who accepted it ([section 06](section_06.md)).

Attribution goes down to the change: in a comparison, each changed passage is marked with the
identity colour ([section 03](section_03.md)) of whoever made it and names them on hover or tap.
Claude's passages are marked in Claude's orange; a person's colour may be the same, and the name on
hover tells them apart. When several people changed the same
words, the comparison names the last one. "Who changed what" is only useful at the level of a
passage; a list of names per version does not say who wrote the sentence a reader doubts.

## The timeline

A document's **History** action opens its timeline beside the reading column: versions newest
first, each with its time, its kind, its contributors and its added and removed line counts.

- Settled versions carry the settle mark and the reviewers' states saved at the settle
  ([section 06](section_06.md#settling)), and versions a reviewer approved or asked changes on
  carry the reviewer's avatar ([section 06](section_06.md)).
- The timeline filters by kind and by person, so a reviewer can show only Claude turns, or only
  one teammate's edits.
- Anyone in the feature, viewers included, can open any document's timeline.
- The first 50 versions open within 1 second, and older ones load as the reader scrolls.

The feature's history page lists every document's recent versions together, newest first, and
includes documents that no longer exist, whose timelines stay readable: a document
deleted by mistake must still be recoverable, which the vision's durability target requires.

## Comparing versions

Anyone in the feature can **compare** any two versions of a document. The comparison uses
feat-planner section 06's diff views: rendered Markdown with the changed words marked, and a
**Source** toggle for the side-by-side or inline source view, scrolled to the first change. A
comparison of documents up to 1 MB opens within 2 seconds.

- **Picking versions.** In the timeline the reader picks any two versions, or one version, which
  compares it with the version before it. A **Compare with current** action compares any version
  with the document now.
- **Named comparisons.** The places that already offer a diff open a comparison of versions:
  - *What a turn changed*: from the version made when the turn started to the version made when
    it ended. Because both are versions, turn diffs survive a restart in hosted mode, where
    feat-planner keeps them only for the server's lifetime.
  - *Changes since settled*: from the version of the last settle to now, a choice of See what
    changed ("Since you settled it"), opened in a dialog over the page the reader is on. A section
    built by a plan adds "Since PLAN-x was built" to the same button's menu. A reader who does
    not own the document sees the button with the build comparisons alone.
  - *Changed while open*: from the version the reader last had on screen to now, when the document
    changed while they were away from it.
  - *Since you last looked*: from the version the person last saw to now, per person in hosted
    mode ([section 08](section_08.md#what-changed-since-you-last-looked)).
  - *Since my approval*: from the version a reviewer approved to now ([section 06](section_06.md),
    "Stale approvals").
- **Uncommitted changes** stay as feat-planner describes: the current file against `HEAD`.
- Comparisons are read-only, and their source view keeps **Add to chat** for editors and owners.

## Restoring a version

Editors and owners ([section 02](section_02.md)) can **restore** a version from the timeline or
from a comparison. Restoring makes the document's text that of the chosen version and creates a new
Restore version; nothing in the timeline is removed, so a restore can itself be undone by restoring
the version before it.

- **Live documents.** A restore arrives in the open document as one edit, like any other
  participant's ([section 04](section_04.md)). The confirmation names the people who have the
  document open and any running Claude turn that has changed it, and the person may go ahead.
  Nobody holds the document, so the restore cannot wait for the others; telling the restorer who
  will see their text change is the fair warning.
- **Edits made while confirming.** Edits that reach the document between opening the confirmation
  and pressing Restore are replaced too; the confirmation updates its list of what will be
  replaced as they arrive.
- **Restoring single changes.** From a comparison, an editor or owner can revert one changed block
  instead of the whole version: that block's text goes back to the older side. It is a Restore
  version naming the block. With several people writing at once, undoing one wrong change must not
  cost everyone else's.
- **The settle line stays.** A restore never brings back or removes a `Settled:` line: the
  document keeps the line it has now, and only Mark settled writes it ([section 06](section_06.md)).
  A restored settled text therefore reads settled again only if its text matches what was settled.
- **Plans.** A restored plan with validation errors gets feat-planner section 06's "Save with
  errors" confirmation. A locked plan cannot be restored, since it takes no edits.
- **Removed documents.** Restoring any version of a document that no longer exists recreates the
  file at its last path.

A restore is a change like any other: summaries built on the document go stale and rebuild as
feat-planner section 04 describes, and approvals of earlier versions go stale
([section 06](section_06.md)).

## How long history is kept

Every version of every document in a feature is kept for as long as the feature exists, including
the versions between commits; no version is thinned out or expires. Every saved state is
recoverable from history (vision, "Durability"). A version survives a restart of the hosted
planner; at most the last 2 seconds of typing before a restart are lost, as the vision's recovery
target allows, and those never became a version. What happens to history when a feature is
deleted, and how the operator meets retention, belong to
[section 09](section_09.md#records-and-retention).

## Deferred to planning

- Version history piggybacks on git. (User constraint, from the vision.)
- Not everything can be stored in Yjs blobs. (User constraint, from the vision.)

## Open questions

None.

## Out of scope for this section

- How live edits and changes on disk merge, and when the file is written: [section 04](section_04.md).
- Who may restore and compare: roles in [section 02](section_02.md).
- Identity colours: [section 03](section_03.md).
- Approvals, threads and settling that point at versions: [section 06](section_06.md).
- Activity and "since you last looked": [section 08](section_08.md#what-changed-since-you-last-looked).
- Repository handling, commits, retention mechanics and restart: [section 09](section_09.md).
- Solo mode's turn diffs, uncommitted diff and diff views: feat-planner
  [section 06](../feat-planner/section_06.md) and [section 10](../feat-planner/section_10.md).
