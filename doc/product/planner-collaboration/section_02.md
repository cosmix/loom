# 02 — Features, membership and roles

Settled: e60e507d0d5c stub 4bae7da79494

Part of the [Planner Collaboration — Product Vision](index.md).

This section covers, for hosted mode, who belongs to a feature and what each person may do in it:
creating features, inviting people, the four roles, the single table of what each role may do,
changing and removing membership, and which features a person can see. It leans on
[section 01](section_01.md) for how a person's identity, display name and avatar reach the
planner. Sections 03 to 08 cite the [role permissions](#role-permissions) below instead of
restating them. Solo mode has no members or roles and stays as the planner is today
([feat-planner section 02](../feat-planner/section_02.md#several-people-one-author)), except
that it has no Share control ([vision](index.md#decisions)). An open
hosted planner, run without a sign-in provider, has no members or roles either: everyone there
owns every feature ([section 01](section_01.md#hosting-without-a-sign-in-provider)).

## What a feature is in hosted mode

A feature is what it is today: a directory of Markdown documents under `doc/` (vision, product
sections, metaplan, plans, findings), found by the planner from the files. Hosted mode adds a
membership to each feature: the list of people who belong to it, each with one role. The
membership is a record kept by the planner beside the documents and outlives every editing and
chat session.

A standalone plan (one outside any feature) has no membership. Everyone signed in to the planner
sees the shelf of standalone plans and may do everything on every plan there that an editor may
do on a feature ([role permissions](#role-permissions)): read, edit, comment, start chats and
address Claude, as everyone can today. The membership rules in this section apply to features
only. A shared shelf needs no gatekeeper, and the version history
([section 07](section_07.md)) lets anyone undo an unwanted change.

## Roles

Every member of a feature has exactly one role on it. A person's role is per feature: the same
person can own one feature and only view another.

- **Owner**: runs the feature: invites people, changes roles, requests reviews and settles
  documents. The person who created the feature is its first owner; owners may make others
  owners. A feature may have any number of owners, and all owners are equal: there is no primary
  owner and nothing one owner may do that another may not.
- **Editor**: edits documents and addresses Claude.
- **Commenter**: reads, talks with people in chats and comments, without editing or addressing
  Claude.
- **Viewer**: reads the feature, its chats, its comments and its history.

Roles are ordered viewer, commenter, editor, owner; each role may do everything the role below it may
do, plus what the table adds.

## Role permissions

This is the one table of what each role may do. Other sections link here and never redefine it.
"Yes" means the role may do it; "Own" means only on the person's own item.

| Action | Viewer | Commenter | Editor | Owner |
| --- | --- | --- | --- | --- |
| See the feature on Home and open it | Yes | Yes | Yes | Yes |
| Read every document in concept, source and file views | Yes | Yes | Yes | Yes |
| See who is present and follow another person ([03](section_03.md)) | Yes | Yes | Yes | Yes |
| See the member list | Yes | Yes | Yes | Yes |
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
| Address Claude (`@claude` or the "to Claude" toggle) | — | — | Yes | Yes |
| Answer a permission prompt in a turn they started | — | — | Yes | Yes |
| Answer a permission prompt whose turn starter has left the room | — | — | Yes | Yes |
| End a chat | — | — | Yes | Yes |
| Restore a version or undo a turn's edit | — | — | Yes | Yes |
| Triage findings in the findings ledger | — | — | Yes | Yes |
| Request a review from named members | — | — | — | Yes |
| Mark a document settled | — | — | — | Yes |
| Commit the feature's changed documents ("Commit changes", [section 09](section_09.md#commits)) | — | — | — | Yes |
| Invite people, change roles, remove members (owners excepted) | — | — | — | Yes |
| Take ownership of a possibly orphaned feature | — | — | Yes | — |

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
- A commenter may attach a suggested edit, which replaces today's "Send to author" as the way a
  person who cannot edit proposes text.
- Owners request reviews only from members who can comment, so a viewer is never asked for a
  review, since a review answered with Request changes needs a comment to explain it. An owner
  who wants a viewer's review raises their role first.
- Taking ownership is open to editors because an owner already is one. People who may create
  features and the default owner may also take ownership without being members
  ([a feature whose owners are all gone](#a-feature-whose-owners-are-all-gone)).
- Project-wide documents, the files under `doc/` that belong to no feature (such as the
  knowledge base), are outside this table. Everyone signed in reads them and nobody edits them in
  the planner; planning sessions keep updating the knowledge base as they do today. They are
  shared by every feature, so a direct edit by one team would change what every other team relies
  on.

## Creating a feature

A person creates a feature the way they do today: "Start a conversation" on Home starts the
kickoff conversation, and the feature exists once the kickoff writes its vision
([feat-planner index](../feat-planner/index.md#the-screen)). The person who started that kickoff
becomes the feature's owner and its only member. Nobody else sees the feature until an owner
invites them. The name of a missing feature may be used again; the old feature's hidden records
are then cleared ([deleting a feature](#deleting-a-feature)).

Who may create features in hosted mode is decided by the sign-in provider. The operator may name
a group or claim in the planner's "Feature creators" setting
([section 01](section_01.md#what-an-operator-configures)); then only people whose provider
response carries it may create features. When the operator names none, everyone the provider
admits may create features. Small teams need no setup, and larger organisations limit creation
through the sign-in system they already manage. People who may not create features see no
"Start a conversation" card on Home.

A feature whose directory exists without a membership (it was there before the hosted planner
first started, or it arrived through git) is owned by the default owner the operator names in
the planner's "Default owner" setting ([section 01](section_01.md#what-an-operator-configures)).
The default owner becomes its only member and owner, then makes the right people owners and may
leave. One setting covers every such feature without per-feature work, and nobody can take a
feature by claiming it first. When no default owner is set, such a feature has no members and
nobody sees it in the planner until the operator sets one, since showing it to everyone would
break "people see only what they belong to".

## A feature whose owners are all gone

An owner stays an owner until they leave of their own accord; nobody removes them and time never
does. A feature can still lose its owners in practice, for instance when the sign-in provider
stops admitting them, and the planner cannot tell that this has happened. It can only tell how
long ago each owner last signed in.

- A feature is marked **Possibly orphaned** once none of its owners has signed in for 90 days.
  The operator sets the period in the planner's "Orphan period" setting
  ([section 01](section_01.md#what-an-operator-configures)); 90 days covers long leave without
  leaving a team stuck for a quarter. The mark shows on the feature's Home card and in its header for every
  member, and it clears as soon as any owner signs in.
- The mark changes nobody's role. It only lets the people entitled to take ownership do so, through
  a **Take ownership** action. Several people are entitled, so one busy or absent person cannot
  block the feature:
  - the feature's editors, who see the action on the feature's Home card and in its header;
  - people who may create features ([creating a feature](#creating-a-feature)), and the default
    owner, including those who are not members. A **Possibly orphaned** shelf on their Home lists
    these features by name, with the action. This is the one place the planner shows a feature to
    people outside it: a feature that has looked abandoned for the orphan period is offered to
    those who could have started it.
  When the operator names no "Feature creators" group, everyone the provider admits may create
  features, and so may take ownership of any possibly orphaned feature.
- Taking ownership is a choice, never automatic. It makes the person an owner and joins them to
  the feature if they were not a member; the existing owners stay owners. The membership log every
  member sees records who took ownership and when.
- The first person to take ownership clears the mark, since the feature then has an owner who has
  signed in recently.

This rescues an abandoned feature without an administrator role
([section 01](section_01.md#operators-inside-the-planner)), and only once the feature looks
abandoned.

## Inviting people

Owners invite from the feature's **Members** control in the header, which takes the place the
Share control has today. Inviting takes a person and a role:

- The person is named by their email or stable identifier as
  [section 01](section_01.md#identity) defines them. The field suggests people who have signed in to this planner before, by display
  name and email; an owner may also type an email or identifier that has never signed in, and the
  membership applies when that person first signs in.
- The role is viewer, commenter, editor or owner.

Owners invite individuals only, never a group or claim from the sign-in provider: what groups a
provider reports differs between providers, and some report none.

An invitation takes effect at once: the person becomes a member with that role, the feature
appears on their Home, and an invitation item reaches their inbox
([section 08](section_08.md#what-reaches-the-inbox)). There is no accept step. A person who does
not want the feature can leave it. An accept step would add a state nobody asked for, and
membership grants only what the role allows.

Invitation is the only way in besides taking ownership of a possibly orphaned feature
([a feature whose owners are all gone](#a-feature-whose-owners-are-all-gone)). There is no "Ask
to join": the page a non-member reaches is the same as for a feature that does not exist, and a
request button there would reveal that the feature exists. A person who wants in asks whoever
sent them the link.

The planner has no shareable link that grants access. Copying a feature's address is allowed and
useful, but the address opens the feature only for its members. This replaces today's tokenized
Share link, which granted full rights to anyone holding it.

## The member list

The Members control opens a list every member can see: each member's avatar, display name,
email (when the provider supplies one) and role, owners first, then by role, then by name. Members present now are
marked as in [section 03](section_03.md). Owners see the role menu and a Remove action on
every row that is not an owner's, plus the invite field; other roles see the list read-only. Everyone needs the list to
know whom they can mention or ask for review.

## Changing roles and removing members

- Owners may change the role of any member who is not an owner and remove any such member.
- Nobody may remove an owner or lower an owner's role. An owner stops being one only by leaving
  the feature or lowering their own role. A possibly orphaned feature is rescued by adding an
  owner, never by taking ownership away ([a feature whose owners are all
  gone](#a-feature-whose-owners-are-all-gone)).
- Any member may leave a feature from the member list.
- A feature always has at least one owner. The last owner cannot leave or lower their own role
  until they have made another member an owner; the planner says so instead of offering the
  action.
- A change of role or a removal reaches the person's open views within 5 seconds: controls their
  new role does not allow disappear, and a person removed from a feature is taken to Home with the
  line "You are no longer a member of <feature>." 5 seconds keeps the rule enforceable without
  promising the 200 ms live target.
- A person whose role drops below editor while they are typing keeps what was already accepted;
  later keystrokes are refused and the editor becomes read-only for them
  ([section 04](section_04.md)). A Claude turn that person started keeps running; it is not
  cancelled by the role change, and anyone in the room may still stop it.
- What a removed member wrote stays, attributed to them: messages, comments, reviews, approvals and
  versions. Their pending review requests are withdrawn and shown as "withdrawn: no longer a
  member".
- Every membership change (invitation, role change, removal, leaving) is kept as a
  record naming who made it and when, shown at the foot of the member list.

## Who sees which features

A person sees only the features they belong to:

- Home lists only those features, each card marked with the person's role. The switcher lists the
  same set. When the person belongs to exactly one feature, the planner opens on it, as it does
  today for a repository with one feature.
- File mode shows only the files of features the person belongs to, plus the standalone plans
  and the project-wide documents, which everyone signed in may read and nobody may edit there
  ([role permissions](#role-permissions)).
- Home shows the shelf of standalone plans to everyone signed in.
- The one exception: people who may create features and the default owner see the names of
  possibly orphaned features on their Home, so they can take ownership
  ([a feature whose owners are all gone](#a-feature-whose-owners-are-all-gone)). They read
  nothing in such a feature until they take ownership.
- Search, cross-references and overviews never show text from a feature the person does not
  belong to. A link into such a feature shows the same page as a feature that does not exist:
  "No feature here, or you are not a member. Ask an owner to invite you." The page must not
  reveal which features exist.
- The planner refuses every read or change on a feature from a person who is not a member, and
  every change the person's role does not allow, whichever screen or address it comes from. Hiding
  a control is never the only guard (vision, Quality requirements: Security).
- These rules govern the planner's screens and addresses. They do not make a feature secret: a
  chat's Claude reads the whole repository and can quote any feature to whoever asks
  ([section 09](section_09.md#claude-sessions)).

## Deleting a feature

The planner has no action that deletes a feature. A feature is its folders under `doc/`, and
they leave the way any file does, through git: a commit that removes them, a rename, or the
operator checking out a branch without them. The planner cannot tell these apart, so a feature
whose folders are gone is treated as missing, never as deleted, and losing a branch for a moment
loses nothing:

- While its folders are missing, the feature and everything recorded about it (its members,
  chats, comments, reviews, who contributed to its versions and its inbox items) are hidden from
  everyone, and every address in it answers like a feature that does not exist.
- When the folders come back under the same name, through a branch switch, a revert or a merge,
  the feature returns with its members and records as they were.
- A missing feature's records are never deleted by age. They are cleared only when someone
  creates a new feature in the planner under the same name: the new feature starts with its
  creator as its only member and inherits nothing, so the old members cannot reach it through a
  reused name. Folders that arrive through git under an old name are the old feature returning.
- A feature renamed through git is a new feature under its new name: it arrives without members
  and goes to the default owner ([creating a feature](#creating-a-feature)), while its records
  stay hidden under the old name.

## Open questions

None.

## Out of scope for this section

- How identity, display names and avatars reach the planner, and the operator's configuration of
  the sign-in provider: [section 01](section_01.md).
- Presence, pointers, identity colours and follow mode: [section 03](section_03.md).
- How simultaneous editing works and what happens to a refused keystroke: [section 04](section_04.md).
- How chats run, how Claude is addressed, queues, prompts and ending chats: [section 05](section_05.md).
- Comment anchoring, suggested edits, the review flow, staleness and settling: [section 06](section_06.md).
- Versions, comparing and restoring: [section 07](section_07.md).
- The inbox and what each event looks like there: [section 08](section_08.md).
- Repository handling, retention mechanics and recovery: [section 09](section_09.md).
- Solo mode's single-author behaviour: [feat-planner section 02](../feat-planner/section_02.md)
  and [section 12](../feat-planner/section_12.md).
