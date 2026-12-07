import type { JSX } from "react";

import { SentenceText } from "@/plan/concept/sentence-text";
import { OTHER_GLYPHS } from "@/plan/ui/glyphs";
import { StatusNote } from "@/plan/ui/status-note";

const ReadOnlyGlyph = OTHER_GLYPHS.readOnly;

/** Why a document cannot be edited: a status note led by the read-only glyph. */
export function LockNotice({ notice }: { notice: string }): JSX.Element {
  return (
    <StatusNote glyph={<ReadOnlyGlyph />}>
      <span style={{ unicodeBidi: "isolate", direction: "ltr" }}>
        <SentenceText text={notice} />
      </span>
    </StatusNote>
  );
}
