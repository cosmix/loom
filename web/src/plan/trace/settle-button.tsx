import { Check } from "lucide-react";
import { useLayoutEffect, useRef, type JSX, type ReactNode, type RefObject } from "react";

import type { TraceDoc } from "@/plan/api/schema-trace";
import { Untrusted } from "@/plan/chat/visible-controls";
import { shortSha } from "@/plan/review/changed-since-parts";
import { BusyText } from "@/plan/ui/busy-text";

import { settleWords } from "./doc-model";
import type { SettlePhase } from "./settle-flow";
import type { CommitNote } from "./settle-note";
import { SettleGlyph } from "./settle-glyph";
import { StateMenuButton } from "./state-menu";

/**
 * What the settle button reads: its state at rest, "Settling…" or "Unsettling…" from the press
 * until the write is answered (and while the trace catches up), "Committing…" while the commit
 * runs, and "Committed <sha>" for a moment once it is made and the button is no longer busy: a
 * commit that ends while the trace catches up waits for it, so the words never read done while
 * presses are still refused.
 */
export type SettleShow =
  | { kind: "rest" }
  | { kind: "settling" | "unsettling" }
  | { kind: "committing" }
  | { kind: "committed"; commit: string };

export function settleShow(phase: SettlePhase, note: CommitNote): SettleShow {
  if (note.kind === "pending") return { kind: "committing" };
  if (phase.kind === "working") return { kind: phase.clear ? "unsettling" : "settling" };
  if (note.kind === "committed") return { kind: "committed", commit: note.commit };
  return { kind: "rest" };
}

/**
 * Whether the button's work runs, so it is `aria-busy` and a press does nothing: a write not yet
 * shown by the trace, or a commit running.
 */
export function settleBusy(phase: SettlePhase, show: SettleShow): boolean {
  return phase.kind === "working" || show.kind === "committing";
}

/**
 * How long the button ignores presses once its words changed under the pointer: when it comes
 * back from its work (to its state or to "Committed <sha>"), when "Committed <sha>" gives way to
 * the state, and after a press opened its menu. A click meant for "Settling…" or "Committing…", or
 * the second click of a double click, would otherwise land on the new words and open or close the
 * menu. Long enough for a double click (most systems' default is 400-500 ms between its clicks),
 * short enough that a deliberate press is not refused; revisit if readers report refused presses.
 */
export const SETTLE_QUIET_MS = 400;

/**
 * The quiet window of `SETTLE_QUIET_MS`: `quiet()` is true inside it, `hush()` starts it (the
 * caller does when a press opens the menu), and the button's words settling down start it too.
 */
export function useQuietPresses(show: SettleShow, busy: boolean) {
  const until = useRef(0);
  const seen = useRef(`${show.kind}:${busy}`);
  const now = `${show.kind}:${busy}`;
  // Before paint, so a press on the new words is already refused when they are drawn.
  useLayoutEffect(() => {
    if (seen.current !== now && !busy) until.current = performance.now() + SETTLE_QUIET_MS;
    seen.current = now;
  }, [now, busy]);
  return {
    quiet: () => performance.now() < until.current,
    hush: () => {
      until.current = performance.now() + SETTLE_QUIET_MS;
    },
  };
}

/** Holds the committed label's width before a commit is known; never shown. */
const SHA_PLACEHOLDER = "0000000";

/**
 * One of the stacked labels, its glyph then its words. Only the active one is seen and named; an
 * inactive one keeps its width with its words drawn by CSS from `data-words`, so the button's text
 * is its active label's alone. `rich` is the active words when they are more than `words`.
 */
function Label(props: {
  kind: SettleShow["kind"];
  shown: SettleShow;
  words: string;
  rich?: ReactNode;
  glyph: (words: ReactNode) => ReactNode;
}): JSX.Element {
  const active = props.kind === props.shown.kind;
  const words = active ? (
    <span>{props.rich ?? props.words}</span>
  ) : (
    <span className="trace-settle-words" data-words={props.words} />
  );
  return (
    <span className="trace-settle-label" data-label={props.kind} aria-hidden={!active || undefined}>
      {props.glyph(words)}
    </span>
  );
}

const busy = (words: ReactNode) => <BusyText>{words}</BusyText>;

/**
 * Every label the button can read, stacked in one grid cell so the button keeps the width of the
 * widest and nothing beside it moves when the words change.
 */
function SettleLabels({ doc, show }: { doc: TraceDoc; show: SettleShow }): JSX.Element {
  const sha = shortSha(show.kind === "committed" ? show.commit : SHA_PLACEHOLDER);
  const state = (words: ReactNode) => (
    <>
      <SettleGlyph state={doc.settle} />
      {words}
    </>
  );
  const made = (words: ReactNode) => (
    <>
      <Check className="trace-settle-check" aria-hidden="true" />
      {words}
    </>
  );
  const rich = (
    <>
      Committed <Untrusted text={sha} />
    </>
  );
  return (
    <span className="trace-settle-labels">
      <Label
        kind="rest"
        shown={show}
        words={settleWords(doc.settle, doc.role).button}
        glyph={state}
      />
      <Label kind="settling" shown={show} words="Settling…" glyph={busy} />
      <Label kind="unsettling" shown={show} words="Unsettling…" glyph={busy} />
      <Label kind="committing" shown={show} words="Committing…" glyph={busy} />
      <Label kind="committed" shown={show} words={`Committed ${sha}`} rich={rich} glyph={made} />
    </span>
  );
}

/**
 * The one button: its label is the state, and a settled or moved state opens a menu from it.
 * While its work runs it stays the same element, `aria-busy` and `aria-disabled`; `data-phase`
 * names what it shows when not at rest.
 */
export function SettleButton(props: {
  doc: TraceDoc;
  buttonRef: RefObject<HTMLButtonElement | null>;
  reason: string | null;
  reasonId: string;
  open: boolean;
  show: SettleShow;
  busy: boolean;
  onPress: () => void;
}): JSX.Element {
  const { doc, buttonRef, reason, reasonId, open, show, busy, onPress } = props;
  // The button anchors the confirmation too, which no menu press opens.
  return (
    <StateMenuButton
      buttonRef={buttonRef}
      className="trace-settle-button"
      menu={doc.settle !== "draft"}
      open={open}
      busy={busy}
      data-settle={doc.settle}
      data-phase={show.kind === "rest" ? undefined : show.kind}
      aria-disabled={reason !== null || busy || undefined}
      aria-describedby={reason !== null ? reasonId : undefined}
      onClick={onPress}
    >
      <SettleLabels doc={doc} show={show} />
    </StateMenuButton>
  );
}

/**
 * The commit's words for assistive technology: one status element that stays mounted, so
 * "Committing…" turning into "Committed <sha>" is announced. The button draws both.
 */
export function CommitStatus({ note }: { note: CommitNote }): JSX.Element {
  return (
    <span role="status" className="sr-only">
      {note.kind === "pending" && "Committing…"}
      {note.kind === "committed" && (
        <>
          Committed <Untrusted text={shortSha(note.commit)} />
        </>
      )}
    </span>
  );
}
