# 09 — Hosted operation

Settled: 3e953db635c7 stub da362ff74081

Part of the [Planner Collaboration — Product Vision](index.md).

This section covers running a hosted planner over time, as its operator meets it: what the
planner does and does not do in a hosted environment, the repository it works in, the Claude
account it uses, how it stops, restarts and recovers, how long it keeps its records, and what is
left to the hosting environment. Starting hosted mode, its configuration and identity are
[section 01](section_01.md); live text and disk merges are [section 04](section_04.md); chats are
[section 05](section_05.md); versions are [section 07](section_07.md).

## What a hosted planner does

A hosted planner writes specs and plans and nothing more. It runs `loom plan`; nobody starts
`loom init`, `loom run`, a pressure run or Abandon run from it. The run dialog, the run and
pressure controls and the dashboard link of [feat-planner section 11](../feat-planner/section_11.md)
do not appear in hosted mode, and the planner refuses those actions if a request asks for them.
It never creates or switches branches, pulls, pushes or opens pull requests. Plans written in a
hosted planner are executed elsewhere, by whatever the hosting environment runs.

Every other planner capability of feat-planner (concept mode, file mode, drafting sessions,
refinement, summaries, checks) works in hosted mode, extended by sections 02 to 08.

## The repository

A hosted planner works in one project folder: the folder `loom plan` is started in, unless the
operator names another ([section 01](section_01.md#what-an-operator-configures)). The project
folder must itself be a git repository, because settling commits documents ([Commits](#commits))
and the version timeline is built on git history ([section 07](section_07.md)); a project
spanning several codebases keeps a repository at its top to hold `doc/`. A project may hold
further git repositories below that folder when it spans several services or codebases; Claude
sessions read across all of them, and the planner's documents live in the top repository's
`doc/`. A nested repository may be a git submodule of the top repository or an independent clone
the top repository ignores; the planner works with both. Its operator documentation recommends
submodules, because only they record which version of each codebase the project holds, so a
fresh clone, and whoever later runs the plans, gets the same layout. Requiring them would force
teams to restructure existing repositories before they could plan. The planner only reads nested
repositories: it never writes, commits or switches branches inside them. It works on whatever branch that
checkout has checked out and writes only the documents under `doc/` that feat-planner allows. It
refuses to start on a directory that is not a git checkout or on a loom stage worktree, as
solo mode does. One hosted planner serves one project, meaning the top repository together with
the repositories nested below it, and a project has at most one hosted planner. Two planners on
one project would each believe they own the files and overwrite each other's edits.

The hosting environment may change the checkout while the planner runs, for example by pulling
or committing on a schedule. The planner sees those changes as changes on disk and merges them
into open documents as edits, keeping people's edits ([section 04](section_04.md)). A change
that removes or renames a document someone has open shows them that the document is gone or
moved; the planner does not recreate it, because that would undo a deliberate deletion.

Running solo `loom plan` on the same project while a hosted planner serves it is refused: the
second planner names the running one and exits, as two solo planners do today.

## Claude sessions

The environment supplies Claude. The hosted planner runs `claude` as solo mode does, under the
account or API key the operator provides through the planner's environment; the planner neither
chooses nor manages the account and never shows the key to anyone. Planning sessions keep solo
mode's sandbox and write rules ([feat-planner section 12](../feat-planner/section_12.md)), and a
session cannot read the account's credentials.

A session reads the whole repository checkout, as in solo mode, including the documents of
every other feature. This is intended: features are not secret from each other, and every
signed-in person reads every feature in the planner anyway. Roles decide what a person may do in
a feature ([section 02](section_02.md)); they are not a confidentiality boundary. Anyone with access to the
repository itself reads every feature too.

Every person's turns run under that one account. The chat shows who started each turn
([section 05](section_05.md)), and the planner's operator log names the person for each turn it
starts, so an operator can attribute use.

The operator sets how many Claude turns may run at once across the planner with the "Claude
turns at once" setting ([section 01](section_01.md#what-an-operator-configures)); the default
is 4, so a new deployment cannot exhaust a shared account's rate limits by accident. The cap counts turns in progress (in chats, drafting sessions and summary rebuilds), not open
chats: a live chat whose Claude is waiting for the next message does not count against it.
A message addressed to Claude while the cap is reached, or the start of a new chat, waits in
its chat's queue, marked "waiting for Claude to be free", and starts in the order it was sent
once a turn ends. Idle chats do not count, because forgotten rooms would otherwise block
everyone.

## Commits

Mark settled commits the settled document on the checked-out branch, as in solo mode, so a
settled document is a commit people can point to. In hosted mode the commit's author
is the signed-in person who settled, with the name and email the sign-in provider supplies
([section 01](section_01.md#identity)); when the provider supplies no email, the author email is
the person's stable identifier at the planner's host name. The committer is the git identity the
hosting environment configures for the checkout. The planner commits only the documents it
names, on the checked-out branch, keeps the repository's hooks and signing, and never pushes.
The repository's history then says who settled without the planner, while the environment keeps
control of how its commits are signed.

Commits the hosting environment makes on the checked-out branch are ordinary commits to the
planner: they appear in each document's version timeline when the planner sees them
([section 07](section_07.md)).

Planning changes that are not settled are committed in either of two ways, and both are allowed
together. A feature's owners have a "Commit changes" action in that feature. It commits the
feature's changed documents on the checked-out branch, with the signed-in owner as author and the
environment's git identity as committer, as for a settle commit, and never pushes. It replaces
the run dialog's "Commit changes under `doc/`" of solo mode
([feat-planner section 11](../feat-planner/section_11.md)), which hosted mode does not show. The
hosting environment may also commit on its own schedule. People can then mark a meaningful point
while the environment keeps its schedule; the version timeline treats every kind of commit alike.

When `claude` is missing, not logged in, or the sandbox's prerequisites are missing, the planner
runs without Claude: nobody can address Claude, and people can still read, edit, comment, review,
settle and grant roles according to their roles. Unlike solo mode's read-only mode, documents
stay editable, because editing in a hosted planner does not depend on Claude. Every person sees a banner "Claude is not available on this planner. Contact
your administrator." The banner names nobody, since the planner does not know who runs it; the
operator log names what is missing and how to fix it.

## Operating the process

A hosted planner runs as one long-lived process in the foreground of its environment, the way
container platforms expect; the platform supervises and restarts it. For the operator it provides:

- **Health checks.** `/healthz` answers once the process is up; `/readyz` answers once the
  planner accepts sign-ins and edits, and stops answering when it begins to stop. Both carry no
  project data and need no identity, because platforms restart and route by them.
- **An operator log** on standard output: one line per lifecycle event (start, stop, a Claude
  turn started or ended with the person and feature, a refused request with its reason), and
  nothing per keystroke or message. Document text and chat content never appear in it, because
  logs often go to shared tools where confidential plans do not belong.
- **Upgrades by restart.** A new planner version is installed by stopping the old process and
  starting the new one; the restart rules below apply.

One process serves the whole planner; a hosted planner is not run as several copies behind a
load balancer in this feature. Availability comes from fast restart instead of redundancy: the
recovery target below makes a restart cheap, and one process keeps every person on the same
live state. Running several copies may be revisited in a later feature.

## Stopping

When the platform asks the planner to stop (SIGTERM, as on a redeploy):

1. Every browser shows a banner, "The planner is restarting", and new Claude turns and new
   chats are refused with that message.
2. Typing already made is written to the files.
3. Running Claude turns are asked to finish their current step and write their state into the
   documents, as solo mode's first Ctrl-C does.
4. The planner exits when the turns finish or when 25 seconds have passed, whichever is first;
   at 25 seconds it stops the remaining turns and gives them at most 3 more seconds. The operator
   cannot change this wait; its 28 seconds fit inside the 30 seconds Kubernetes allows by default
   before it kills the process.

A second SIGTERM, or the platform's kill, ends it at once, with the losses bounded by the
recovery rules below.

## Restart and recovery

After a hosted planner restarts, for any reason (a redeploy, a crash, the machine moving),
people can work again within 1 minute of the process starting. Open browsers reconnect by
themselves and need no new sign-in while the provider still vouches for them; each person comes
back to the document and place they had open.

At most the last 2 seconds of typing before the restart are lost. Everything else survives,
unless the restart installs a loom upgrade that changes how a kind of record is kept
([Records and retention](#records-and-retention)):
document text (it is in the files), superowner and owner levels and roles, chats and their messages, comments, suggested
edits, review requests and approvals, versions and inbox items.

A Claude turn running at the restart is shown in its chat as "interrupted by a restart", with
whatever it had written to the documents kept. Its permission prompt, if any, is withdrawn.
Messages waiting in the chat's queue stay queued, and the room can address Claude again; Claude
continues from the chat's record. The planner does not restart the turn on its own, because
that could repeat edits nobody asked for.

## Records and retention

The planner keeps two kinds of things:

- **Documents**, the Markdown files in the repository, with their history in git. The hosting
  environment decides how the repository itself is kept and backed up.
- **Records**: superowner and owner levels, roles, chats, comments, suggested edits, reviews and approvals, version
  attributions and inbox items. These live in the runtime directory the operator names in the
  configuration, outside the repository.

The runtime directory must persist across restarts and redeploys (a persistent volume on
container platforms); the planner refuses to start when it cannot write there. Losing it loses
the feature's discussion and roles, never document text. The operator backs up the runtime
directory and the repository together; the planner offers no backup or export of its own in this
feature.

Claude sessions cannot change the records: no session writes to the runtime directory, so an
agent cannot corrupt levels, roles, chats, comments, reviews or inbox items. Sessions also cannot
read the runtime directory. What a turn needs from the records, such as its chat's earlier
messages or the comments it was asked to address, the planner hands to it, and only from the
feature the turn belongs to.

Records are kept as long as their feature exists. They are not trimmed by age, count or size.

Loom does not convert records from one version to the next. When an upgrade changes how one kind
of record is kept, the planner starts that kind afresh at its next start and keeps every other
kind: an upgrade that changes how chats are kept empties the chats and leaves roles,
comments and reviews as they were. Levels and roles are cleared only by an upgrade that changes
them themselves; after one, the next person to sign in becomes superowner unless the
"Superowners" setting names them, and features without owners are run by superowners
([section 02](section_02.md#superowners-and-owners)). An operator who upgrades a
running planner should set "Superowners" first; the operator log says so at that start. Before it clears anything, the planner saves a
copy of all its records in the runtime directory, and the operator log names what was started
afresh and where the copy is. Document text is never affected, and versions stay in git, though
who contributed to them can be cleared.

A feature whose folders are missing from the checkout keeps its records, hidden, until its
folders return or a new feature takes its name
([section 02](section_02.md#deleting-a-feature)); its documents stay in git history.

The runtime directory holds identities, discussion and confidential plans: the planner creates
it readable only by its own account and never serves it as files.

## Security in operation

Every request carries an identity the sign-in provider vouches for
([section 01](section_01.md#requests-without-an-identity)), and every action is checked against
the person's role in that feature ([section 02](section_02.md)); nobody gains a role by guessing
a link. A chat's Claude reads every feature ([Claude sessions](#claude-sessions)), as every
signed-in person does. Planning sessions keep solo mode's sandbox and write rules,
and can neither read nor write the planner's records ([Records and retention](#records-and-retention)).
What a session writes into a chat is seen by every member who can read that chat, as in solo
mode every viewer sees the chat.

## Left to the hosting environment

The hosting environment, not the planner, decides and provides:

- the machine, container or cluster, and its size;
- TLS certificates, DNS and the reverse proxies;
- the sign-in provider itself and the organisation's accounts;
- the Claude account or API key;
- the checkout, its branch, and any pulling, committing on a schedule, pushing, branching and
  pull requests;
- running plans with `loom run`;
- backups of the repository and the runtime directory;
- monitoring beyond the health checks and the operator log.

## Open questions

None.

## Out of scope for this section

- Hosted configuration, sign-in providers and identity: [section 01](section_01.md).
- Feature creation, deletion and roles: [section 02](section_02.md).
- How disk changes merge into open documents, and the save timings: [section 04](section_04.md).
- Chat queues, permission prompts and stopping turns: [section 05](section_05.md).
- The version timeline built on git: [section 07](section_07.md).
- Running plans, pressure runs and `loom init`: outside this feature; see
  [feat-planner section 11](../feat-planner/section_11.md) for solo mode.
