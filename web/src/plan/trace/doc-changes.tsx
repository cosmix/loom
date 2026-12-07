import type { JSX } from "react";

import type { TraceDoc } from "@/plan/api/schema-trace";
import { useBuilds } from "@/plan/review/built-notes";

import type { ChangeTarget } from "./doc-model";
import { SeeWhatChanged } from "./settled-changes";

/**
 * A product section: it also compares with the file as it stood when a plan built from it. The
 * control stays mounted while it has nothing to offer (it draws nothing then), so a comparison the
 * reader opened survives a refetch of the build notes that fails or comes back empty.
 */
function SectionChanges(props: { doc: TraceDoc; target: ChangeTarget | null }): JSX.Element {
  const { doc, target } = props;
  const builds = useBuilds(doc.path);
  return (
    <SeeWhatChanged
      settled={target?.settled ?? null}
      compare={target?.compare ?? doc.path}
      look="button"
      builds={builds}
    />
  );
}

/**
 * The heading's one "See what changed": the comparisons `doc` offers, which are its settled
 * version when `target` names one (`changeTarget`) and, for a section, each plan that built from
 * it and changed after. Always mounted, and nothing drawn when it offers none, so a target that
 * comes and goes (a lock flipping) does not close a comparison the reader opened.
 */
export function DocChanges(props: { doc: TraceDoc; target: ChangeTarget | null }): JSX.Element {
  const { doc, target } = props;
  if (doc.role === "section") return <SectionChanges doc={doc} target={target} />;
  return (
    <SeeWhatChanged
      settled={target?.settled ?? null}
      compare={target?.compare ?? doc.path}
      look="button"
    />
  );
}

/**
 * The heading's "See what changed" for a document that has no settle button to carry it (a reader
 * who does not own it, or a document that cannot be settled): the build comparisons of a section
 * only, since "since you settled it" is the owner's. In the settle control's box, so it sits on
 * the heading's line as the owner's does; the box is empty, and not drawn, when no plan built from
 * the section and changed after, and for any document that is not a section (no build notes asked).
 */
export function BuildChanges({ doc }: { doc: TraceDoc }): JSX.Element | null {
  if (doc.role !== "section") return null;
  return (
    <div className="trace-settle-control">
      <DocChanges doc={doc} target={null} />
    </div>
  );
}
