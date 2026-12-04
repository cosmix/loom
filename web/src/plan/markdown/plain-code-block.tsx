import { CopyIcon } from "lucide-react";
import { type JSX, useRef } from "react";

import { visibleBidi } from "@/lib/visible-bidi";
import type { SourceRun } from "@/plan/live/source-map";
import { CopyButton, selectContents } from "@/plan/markdown/copy-button";

/**
 * A fenced or indented block as plain monospace text with its language label and a copy control.
 * `note` is a muted line under the source (the diagram renderer's fallback explanation).
 */
export function PlainCodeBlock({
  value,
  lang,
  note,
  sourceRun,
}: {
  value: string;
  lang: string | null;
  note?: string;
  sourceRun?: SourceRun;
}): JSX.Element {
  const code = useRef<HTMLElement>(null);
  return (
    <div className="md-code">
      <div className="md-code-bar">
        {lang ? <span className="md-code-lang">{lang}</span> : <span />}
        <CopyButton
          text={value}
          label={lang ? `Copy ${lang} code` : "Copy code"}
          icon={CopyIcon}
          onFailed={() => selectContents(code.current)}
        />
      </div>
      {/* Focusable so a keyboard can scroll a long line sideways. */}
      <pre tabIndex={0}>
        {/* The copy control keeps the true bytes; only the display neutralises bidi controls. */}
        <code ref={code} {...sourceRun}>
          {visibleBidi(value)}
        </code>
      </pre>
      {note ? <p className="md-code-note">{note}</p> : null}
    </div>
  );
}
