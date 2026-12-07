import type { JSX } from "react";

import { parsePageKey } from "@/plan/api/page-key";
import type { ConceptPage } from "@/plan/api/schema-concept";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { pressureWhen } from "@/plan/files/pressure-words";
import { LiveDot } from "@/plan/ui/activity-glyphs";
import type { HeadingChip } from "@/plan/ui/doc-heading";
import { StatusNote, StatusNoteAction } from "@/plan/ui/status-note";

import { useBuiltNotes, type BuiltNote } from "./built-notes";

type ChangedAfter = Extract<BuiltNote, { kind: "changed_after" }>;

const FAILED = "Changes since the builds could not be checked";

/** The build date as the statement reads it: "today", "on 17 Oct", "on 17 Oct 2025". */
function builtOn(date: string): string {
  const when = pressureWhen(date);
  return when === "today" ? when : `on ${when}`;
}

function Slug({ slug }: { slug: string }): JSX.Element {
  return (
    <code>
      <Untrusted text={slug} />
    </code>
  );
}

/** What a changed section means for its reader, and what they can do about it. */
function ChangedMeaning({ note }: { note: ChangedAfter }): JSX.Element {
  return (
    <>
      <p>
        This section’s text changed after <Slug slug={note.slug} /> was built from it, so what that
        plan built may no longer match what the section says.
      </p>
      <p>
        {note.base_commit === null
          ? "No commit was made before the build date, so See what changed has nothing to compare for this plan."
          : "See what changed, above, compares the section as it is now with its text at the last commit before the build date."}
      </p>
      <p>A done plan is not edited, so a change that should reach the code goes into a new plan.</p>
    </>
  );
}

/** When the note shows and when it goes: where the build date comes from. */
function ChangedRule(): JSX.Element {
  return (
    <p>
      The build date comes from the plan’s run review. Running <code>loom run</code> again on a done
      plan regenerates its review and moves the build date later, so changes from before the new
      date no longer show here. A done plan without a review never shows this note.
    </p>
  );
}

/**
 * A section that changed after a done plan was built from it: the statement and the explanation,
 * with no action of its own. The comparison opens only from the heading's See what changed.
 */
function ChangedNote({ note }: { note: ChangedAfter }): JSX.Element {
  return (
    <StatusNote
      tone="warning"
      size="body"
      why={{ children: <ChangedMeaning note={note} />, rule: <ChangedRule /> }}
    >
      Changed since <Slug slug={note.slug} /> was built <Untrusted text={builtOn(note.built)} />
    </StatusNote>
  );
}

/** A plan still running has no build date to compare with: the fixed note, led by the live dot. */
function RunningNote({ slug }: { slug: string }): JSX.Element {
  return (
    <StatusNote
      size="body"
      glyph={<LiveDot />}
      why={{
        children: (
          <>
            <p>
              <Slug slug={slug} /> was written from this section’s earlier text, and an edit made
              here does not change a run under way.
            </p>
            <p>A change that should be built goes into a new plan, to run after this one.</p>
          </>
        ),
        rule: (
          <p>
            A running plan has no recorded start, so this note cannot say whether the section
            changed since the run began. Once the plan is done, a section that changed after it was
            built says so here.
          </p>
        ),
      }}
    >
      <Slug slug={slug} /> is running; changes here do not reach it
    </StatusNote>
  );
}

function FailedNote({ message, retry }: { message: string; retry: () => void }): JSX.Element {
  return (
    <StatusNote
      tone="danger"
      size="body"
      action={<StatusNoteAction onPress={retry}>Retry</StatusNoteAction>}
    >
      {FAILED}: <Untrusted text={message} />
    </StatusNote>
  );
}

/** The path of a product section's summary page; null for every other page. */
function sectionOf(page: ConceptPage): string | null {
  if (page.path === null) return null;
  const parts = parsePageKey(page.key);
  const isSection =
    parts?.kind === "summary" && parts.scope === "product" && /^section_\d+$/.test(parts.doc);
  return isSection ? page.path : null;
}

/** The chip's name: the statement in plain words. */
function wordsOf(note: BuiltNote): string {
  const slug = visibleControls(note.slug);
  return note.kind === "running"
    ? `${slug} is running; changes here do not reach it`
    : `Changed since ${slug} was built ${visibleControls(builtOn(note.built))}`;
}

/**
 * The status notes a product section's summary page adds to its heading's Status list
 * (`concept/page-heading.tsx`), one per plan that implements it: "Changed since <plan> was built
 * on <date>" for a done plan the section changed after, with its explanation, and
 * "<plan> is running; changes here do not reach it" for a running one. Nothing while the notes
 * load, for a section no plan built from, and for any page that is not a product section (which
 * asks nothing); a failed answer is a note of its own with Retry.
 */
export function useBuiltChips(page: ConceptPage): HeadingChip[] {
  const section = sectionOf(page);
  const { load, retry } = useBuiltNotes(section);
  if (section === null || !load) return [];
  if (!load.ok) {
    return [
      {
        key: "built:failed",
        label: FAILED,
        control: <FailedNote message={load.message} retry={retry} />,
      },
    ];
  }
  return load.value.notes.map((note) => ({
    key: `built:${note.kind}:${note.slug}`,
    label: wordsOf(note),
    control:
      note.kind === "running" ? <RunningNote slug={note.slug} /> : <ChangedNote note={note} />,
  }));
}
