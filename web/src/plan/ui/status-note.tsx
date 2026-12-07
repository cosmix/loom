import { CircleAlert, CircleCheck, Info, TriangleAlert, X, type LucideIcon } from "lucide-react";
import { Popover as PopoverPrimitive } from "radix-ui";
import { createContext, use, useId, useState, type JSX, type ReactNode, type Ref } from "react";
import { Link } from "react-router";

import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { Popover, PopoverContent, PopoverTrigger } from "@/plan/header/popover";

import { OTHER_GLYPHS } from "./glyphs";
import "./status-note.css";

/** What a note asks of the reader: nothing, nothing (it went well), a second look, or a fix. */
export type StatusTone = "neutral" | "ok" | "warning" | "danger";

// One shape per tone, so the tone reads without its colour.
const TONE_GLYPHS: Record<StatusTone, LucideIcon> = {
  neutral: Info,
  ok: CircleCheck,
  warning: TriangleAlert,
  danger: CircleAlert,
};

const WHY_LABEL = "What this means";
/** The app bar's wait before a first tooltip (`HeaderTips`). */
const TIP_DELAY = 250;
const HelpGlyph = OTHER_GLYPHS.help;

/** The id of the statement a note's action is described by; null outside a note. */
const StatementId = createContext<string | null>(null);

const ACTION = {
  "data-size": "sm",
  "data-look": "secondary",
  className: "plan-button status-note__action inline-flex shrink-0 items-center justify-center",
} as const;

/**
 * A note's one action: a button (`onPress`) or, when it goes somewhere, a link (`to`). The label
 * is a verb ("Retry", "Compare"); the statement it stands after describes it.
 */
export function StatusNoteAction(
  props: { children: ReactNode } & (
    | { onPress: () => void; buttonRef?: Ref<HTMLButtonElement>; to?: undefined }
    | { to: string }
  ),
): JSX.Element {
  const describedBy = use(StatementId) ?? undefined;
  if (props.to !== undefined) {
    return (
      <Link to={props.to} {...ACTION} aria-describedby={describedBy}>
        {props.children}
      </Link>
    );
  }
  return (
    <button
      ref={props.buttonRef}
      type="button"
      {...ACTION}
      aria-describedby={describedBy}
      onClick={props.onPress}
    >
      {props.children}
    </button>
  );
}

/** The longer explanation behind a note: `label` names its button and the popover it opens. */
export interface StatusNoteWhy {
  label?: string;
  /** Paragraphs saying what the state means for the reader and what they can do about it. */
  children: ReactNode;
  /** The rule behind the state (when it shows, when it clears), set quieter under a hairline. */
  rule?: ReactNode;
}

/**
 * The explanation's button and its popover. The button is the help glyph alone, named and
 * explained by a tooltip saying its label, and stands in the statement's own line (see
 * `.status-note__why-anchor`). A press, Enter or Space opens the popover and moves focus in;
 * Escape, a press outside, a second press on the button or Close shuts it and returns focus.
 */
function Why({ why }: { why: StatusNoteWhy }): JSX.Element {
  const label = why.label ?? WHY_LABEL;
  const [open, setOpen] = useState(false);
  const [tip, setTip] = useState(false);
  return (
    <span className="status-note__why-anchor">
      <TooltipProvider delayDuration={TIP_DELAY}>
        <Popover open={open} onOpenChange={setOpen}>
          {/* Both open on the bottom: with the popover open the tooltip would draw over it and describe the button a second time. */}
          <Tooltip open={tip && !open} onOpenChange={setTip}>
            <TooltipTrigger asChild>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  data-size="sm"
                  data-look="quiet"
                  aria-label={label}
                  className="plan-button status-note__why inline-flex shrink-0 items-center justify-center"
                >
                  <HelpGlyph aria-hidden="true" />
                </button>
              </PopoverTrigger>
            </TooltipTrigger>
            <TooltipContent side="bottom" sideOffset={6} className="motion-reduce:animate-none">
              {label}
            </TooltipContent>
          </Tooltip>
          <PopoverContent
            aria-label={label}
            side="bottom"
            align="start"
            collisionPadding={16}
            className="status-note-why w-[min(26rem,calc(100vw-2rem))] motion-reduce:animate-none"
          >
            <div className="status-note-why__head">
              <h3 className="status-note-why__title">{label}</h3>
              <PopoverPrimitive.Close
                data-size="sm"
                data-look="quiet"
                className="plan-button status-note-why__close inline-flex shrink-0 items-center justify-center"
                aria-label="Close"
              >
                <X aria-hidden="true" />
              </PopoverPrimitive.Close>
            </div>
            <div className="status-note-why__body">
              {why.children}
              {why.rule != null && <div className="status-note-why__rule">{why.rule}</div>}
            </div>
          </PopoverContent>
        </Popover>
      </TooltipProvider>
    </span>
  );
}

/**
 * A status note (DESIGN.md, Status notes): one statement of a state the reader should know about,
 * led by a toned glyph, with one explanation button ending the statement's line and at most one
 * action after it. The statement is always on the page; the explanation opens from a button.
 *
 * `size` follows the text the note stands beside: `ui` (13px, the default) in a row or under a
 * control, `body` (14px) in a document heading's status row.
 */
export function StatusNote(props: {
  tone?: StatusTone;
  /** The glyph in place of the tone's own, where the state has one (a lock, the live dot). */
  glyph?: ReactNode;
  size?: "ui" | "body";
  /** One `StatusNoteAction`. */
  action?: ReactNode;
  why?: StatusNoteWhy;
  /** The statement: one sentence, drawn in full and never cut. */
  children: ReactNode;
}): JSX.Element {
  const { tone = "neutral", size = "ui", action, why, children } = props;
  const statementId = useId();
  const ToneGlyph = TONE_GLYPHS[tone];
  return (
    <div role="note" className="status-note" data-tone={tone} data-size={size}>
      <span className="status-note__glyph" aria-hidden="true">
        {props.glyph ?? <ToneGlyph />}
      </span>
      <div className="status-note__body">
        <span className="status-note__words">
          <span id={statementId}>{children}</span>
          {why && <Why why={why} />}
        </span>
        {action != null && (
          <span className="status-note__tools">
            <StatementId value={statementId}>{action}</StatementId>
          </span>
        )}
      </div>
    </div>
  );
}
