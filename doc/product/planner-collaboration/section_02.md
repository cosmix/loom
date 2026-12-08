# 02 — Features, membership and roles

Settled: c22b1ed42d58 stub 9e84cc38780e

Part of the [Planner Collaboration — Product Vision](index.md).

This section covers, for hosted mode, who may do what: the planner-wide superowner and owner
levels, creating features, the four roles a person holds on each feature, the single table of what
each role may do, granting and changing roles, group roles, and what every person can see. It
leans on [section 01](section_01.md) for how a person's identity, display name, avatar and groups
reach the planner. Sections 03 to 08 cite the [role permissions](#role-permissions) below instead
of restating them. Solo mode has no members or roles and stays as the planner is today
([feat-planner section 02](../feat-planner/section_02.md#several-people-one-author)), except
that it has no Share control ([vision](index.md#decisions)). An open hosted planner, run without
a sign-in provider, has no levels or roles either: everyone there owns every feature
([section 01](section_01.md#hosting-without-a-sign-in-provider)).

## What a feature is in hosted mode

A feature is what it is today: a directory of Markdown documents under `doc/` (vision, product
sections, metaplan, plans, findings), found by the planner from the files. Hosted mode adds the
roles people hold on it. They are records kept by the planner beside the documents and outlive
every editing and chat session.

Every person who has signed in to the planner is a **member** of every feature, at least as a
viewer. Other sections speak of a feature's members; in hosted mode with a sign-in provider that
is everyone the planner knows.

A standalone plan (one outside any feature) has no roles of its own. Everyone signed in sees the
shelf of standalone plans and reads every plan there. Superowners and owners may do on every
standalone plan everything an owner may do on a feature ([role permissions](#role-permissions)),
including Mark settled and Commit changes; everyone else reads. A standalone plan has
no owner of its own, so the people allowed to create work also settle it. A person who starts as a viewer
should not gain edit rights on any document just by signing in; owners already create work, so
they also maintain the shared shelf.

## Superowners and owners

Two planner-wide levels sit above the roles people hold on a feature:

- **Superowner.** The first person to sign in to a newly installed planner becomes its superowner,
  unless the operator's "Superowners" setting names them
  ([section 01](section_01.md#what-an-operator-configures)); when the setting is set, the first
  person to sign in is not raised. Superowners act as an owner on every feature, whoever created
  it, and they make others owners or superowners and lower owners back. A planner may have several
  superowners, all equal, and always keeps at least one: a superowner may leave the level (step
  down) only after another superowner exists, and the last superowner cannot step down. Nobody
  lowers another superowner. Stepping down is each superowner's own act, so one superowner
  cannot lock out another. People named in
  the "Superowners" setting are superowners for as long as the setting names them and cannot step
  down in the app; the operator changes the setting and restarts the planner. This is also how a
  planner whose superowners have all gone gets one back.
- **Owner.** Owners may create features ([creating a feature](#creating-a-feature)). Superowners
  make people owners and may lower them again; lowering an owner does not take away the features
  they own.

Everyone else who signs in is neither, and holds only the roles granted on features. Being an
owner at the planner level and being an owner of a feature are distinct: the first lets a person
create features, the second is a role on one feature ([roles](#roles)).

The superowner and owner levels are listed in a **People** dialog, reached from the person menu,
which every signed-in person can open: each person's avatar, display name, email (when the
provider supplies one) and level. Superowners see the controls to raise and lower levels there.
Every level change is kept as a record naming who made it and when, shown at the dialog's foot.
The dialog lists everyone who has signed in, and superowners named in the "Superowners" setting
who have not yet signed in. A level is given only to someone who has signed in at least once.
A level is rare enough that the person can be asked to sign in first. A superowner
who steps down chooses to stay an owner or to hold no level. Once the "Superowners" setting has
been set, the first-sign-in rule stays off for that planner even if the setting is later removed,
so emptying the setting never hands the planner to whoever signs in next.

## Roles

Every member of a feature has exactly one role on it. A person's role is per feature: the same
person can own one feature and only view another.

- **Owner**: runs the feature: grants roles on it, requests reviews and settles documents. The
  person who created the feature is its first owner; owners may make others owners of it. A
  feature may have any number of owners, and all owners are equal: there is no primary owner and
  nothing one owner may do that another may not. Superowners act as owners of every feature
  without holding the role.
- **Editor**: edits documents and addresses Claude.
- **Commenter**: reads, talks with people in chats and comments, without editing or addressing
  Claude.
- **Viewer**: reads the feature, its chats, its comments and its history. Every person is a
  viewer of every feature unless granted more.

Roles are ordered viewer, commenter, editor, owner; each role may do everything the role below it
may do, plus what the table adds.

## Role permissions

This is the one table of what each role may do. Other sections link here and never redefine it.
"Yes" means the role may do it; "Own" means only on the person's own item. Superowners may do
everything the Owner column allows, on every feature.

| Action | Viewer | Commenter | Editor | Owner |
| --- | --- | --- | --- | --- |
| See the feature on Home and open it | Yes | Yes | Yes | Yes |
| Read every document in concept, source and file views | Yes | Yes | Yes | Yes |
| See who is present and follow another person ([03](section_03.md)) | Yes | Yes | Yes | Yes |
| See the feature's roles list | Yes | Yes | Yes | Yes |
| Join a chat and read it ([05](section_05.md)) | Yes | Yes | Yes | Yes |
| Stop a running Claude turn in a chat they are in | Yes | Yes | Yes | Yes |
| Read comment threads, reviews and approvals ([06](section_06.md)) | Yes | Yes | Yes | Yes |
| Read the version timeline and compare any two versions ([07](section_07.md)) | Yes | Yes | Yes | Yes |
| Post messages to people in a chat | — | Yes | Yes | Yes |
| Start a comment thread, reply, mention a member | — | Yes | Yes | Yes |
| Attach a suggested edit to a comment | — | Yes | Yes | Yes |
| Edit or delete a comment | — | Own | Own | Own |
| Resolve or reopen a thread | — | Own | Yes | Yes |
| Approve or Request changes on a document that can be settled, asked or not ([06](section_06.md#approve-and-request-changes)) | — | Yes | Yes | Yes |
| Edit documents ([04](section_04.md)) | — | — | Yes | Yes |
| Accept or reject a suggested edit | — | — | Yes | Yes |
| Start a chat, from an offer or New chat | — | — | Yes | Yes |
| Address Claude (`@claude` or a slash command) | — | — | Yes | Yes |
| Answer a permission prompt in a turn they started | — | — | Yes | Yes |
| Answer a permission prompt whose turn starter has left the room | — | — | Yes | Yes |
| End a chat | — | — | Yes | Yes |
| Restore a version or undo a turn's edit | — | — | Yes | Yes |
| Triage findings: discuss, plan a fix, drop, reopen, move, rename or regrade a group, Sort now | — | — | Yes | Yes |
| Request a review from named members | — | — | — | Yes |
| Mark a document settled | — | — | — | Yes |
| Commit the feature's changed documents ("Commit changes", [section 09](section_09.md#commits)) | — | — | — | Yes |
| Grant or change roles on the feature, for people and groups (owners excepted) | — | — | — | Yes |

Notes on the table:

- Stopping a turn is open to every role in the room, viewers included, because stopping is the
  safe direction (vision, "Prompts belong to the person who asked").
- A permission prompt whose starter has left the room may be answered only by someone in the room
  who may address Claude: editors and owners. An answer lets Claude act, which a commenter or
  viewer could not start themselves.
- A commenter may resolve or reopen only a thread they started; editors and owners may resolve or
  reopen any thread, as [section 06](section_06.md) also states. A commenter closing someone
  else's discussion would hide it from the people who raised it.
- Only a comment's author may edit or delete it; owners cannot delete other people's comments
  ([section 06](section_06.md)).
- Viewers and commenters read the Findings page with no action on it. A findings sort starts on a
  hosted planner only for someone who may triage: their load of the feature or their Sort now.
  A finished plan also makes the server recheck, with nobody's action. A status set on the page
  records the person's name.
- A commenter may attach a suggested edit, which replaces today's "Send to author" as the way a
  person who cannot edit proposes text.
- Owners request reviews only from members who can comment, so a viewer is never asked for a
  review, since a review answered with Request changes needs a comment to explain it. An owner
  who wants a viewer's review raises their role first.
- Project-wide documents, the files under `doc/` that belong to no feature (such as the
  knowledge base), are outside this table. Everyone signed in reads them and nobody edits them in
  the planner; planning sessions keep updating the knowledge base as they do today. They are
  shared by every feature, so a direct edit by one team would change what every other team relies
  on.

## Creating a feature

A superowner or owner creates a feature the way they do today: "Start a conversation" on Home
starts the kickoff conversation, and the feature exists once the kickoff writes its vision
([feat-planner index](../feat-planner/index.md#the-screen)). The person who started that kickoff
becomes the feature's owner; everyone else is a viewer of it until an owner grants more. People
who are neither superowners nor owners see no "Start a conversation" card on Home. The name of a
missing feature may be used again; the old feature's hidden records are then cleared
([deleting a feature](#deleting-a-feature)).

A feature whose directory exists without any recorded roles (it was there before the hosted
planner first started, or it arrived through git) has no owners of its own: superowners run it,
and any superowner may make someone its owner. Everyone else views it until then.

## Granting roles

A feature's owners, and superowners, grant roles from the feature's **Roles** control in the
header, which takes the place the Share control has today. Granting takes a person or a group and
a role:

- A person is named by their email or stable identifier as [section 01](section_01.md#identity)
  defines them. The field suggests people who have signed in to this planner before, by display
  name and email; an owner may also type an email or identifier that has never signed in, and
  the role applies when that person first signs in. With Entra application proxy only the Entra
  object id identifies a person: a typed email is not matched, and the field asks for the object
  id of someone who has not signed in ([section 01](section_01.md#sign-in-providers)).
- A group is one the sign-in provider reports ([section 01](section_01.md#identity)). The group
  field shows only when the provider has reported at least one group; otherwise roles are granted
  person by person.
- The role is commenter, editor or owner for a person, and commenter or editor for a group.
  Viewer needs no grant: every member already has it.

A person's role on a feature is the highest of the role granted to them and the roles granted to
every group the provider reports for them. A group is never made owner, so a change of group
membership at the provider cannot make a new owner nobody in the planner chose. Groups are
optional even when the provider reports them: teams are expected to start person by person, and
nothing in the planner needs a group to work.

A grant takes effect at once: the person's Home card for the feature shows the new role, and an
item reaches their inbox ([section 08](section_08.md#what-reaches-the-inbox)). A grant to a group
raises no inbox items, since a group may hold hundreds of people. There is no accept
step. A person who does not want a role can lower their own grant to viewer; a role they hold
through a group stays until an owner changes the group's grant.

The planner has no shareable link that grants access. Copying a feature's address is allowed and
useful; it opens the feature for every signed-in person, with the role they hold. This replaces
today's tokenized Share link, which granted full rights to anyone holding it.

## The roles list

The Roles control opens a list every member can see: the feature's owners, then the people and
groups granted a role on it, each with avatar, display name, email (when the provider supplies
one) and role; everyone else is a viewer and is not listed one by one. Members present now are
marked as in [section 03](section_03.md). Owners and superowners see the role menu on every row
that is not an owner's, plus the grant field; other roles see the list read-only. Everyone needs
the list to know whom to ask for review or for a higher role.

## Changing roles

- Owners and superowners may change the role of any person or group on the feature who is not an
  owner, including lowering them back to viewer.
- Nobody may lower another owner's role. An owner of a feature stops being one only by lowering
  their own role. A feature may lose all its owners this way; superowners still run it and may
  make someone its owner. Superowners make a last-owner rule and a rescue of abandoned features
  unnecessary.
- A change of role reaches the person's open views within 5 seconds: controls their new role does
  not allow disappear. 5 seconds keeps the rule enforceable without promising the 200 ms live
  target.
- A person whose role drops below editor while they are typing keeps what was already accepted;
  later keystrokes are refused and the editor becomes read-only for them
  ([section 04](section_04.md)). A Claude turn that person started keeps running; it is not
  cancelled by the role change, and anyone in the room may still stop it.
- What a person wrote stays, attributed to them, whatever their role later becomes: messages,
  comments, reviews, approvals and versions. Pending review requests to a person who drops to
  viewer are withdrawn and shown as "withdrawn: can no longer comment".
- Every role change on a feature (grant, change, lowering) is kept as a record naming who made it
  and when, shown at the foot of the roles list.

## What every person sees

Everyone signed in sees every feature:

- Home lists every feature, each card marked with the person's role on it. The switcher lists the
  same set. When the repository holds exactly one feature, the planner opens on it, as it does
  today.
- File mode shows every feature's files, the standalone plans and the project-wide documents.
- Home shows the shelf of standalone plans to everyone signed in.
- The planner refuses every change a person's role does not allow, whichever screen or address it
  comes from. Hiding a control is never the only guard (vision, Quality requirements: Security).
- A link to a feature that does not exist shows "No feature here."

## Deleting a feature

The planner has no action that deletes a feature. A feature is its folders under `doc/`, and
they leave the way any file does, through git: a commit that removes them, a rename, or the
operator checking out a branch without them. The planner cannot tell these apart, so a feature
whose folders are gone is treated as missing, never as deleted, and losing a branch for a moment
loses nothing:

- While its folders are missing, the feature and everything recorded about it (its roles, chats,
  comments, reviews, who contributed to its versions and its inbox items) are hidden from
  everyone, and every address in it answers like a feature that does not exist.
- When the folders come back under the same name, through a branch switch, a revert or a merge,
  the feature returns with its roles and records as they were.
- A missing feature's records are never deleted by age. They are cleared only when someone
  creates a new feature in the planner under the same name: the new feature starts with its
  creator as its only owner and inherits nothing, so roles granted on the old one do not carry
  over to a reused name. Folders that arrive through git under an old name are the old feature
  returning.
- A feature renamed through git is a new feature under its new name: it arrives without roles,
  so superowners run it ([creating a feature](#creating-a-feature)), while its records stay
  hidden under the old name.

## Open questions

None.

## Out of scope for this section

- How identity, display names, avatars and groups reach the planner, and the operator's
  configuration of the sign-in provider and the "Superowners" setting: [section 01](section_01.md).
- Presence, pointers, identity colours and follow mode: [section 03](section_03.md).
- How simultaneous editing works and what happens to a refused keystroke: [section 04](section_04.md).
- How chats run, how Claude is addressed, queues, prompts and ending chats: [section 05](section_05.md).
- Comment anchoring, suggested edits, the review flow, staleness and settling: [section 06](section_06.md).
- Versions, comparing and restoring: [section 07](section_07.md).
- The inbox and what each event looks like there: [section 08](section_08.md).
- Repository handling, retention mechanics and recovery: [section 09](section_09.md).
- Solo mode's single-author behaviour: [feat-planner section 02](../feat-planner/section_02.md)
  and [section 12](../feat-planner/section_12.md).
