import { useAtomValue } from "jotai/react";
import { FileDiff } from "lucide-react";
import { useId, useRef, useState, type JSX, type ReactNode, type RefObject } from "react";

import { ISOLATED_LTR, Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { sourceHref } from "@/plan/feature/source-href";
import type { Build } from "@/plan/review/built-notes";
import { shortSha } from "@/plan/review/changed-since-parts";
import { serverInfoAtom } from "@/plan/state/atoms";

import { ChangesDialog, type Comparison } from "./changes-dialog";
import {
  failedLine,
  isFound,
  lookupReason,
  useSettledVersion,
  type Found,
  type Lookup,
} from "./settled-lookup";
import { StateMenu, StateMenuItem, type StatePress } from "./state-menu";

const NO_BASE = "No commit before the build date, so there is nothing to compare.";
const LOOKING = "Looking for the settled version.";

/** One thing the document can be compared with, as the menu lists it and the dialog opens it. */
interface Choice {
  id: string;
  label: ReactNode;
  note: string;
  /** Why it cannot open now; null while it can, or while the answer is still being asked for. */
  reason: string | null;
  busy: boolean;
  /** What the dialog shows; null while nothing can open. */
  open: Comparison | null;
  /** A failed lookup: choosing it asks again. */
  again: boolean;
}

/** The settled version's own words in the menu: its commit, or for a hosted document its version. */
function settledNote(found: Found): string {
  if (found.kind === "commit") return `Commit ${visibleControls(shortSha(found.commit))}`;
  return found.view.from === undefined
    ? "The settled version"
    : `Version ${visibleControls(shortSha(found.view.from))}`;
}

/** `menu`: the choice stands in a menu, whose item carries the failure and how to try again. */
function settledChoice(lookup: Lookup, look: "button" | "inline", menu: boolean): Choice {
  const found = isFound(lookup) ? lookup : null;
  const failed = failedLine(lookup, menu ? "it" : "See what changed");
  return {
    id: "settled",
    label: "Since you settled it",
    note: found ? settledNote(found) : menu ? (failed ?? "") : "",
    reason: lookupReason(lookup, look) ?? (menu ? null : failed),
    busy: lookup.kind === "asking",
    open: found && { kind: "settled", found },
    again: lookup.kind === "failed",
  };
}

function buildChoice(build: Build): Choice {
  const { slug, built, commit } = build;
  return {
    id: `build:${slug}`,
    label: <Untrusted text={`Since ${slug} was built`} />,
    note: `Built ${visibleControls(built)}`,
    reason: commit === null ? NO_BASE : null,
    busy: false,
    open: commit === null ? null : { kind: "build", slug, commit },
    again: false,
  };
}

/** The control inside a sentence: a link that opens the one comparison. */
function InlineLink(props: {
  href: string;
  choice: Choice;
  disabled: boolean;
  describedBy: string | undefined;
  opener: RefObject<HTMLElement | null>;
  onPress: () => void;
}): JSX.Element {
  const { href, choice, disabled, describedBy, opener, onPress } = props;
  return (
    <a
      ref={(node) => {
        opener.current = node;
      }}
      href={href}
      className="trace-changes"
      aria-disabled={disabled || undefined}
      aria-busy={choice.busy || undefined}
      aria-describedby={describedBy}
      onClick={(event) => {
        event.preventDefault();
        onPress();
      }}
    >
      See what changed
    </a>
  );
}

type ChangesProps = {
  /** The document whose Settled line is compared with; null when only builds are on offer. */
  settled: string | null;
  /** The file the comparison shows now. */
  compare: string;
  look: "button" | "inline";
  /** The plans that built from `compare`, each a comparison of its own (a heading button only). */
  builds?: Build[];
};

/** The settled comparison first, then one per build; `retry` asks a failed settled lookup again. */
function useChoices(props: ChangesProps) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const { settled, compare, look, builds = [] } = props;
  // A hosted document keeps versions of its own; a section compared against its plan's settle
  // has none of its own to compare, so it stays with the commit.
  const { lookup, retry } = useSettledVersion(settled, hosted && settled === compare);
  const menu = (lookup === null ? 0 : 1) + builds.length > 1;
  const choices = [
    ...(lookup ? [settledChoice(lookup, look, menu)] : []),
    ...builds.map(buildChoice),
  ];
  return { choices, menu, retry };
}

/**
 * Why nothing opens, as one line beside the control; null when something does. A menu with a
 * choice to open (`inMenu`) says nothing here: each choice carries its own reason as its note.
 */
function reasonLine(choices: Choice[], inMenu: boolean): string | null {
  if (inMenu) return null;
  return choices.flatMap((choice) => choice.reason ?? []).join(" ") || null;
}

function ReasonLine({ id, text }: { id: string; text: string }): JSX.Element {
  return (
    <span
      id={id}
      className="plan-fine text-muted-foreground trace-changes-reason"
      style={ISOLATED_LTR}
    >
      {visibleControls(text)}
    </span>
  );
}

/**
 * The heading's button. One comparison is the button itself; two or more put the menu behind the
 * same element, so focus held on it while the build notes load survives the chevron appearing.
 */
function ChangesButton(props: {
  choices: Choice[];
  menu: boolean;
  button: RefObject<HTMLButtonElement | null>;
  press: StatePress;
  onChoose: (choice: Choice) => void;
}): JSX.Element {
  const { choices, menu, button, press, onChoose } = props;
  return (
    <StateMenu
      label="See what changed"
      glyph={<FileDiff aria-hidden="true" />}
      className="trace-changes"
      buttonRef={button}
      menu={menu}
      press={press}
    >
      {(close) =>
        choices.map((choice) => (
          <StateMenuItem
            key={choice.id}
            label={choice.label}
            note={choice.note}
            reason={choice.reason ?? (choice.busy ? LOOKING : null)}
            onChoose={() => {
              close();
              onChoose(choice);
            }}
          />
        ))
      }
    </StateMenu>
  );
}

/**
 * The state behind the control: the choices, the comparison the reader opened (held until they
 * close it, whatever the choices become meanwhile), what a press does and the line saying why
 * nothing opens. The control is disabled only when nothing can open and nothing can be asked again.
 */
function useSeeWhatChanged(props: ChangesProps) {
  const { choices, menu, retry } = useChoices(props);
  const [shown, setShown] = useState<Comparison | null>(null);
  const reasonId = useId();
  const [first] = choices;
  const disabled = !choices.some((choice) => choice.open !== null || choice.again);
  const reason = reasonLine(choices, menu && !disabled);
  const choose = (choice: Choice) => {
    if (choice.open) setShown(choice.open);
    else if (choice.again) retry();
  };
  const press: StatePress = {
    blocked: disabled,
    busy: !menu && first?.busy === true,
    describedBy: reason === null ? undefined : reasonId,
    onPress: () => first && choose(first),
  };
  return {
    choices,
    first,
    menu,
    disabled,
    reason,
    reasonId,
    press,
    choose,
    shown,
    close: () => setShown(null),
  };
}

/**
 * "See what changed": the one control for everything `compare` can be compared with, opened in a
 * dialog over the page. One comparison is the button or link itself; two or more are a menu under
 * the button, one choice each, settled first.
 *
 * The settled comparison is `compare` against the commit holding `settled`'s current Settled line
 * (a hosted document: against its settled version), asked for as the control mounts. While it asks
 * the control is disabled; a line that was never committed has no version to compare with, so it
 * stays disabled and says why beside it. A lookup that failed says so and asks again on a press,
 * or in a menu on choosing it. A build comparison is `compare` against the last commit before the
 * plan's build date; one with no such commit is disabled and says why the same way. In a menu a
 * choice that cannot open is disabled with its reason as its note, and the button is disabled only
 * when none can open and none can be asked again. `look` is a heading button beside the settle
 * button, or a plain link inside a sentence.
 */
export function SeeWhatChanged(props: ChangesProps): JSX.Element | null {
  const { compare, look } = props;
  const state = useSeeWhatChanged(props);
  const opener = useRef<HTMLElement | null>(null);
  const button = useRef<HTMLButtonElement | null>(null);
  const { first, shown } = state;
  if (!first && !shown) return null;
  return (
    <>
      {first &&
        (look === "button" ? (
          <ChangesButton
            choices={state.choices}
            menu={state.menu}
            button={button}
            press={state.press}
            onChoose={state.choose}
          />
        ) : (
          <InlineLink
            href={sourceHref(compare)}
            choice={first}
            disabled={state.disabled}
            describedBy={state.press.describedBy}
            opener={opener}
            onPress={state.press.onPress}
          />
        ))}
      {state.reason !== null && <ReasonLine id={state.reasonId} text={state.reason} />}
      {shown && (
        <ChangesDialog
          path={compare}
          comparison={shown}
          opener={look === "button" ? button : opener}
          onClose={state.close}
        />
      )}
    </>
  );
}
