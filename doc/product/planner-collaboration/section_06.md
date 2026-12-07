# 06 — Comments, reviews and approvals

Settled: 675323b275ef stub 2131347fe560

Part of the [Planner Collaboration — Product Vision](index.md).

This section covers the asynchronous side of hosted collaboration: comment threads anchored to
passages, suggested edits, resolving and reopening threads, review requests, Approve and Request
changes, stale approvals, and Mark settled. It leans on [section 02](section_02.md) for who may do
what, [section 04](section_04.md) for how text moves under live editing, [section 07](section_07.md)
for versions and comparisons, and [section 08](section_08.md) for the inbox items it raises. It
refines feat-planner [section 10](../feat-planner/section_10.md) ("Approval", "Settling a
document", "Read-only viewers") for hosted mode. Everything here is hosted mode only; solo mode
keeps feat-planner's behaviour unchanged.

## Comments are records

Comment threads, replies, suggested edits, review requests and review answers are kept as records
of the feature, apart from the documents and apart from live-editing state. They survive a
restart, outlive any editing session and are kept as long as the feature exists (vision,
"Retention"; [section 09](section_09.md#records-and-retention) owns how the operator meets retention). A document's
Markdown file never contains comments or review marks: the file holds only the document.

A new comment, reply, resolve, review answer or accepted suggestion reaches every other person
present in the feature within 1 second at the 95th percentile. Comments are read, not watched
live, so they need not meet the 200 ms pointer target, but a person replying in a conversation
must see the other side promptly.

## Comment threads

A **comment thread** is a conversation about one **passage** of one document.

- **Starting a thread.** A person with comment rights ([section 02](section_02.md#role-permissions)) selects text
  in a document's reading view (file mode or a source passage in concept mode) or in the editor
  and chooses **Comment**. The selection becomes the thread's passage, and the person writes the
  first comment. A thread can also be started on the document as a whole from its header; such a
  thread has no passage and is a **document-level thread**.
- **What can carry comments.** Source documents under `doc/` that the feature shows: the vision,
  product sections, the metaplan, plans and their briefs, and their summaries, as
  [Comments on summaries](#comments-on-summaries) describes.
- **Replies.** Anyone with comment rights may reply. Replies are a flat list under the first
  comment, oldest first. Nested replies add little on passages this short.
- **Content.** A comment is Markdown, at most 10,000 characters, rendered like chat text. A comment
  may mention a member with `@` and their display name; the composer offers only the feature's
  members and says under the text, "Write @name to notify someone", and a mention raises an inbox
  item for that person ([section 08](section_08.md)). A
  reply raises an inbox item for everyone who wrote in the thread.
- **Editing and deleting.** The author of a comment may edit or delete it. An edited comment shows
  "edited" with the time. A deleted comment leaves "Comment deleted" in its place so the replies
  still read in order; deleting the first comment of a thread with no replies removes the thread.
- **Attribution.** Every comment shows its author's display name, avatar and identity colour
  ([section 01](section_01.md), [section 03](section_03.md)) and when it was written.

### Where threads show

- **In the document.** The passage of each open thread is underlined in the reading view and in
  the editor in a neutral highlight, and a marker in the margin opens the thread beside the text.
  Below 900px the thread opens as a sheet over the text. Document-level threads sit at the top of
  the document's margin.
- **The comments panel.** Each document has a comments panel listing its threads, newest activity
  first, filtered by Open, Resolved and All, and by "mentions me" and "mine". The feature has the
  same panel across all its documents.
- **Counts.** The navigation tree entry and the document header show the number of open threads,
  beside the open-questions count feat-planner section 10 already shows.

## How a thread follows its passage

A thread's passage follows the text as people, Claude and changes on disk edit the document
([section 04](section_04.md#positions-follow-edits) defines how edits move text). Text inserted inside the passage
becomes part of it; text deleted from it leaves it. The thread keeps the passage's text as it was
when the thread started and shows it as a quote. A thread does not flag that its passage has
changed since; the quote beside the current text shows it.

- **Passage removed.** When the whole passage is deleted, the thread moves to the document level
  marked "passage removed", still showing its quote. It stays open until someone resolves it.
- **Document moved or removed.** A document loom itself moves keeps its threads. A document that
  disappears from the feature keeps its threads in the feature's comments panel, marked
  "document removed", where they can still be read, replied to and resolved.

## Comments on summaries

Most people read a feature through its summaries, so threads show and start there too. A summary
is rebuilt from its sources, so a thread never belongs to summary text; it belongs to the source
passages a summary sentence cites (feat-planner [section 05](../feat-planner/section_05.md)).

- **Starting from a summary.** Selecting a summary sentence, or text within one, and choosing
  **Comment** starts a thread on the source passages that sentence cites. The thread keeps the
  summary sentence as written then, as a second quote beside the source quote, so a reader sees
  what the commenter was reading. When the sentence cites several passages, the commenter picks
  one, or the whole set, from a short list before writing.
- **Showing on a summary.** Each summary sentence whose cited passages have open threads shows a
  comment marker after its marks, with the count. Pressing it opens the threads beside the
  sentence, readable and answerable in place, without opening the source. Document-level threads
  show at the top of the summary's margin, as on the source.
- **Overviews.** Product overview and plan opening levels show the total of open threads under
  each sentence, from all the passages it draws on; pressing it opens the list.
- **After a rebuild.** Threads follow their source passages, so a rebuilt summary shows them on
  whichever new sentences cite those passages. A thread no sentence cites any more shows at the
  summary's top under "not in the summary", so it is never lost from view. Anchoring on sources
  keeps threads alive across rebuilds; the second quote keeps the reader's context.

## Suggested edits

A comment may carry a **suggested edit**: replacement text for the thread's passage. Anyone with
comment rights may suggest an edit. The thread shows the suggestion as a rendered diff of the
passage, the current text against the suggested text.

- **Accept** and **Reject** are offered to editors and owners ([section 02](section_02.md)).
  Accepting replaces the passage's current text with the suggestion as one edit in the live
  document, so everyone with it open sees it arrive ([section 04](section_04.md)). The version
  history credits the edit to the suggester, accepted by the person who accepted it
  ([section 07](section_07.md)).
- **When the passage changed.** If the passage's text no longer matches the text the suggestion
  was written against, Accept first shows the passage now, the passage then, and the suggestion,
  and asks the person to confirm, since accepting blindly would silently undo someone's later
  edit, which the vision forbids. A suggestion on a removed passage cannot be accepted.
- **After the answer.** An accepted or rejected suggestion shows who answered and when. Accepting
  resolves the thread; rejecting leaves it open for discussion.
- **Locked documents.** On a locked plan (running, done, retired or archived) suggestions can be
  written and read but not accepted, since a locked document takes no edits.
- A plan whose accepted suggestion leaves validation errors gets feat-planner section 06's
  "Save with errors" confirmation before the edit applies.

## Resolving and reopening

- **Resolve** closes a thread: it leaves the document's highlights and the open count and moves
  to the Resolved filter. **Reopen** returns it to open. Editors and owners may resolve or reopen
  any thread; a commenter only a thread they started
  ([section 02](section_02.md#role-permissions)).
- A resolved thread records who resolved it and when. A reply to a resolved thread from someone
  who may not reopen it stays in the thread and does not reopen it; the thread's open count is
  unchanged.
- Resolved threads are kept for the life of the feature, like open ones.

## Threads and Claude

Claude does not write in comment threads, and addressing `@claude` in a comment does nothing; the
composer does not offer Claude as a mention. Editors and owners take a thread into a chat with
**Add to chat**, which attaches the passage as feat-planner section 10 describes, together with
the thread's comments, so Claude reads the discussion and edits the document there
([section 05](section_05.md)). Claude acts in chats, where turns, prompts and stopping are
defined; a second place where it acts would duplicate all of that. Revisit `@claude` in threads if teams
find the extra step slows review.

Comments replace feat-planner's **Send to author** in hosted mode: a commenter or viewer has no
author to send to, since nobody holds the documents. Commenters comment; viewers read.

## Review requests

An owner requests review of a document from named members.

- **Which documents.** Any document that can be settled: the vision, a product section, the
  metaplan or a plan without a lifecycle prefix.
- **Asking.** An owner always sees a **Request review** button, with a clipboard-check glyph and
  its words, among the actions in the heading of a document that can be settled, whether or not
  anyone has been asked. It opens the picker directly: a scrolling list of up to 50 people, each
  row a checkbox, the avatar, the name and the person's role, and an optional note of at most
  1,000 characters. Each named person gets an inbox item ([section 08](section_08.md)). Viewers
  cannot be asked, because they cannot answer; the picker shows them greyed with their role. The
  list holds people who have opened this planner; with none, it says that people appear once they
  have opened the planner. In an open planner everyone is an owner, so everyone sees the button.
- **The review panel.** The heading also shows a review status beside the button: "Reviews" while
  nobody has been asked, then a summary, for example "2 of 3 approved · 1 stale". It opens the
  review panel, which keeps its own quiet Request review: every reviewer asked, with their state
  (requested, approved, changes requested, stale), the version their answer was given on, and
  when, followed by members who answered without being asked, marked "unrequested". Anyone in the
  feature sees the panel.
- **Withdrawing.** An owner may withdraw a request from one reviewer or all of them; the reviewer's
  inbox item closes. Answers already given stay in the record. A reviewer whose role drops to viewer
  shows as "withdrawn: can no longer comment" ([section 02](section_02.md#changing-roles)).

## Approve and Request changes

A reviewer answers **Approve** or **Request changes** from the review panel or the inbox item.
Any member with comment rights or more may also answer on a document that can be settled without
being asked, from the review panel; the answer is listed as unrequested and follows the same rules.
A teammate who read the document closely can say so on the record.

- **The answer is versioned.** Each answer records the reviewer's name and the version of the
  document current when they answered ([section 07](section_07.md)). The panel links to that
  version.
- **Request changes** requires a comment. It starts a document-level thread holding that comment,
  marked as a change request, so the discussion follows the usual thread rules, since a request
  with no reason gives the owner nothing to act on. **Approve** takes an optional note,
  shown in the panel.
- **Changing an answer.** A reviewer may answer again at any time; the latest answer is their
  state and earlier ones stay in the panel's history.
- Each answer raises an inbox item for the owner who requested it; an unrequested answer raises
  one for every owner of the feature ([section 08](section_08.md)).

## Stale approvals

An approval is **stale** once the document changes after the version it was given on: the panel
shows "Approved on version 14 · stale" with a **See what changed** link that opens the comparison
from the approved version to the current one ([section 07](section_07.md)). The reviewer can
approve again from that comparison in one press.

- Any new version makes an approval stale, whoever made it, Claude included. For a plan, a change
  to its brief bundle also counts, since a plan is settled together with its brief.
- A change that restores the document to the exact text approved does not make the approval
  current again; the reviewer approves again. An approval is an act on a version, and the record
  stays simple to read.
- **Request changes** does not go stale. When the document changes after it, the panel adds
  "document changed since" so the reviewer knows to look again.

## Settling

**Mark settled** works as feat-planner section 10 describes, with these hosted rules:

- **Owners only.** Mark settled, Unsettle, **Settle all specs** and **Settle all plans** are owner
  actions ([section 02](section_02.md)).
- **The settle names a person.** The document's settle state shows who settled it and when, for
  example "Settled by Dana Reyes · 3 days ago", and the settle is a version in the timeline
  ([section 07](section_07.md)).
- **The dialog shows the reviews.** Mark settled opens a dialog listing each reviewer's state,
  current and stale approvals separately, open change requests, and the number of open threads,
  next to the unconfirmed decision markers and open questions feat-planner already lists. The
  owner confirms or backs out.
- **Not gated.** No approval is required and no change request blocks the settle. The decision
  stays the owner's.
- **The settle records the reviews.** The settle saves each reviewer's state at that moment
  (approved, stale, changes requested, requested, unrequested answers included) and the number of
  open threads. The timeline shows this snapshot with the settle, so a later reader sees what the
  owner settled against without reading the panel's history.
- **Reviews after a settle.** Settling does not close review requests or answers. A reviewer who
  approves after the settle approves the settled version.

A settle still commits in hosted mode, with the person who settled as the commit's author
([section 09](section_09.md#commits) owns how).

## Deferred to planning

- Not everything can be stored in Yjs blobs. (User constraint, from the vision.)

## Open questions

None.

## Out of scope for this section

- Who holds which role and what each role may do: [section 02](section_02.md).
- How edits move text, and merging changes made on disk: [section 04](section_04.md).
- Taking a passage into a chat, turns and what Claude reads: [section 05](section_05.md).
- Versions, the timeline and the comparison view: [section 07](section_07.md).
- The inbox and how its items read and clear: [section 08](section_08.md).
- Retention mechanics, restart and settle commits in hosted mode: [section 09](section_09.md#commits).
- The `Settled:` line, its hashes, the settle commit's rules in solo mode, and plan validation:
  feat-planner sections [03](../feat-planner/section_03.md), [06](../feat-planner/section_06.md)
  and [10](../feat-planner/section_10.md).
