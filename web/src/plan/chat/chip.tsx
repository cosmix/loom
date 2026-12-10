import { useId, useState, type ReactNode } from "react";

import { OTHER_GLYPHS } from "@/plan/ui/glyphs";
import { chipLabel, chipSource, type LabelInput } from "./chip-label";
import { ChipMark } from "./chip-mark";
import { ChipRemove } from "./chip-remove";
import { Untrusted, visibleControls } from "./visible-controls";

const ReadOnlyGlyph = OTHER_GLYPHS.readOnly;

/**
 * The hovered chip's full quote. Its source rides in `data-source`, drawn under the quote by
 * chat-chips.css: the row may have no room for the source, and the tooltip's text stays the quote
 * alone (its test reads it whole).
 */
function ChipTooltip({ id, quote, source }: { id: string; quote: string; source: string | null }) {
  return (
    <div
      id={id}
      role="tooltip"
      className="chat-passage"
      data-source={source === null ? undefined : visibleControls(source)}
    >
      <Untrusted text={quote} />
    </div>
  );
}

type ChipProps = {
  attachment: LabelInput;
  quote: string;
  changed: boolean;
  locked: boolean;
  onOpen: (() => void) | null;
  onRemove?: () => void;
  children?: ReactNode;
};

type ChipNameProps = {
  /** The label's words (chip-label.ts) and the same with control characters made visible. */
  text: string;
  label: string;
  source: string | null;
  onOpen: (() => void) | null;
  preview: boolean;
  previewId: string;
  onPreview: (on: boolean) => void;
};

/**
 * The label's words. A quote (`“…”`, chip-label.ts) is split before its closing mark, which gets a
 * non-shrinking element of its own (chat-chips.css), so a quote cut by the row's width ends in
 * `…”` and never loses its mark to the ellipsis.
 */
function ChipLabelText({ label, quoted }: { label: string; quoted: boolean }) {
  if (!quoted) return <Untrusted text={label} />;
  return (
    <>
      <span className="chat-chip-quote">
        <Untrusted text={label.slice(0, -1)} />
      </span>
      <span className="chat-chip-quote-mark">{label.slice(-1)}</span>
    </>
  );
}

/**
 * The row's name and, after it, its source: two items of the row's line (chat-chips.css), the
 * name keeping its width first and the source giving way before it.
 */
function ChipName({ text, label, source, onOpen, preview, previewId, onPreview }: ChipNameProps) {
  // A chip with a source is a selection, and a selection's label is its quote.
  const quoted = source !== null;
  return (
    <>
      {onOpen === null ? (
        <span className="chat-chip-label" title={label} data-quoted={quoted || undefined}>
          <ChipLabelText label={text} quoted={quoted} />
        </span>
      ) : (
        <button
          type="button"
          className="chat-chip-open"
          aria-label={label}
          aria-describedby={preview ? previewId : undefined}
          data-quoted={quoted || undefined}
          onClick={onOpen}
          onMouseEnter={() => onPreview(true)}
          onMouseLeave={() => onPreview(false)}
          onFocus={() => onPreview(true)}
          onBlur={() => onPreview(false)}
        >
          <ChipLabelText label={text} quoted={quoted} />
        </button>
      )}
      {source !== null && (
        <span className="chat-chip-source" title={visibleControls(source)}>
          <Untrusted text={source} />
        </span>
      )}
    </>
  );
}

/**
 * One row: the document's mark, the label (a quoted start, a file name, a place), its source as
 * secondary text on the same line, then what the row knows (locked, changed) and the remove at
 * the end. The label logic is chip-label.ts; this is its presentation only.
 */
export function Chip({
  attachment,
  quote,
  changed,
  locked,
  onOpen,
  onRemove,
  children,
}: ChipProps) {
  const text = chipLabel(attachment);
  const label = visibleControls(text);
  const source = chipSource(attachment);
  const [preview, setPreview] = useState(false);
  const previewId = useId();
  return (
    <div className="chat-chip">
      <ChipMark attachment={attachment} />
      <ChipName
        text={text}
        label={label}
        source={source}
        onOpen={onOpen}
        preview={preview}
        previewId={previewId}
        onPreview={setPreview}
      />
      {locked && (
        <span role="img" aria-label="Locked document" className="chat-chip-lock">
          <ReadOnlyGlyph aria-hidden="true" className="size-3" />
        </span>
      )}
      {changed && <span className="chat-chip-note">△ changed</span>}
      {children}
      {onRemove && <ChipRemove label={label} onRemove={onRemove} />}
      {preview && <ChipTooltip id={previewId} quote={quote} source={source} />}
    </div>
  );
}
