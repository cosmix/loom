import { useAtomValue } from "jotai/react";
import { useId, useRef, useState, type JSX, type RefObject } from "react";

import type { TraceDoc } from "@/plan/api/schema-trace";
import { Untrusted } from "@/plan/chat/visible-controls";
import { Popover } from "@/plan/header/popover";
import { roleForFeatureAtom } from "@/plan/members/role-atoms";
import {
  authorBlockReasonAtom,
  hostedStoppingReasonAtom,
  serverInfoAtom,
} from "@/plan/state/atoms";

import { changeTarget, settleWords } from "./doc-model";
import { docOfPath, shownSettle } from "./model";
import { SettleConfirm } from "./settle-confirm";
import {
  CommitStatus,
  SettleButton,
  settleBusy,
  settleShow,
  useQuietPresses,
} from "./settle-button";
import { LATE_NOTICE, useSettle, type SettlePhase } from "./settle-flow";
import type { CommitNote } from "./settle-note";
import { SettleGlyph } from "./settle-glyph";
import { SettleMenu } from "./settle-menu";
import { SettleSurface, useNarrow } from "./settle-surface";
import { ChangesSinceSettled } from "./settled-changes";
import { useTrace } from "./state";

import "./trace.css";

const CONFIRM_TITLE = "Settle with open items?";

type Flow = ReturnType<typeof useSettle>;

/** The confirmation of an `unresolved` answer, else the menu the button opened. */
function SettlePanel(props: {
  feature: string;
  doc: TraceDoc;
  flow: Flow;
  hosted: boolean;
  blocked: boolean;
  menu: ReturnType<typeof useSettleMenu>;
}): JSX.Element | null {
  const { feature, doc, flow, hosted, blocked, menu } = props;
  const { phase } = flow;
  if (phase.kind === "confirm") {
    return (
      <SettleConfirm
        feature={feature}
        path={doc.path}
        myCalls={hosted ? doc.my_calls : phase.myCalls}
        openQuestions={hosted ? doc.open_questions : phase.openQuestions}
        hosted={hosted}
        blocked={blocked}
        onConfirm={() => menu.run(flow.confirm)}
        onCancel={flow.dismiss}
      />
    );
  }
  if (!menu.menuOpen) return null;
  const choose = (go: () => Promise<boolean>) => {
    menu.closeMenu();
    menu.run(go);
  };
  return (
    <SettleMenu
      moved={doc.settle !== "settled"}
      onSettle={() => choose(flow.settle)}
      onUnsettle={() => choose(flow.unsettle)}
    />
  );
}

/** The menu's state, the focus that returns to the button, and the runner of a flow step. */
function useSettleMenu(flow: Flow, button: RefObject<HTMLButtonElement | null>) {
  const [menuOpen, setMenuOpen] = useState(false);
  const confirming = flow.phase.kind === "confirm";
  const focusButton = () => button.current?.focus();
  return {
    menuOpen,
    open: menuOpen || confirming,
    focusButton,
    closeMenu: () => setMenuOpen(false),
    toggleMenu: () => setMenuOpen((open) => !open),
    // Closing from outside or with Escape also drops a pending confirmation.
    close: () => {
      setMenuOpen(false);
      if (confirming) flow.dismiss();
    },
    // A written line turns the button's words; focus stays on the same button.
    run: (go: () => Promise<boolean>) =>
      void go().then((written) => {
        if (written) focusButton();
      }),
  };
}

/** A commit that went wrong, or whose result was lost, as an alert: errors need their text. */
function CommitAlert({ note }: { note: CommitNote }): JSX.Element | null {
  if (note.kind !== "failed") return null;
  return (
    <span role="alert" className="trace-settle-note">
      <Untrusted text={note.message} />
    </span>
  );
}

/** The phase's notice: why a press did nothing, or a written line the page has not caught up on. */
function phaseNotice(phase: SettlePhase): string | null {
  if (phase.kind === "notice") return phase.message;
  return phase.kind === "late" ? LATE_NOTICE : null;
}

/**
 * What stands beside the button: why it is disabled, the way to see what changed, an alert, and
 * the commit's words for assistive technology (the button draws them).
 */
function SettleAside(props: {
  feature: string;
  doc: TraceDoc;
  flow: Flow;
  reason: string | null;
  reasonId: string;
}): JSX.Element {
  const { feature, doc, flow, reason, reasonId } = props;
  const { trace } = useTrace(feature);
  const target = trace ? changeTarget(trace, doc) : null;
  const notice = phaseNotice(flow.phase);
  return (
    <>
      {reason !== null && (
        <span id={reasonId} className="plan-fine text-muted-foreground">
          <Untrusted text={reason} />
        </span>
      )}
      {target && (
        <ChangesSinceSettled settled={target.settled} compare={target.compare} look="button" />
      )}
      {notice !== null && (
        <span role="alert" className="trace-settle-note">
          <Untrusted text={notice} />
        </span>
      )}
      <CommitAlert note={flow.note} />
      <CommitStatus note={flow.note} />
    </>
  );
}

function SettleTrigger(props: {
  doc: TraceDoc;
  flow: Flow;
  reason: string | null;
  reasonId: string;
  button: RefObject<HTMLButtonElement | null>;
  menu: ReturnType<typeof useSettleMenu>;
}): JSX.Element {
  const { doc, flow, reason, reasonId, button, menu } = props;
  const show = settleShow(flow.phase, flow.note);
  const busy = settleBusy(flow.phase, show);
  const presses = useQuietPresses(show, busy);
  const press = () => {
    if (reason !== null || busy || presses.quiet()) return;
    flow.endCommitted();
    if (doc.settle === "draft") return menu.run(flow.settle);
    if (!menu.open) presses.hush();
    menu.toggleMenu();
  };
  return (
    <SettleButton
      doc={doc}
      buttonRef={button}
      reason={reason}
      reasonId={reasonId}
      open={menu.open}
      show={show}
      busy={busy}
      onPress={press}
    />
  );
}

function SettleInteractive(props: { feature: string; doc: TraceDoc; hash: string }): JSX.Element {
  const { feature, doc, hash } = props;
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const reason = useAtomValue(hosted ? hostedStoppingReasonAtom : authorBlockReasonAtom);
  const flow = useSettle(feature, doc, hash, hosted);
  const narrow = useNarrow();
  const reasonId = useId();
  const button = useRef<HTMLButtonElement>(null);
  const menu = useSettleMenu(flow, button);
  const confirming = flow.phase.kind === "confirm";
  return (
    <div className="trace-settle-control">
      <Popover
        open={menu.open && !narrow}
        modal={hosted}
        onOpenChange={(next) => !next && menu.close()}
      >
        <SettleTrigger {...{ doc, flow, reason, reasonId, button, menu }} />
        <SettleSurface
          open={menu.open}
          narrow={narrow}
          label={settleSurfaceLabel(doc, confirming, hosted)}
          showTitle={confirming}
          onClose={menu.close}
          returnFocus={menu.focusButton}
          button={button}
        >
          <SettlePanel
            feature={feature}
            doc={doc}
            flow={flow}
            hosted={hosted}
            blocked={reason !== null}
            menu={menu}
          />
        </SettleSurface>
      </Popover>
      <SettleAside feature={feature} doc={doc} flow={flow} reason={reason} reasonId={reasonId} />
    </div>
  );
}

function settleSurfaceLabel(doc: TraceDoc, confirming: boolean, hosted: boolean): string {
  if (!confirming) return settleWords(doc.settle, doc.role).button;
  return hosted ? "Settle document?" : CONFIRM_TITLE;
}

function SettleBody(props: {
  feature: string;
  doc: TraceDoc;
  hash: string | null;
  locked: boolean | undefined;
}): JSX.Element {
  const { feature, doc, hash, locked } = props;
  // A locked document, and one whose hash has not loaded, show the state alone.
  if (locked || hash === null) {
    return (
      <span className="trace-settle-state" data-settle={doc.settle}>
        <SettleGlyph state={doc.settle} />
        {settleWords(doc.settle, doc.role).chip}
      </span>
    );
  }
  return <SettleInteractive feature={feature} doc={doc} hash={hash} />;
}

/** What `SettleControl` takes as `locked` for an opened document; undefined until one is open. */
export function docIsLocked(
  doc: { lock: unknown; editable: boolean } | null | undefined,
): boolean | undefined {
  return doc ? doc.lock !== null || !doc.editable : undefined;
}

/**
 * A document's settle state as one button, whose label is the state: "Mark settled" for a draft,
 * and for a settled or moved one the state with a menu of what the reader may do about it. `path`
 * is the repository path, `hash` the opened document's save hash and `locked` the server's answer
 * for it (`lock !== null` or not `editable`). Renders nothing for a path the trace does not know (a
 * brief, a file outside the feature's documents) or for done work, which is never settled
 * (`shownSettle`: a locked plan, a done feature's vision and metaplan).
 */
export function SettleControl(props: {
  feature: string;
  path: string;
  hash: string | null;
  locked?: boolean;
}): JSX.Element | null {
  const roleForFeature = useAtomValue(roleForFeatureAtom);
  const { trace } = useTrace(props.feature);
  const doc = trace ? docOfPath(trace, props.path) : undefined;
  if (roleForFeature(props.feature) !== "owner" || !doc || shownSettle(doc) === null) return null;
  // Keyed by document: a phase or lookup in flight for one must not show under the next.
  return (
    <SettleBody
      key={doc.path}
      feature={props.feature}
      doc={doc}
      hash={props.hash}
      locked={props.locked}
    />
  );
}
