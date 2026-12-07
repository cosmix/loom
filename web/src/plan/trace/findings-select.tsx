import { useAtomValue } from "jotai/react";
import { X } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";

import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { authorBlockReasonAtom } from "@/plan/state/atoms";
import { ActionError } from "@/plan/ui/action-error";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { plural } from "@/plan/ui/plural";

import { BULK_MAX, setFindingsStatus } from "./findings-actions";
import { ADDRESSING, DismissForm, useSetStatus, type Context } from "./findings-controls";
import type { Selection } from "./findings-selection";

import "./findings-select.css";

// Dismissing several findings at once: a checkbox on each card of the lanes that wait on the
// reader, a bar that names the selection and opens one reason form, and ONE `status-many` request
// for all of them (a request per finding would conflict on the ledger hash after the first write).

/** A checkbox; `name` is its accessible name when no `children` label it. */
export function PickBox(props: {
  checked: boolean;
  /** Some but not all of a group are ticked. */
  mixed?: boolean;
  name?: string;
  onChange: (on: boolean) => void;
  children?: ReactNode;
}) {
  const { checked, mixed = false, name, onChange, children } = props;
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (input.current) input.current.indeterminate = mixed;
  }, [mixed]);
  return (
    <label className="findings-pick">
      <input
        ref={input}
        type="checkbox"
        checked={checked}
        aria-label={name}
        onChange={(event) => onChange(event.currentTarget.checked)}
      />
      {children}
    </label>
  );
}

/** The dialog's body: it mounts with the dialog, so a failure never outlives one dismissal. */
function DismissBody(
  props: Context & { ids: readonly string[]; onDismissed: () => void; onDone: () => void },
) {
  const { feature, ledger, ids, onDismissed, onDone } = props;
  const [failure, setFailure] = useState<string | null>(null);
  const { busy, set } = useSetStatus(feature, ledger, setFailure);
  const dismiss = async (reason: string) => {
    const status = { kind: "dismissed", detail: reason } as const;
    if (!(await set((hash) => setFindingsStatus(feature, ids, hash, status)))) return;
    onDismissed();
    onDone();
  };
  return (
    <>
      <DialogTitle className="findings-bulk__title">
        Dismiss {plural(ids.length, "finding")}
      </DialogTitle>
      <DialogDescription className="findings-bulk__note">
        One reason is recorded on every one of them. Reopen a finding to put it back.
      </DialogDescription>
      <DismissForm
        busy={busy}
        ledger={ledger}
        onConfirm={(reason) => void dismiss(reason)}
        onCancel={onDone}
      />
      {failure !== null && <ActionError message={failure} />}
    </>
  );
}

/**
 * The one reason form for the findings that were selected when it opened, in a dialog over the
 * board. `asked` is that snapshot; only the ones `live` still holds are dismissed, so a retry
 * after a reload never writes to a finding that left its lane. The dialog closes when none is left.
 */
function DismissSelected(
  props: Context & {
    asked: readonly string[];
    live: readonly string[];
    open: boolean;
    onOpenChange: (open: boolean) => void;
    onDismissed: () => void;
  },
) {
  const { asked, live, open, onOpenChange, onDismissed, ...context } = props;
  const ids = asked.filter((id) => live.includes(id));
  const empty = ids.length === 0;
  useEffect(() => {
    if (open && empty) onOpenChange(false);
  }, [open, empty, onOpenChange]);
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        showCloseButton={false}
        data-loom-plan=""
        className="findings-bulk"
        onCloseAutoFocus={(event) => {
          // The bar is gone once its findings are dismissed; focus goes to the board's first card.
          event.preventDefault();
          const card = document.querySelector<HTMLElement>(".findings-card > button");
          (document.querySelector<HTMLElement>(".findings-bar button") ?? card)?.focus();
        }}
      >
        <DismissBody
          {...context}
          ids={ids}
          onDismissed={onDismissed}
          onDone={() => onOpenChange(false)}
        />
      </DialogContent>
    </Dialog>
  );
}

/**
 * The bar under the board while findings are selected: how many, Dismiss them, or clear the
 * selection. It stays in view while the lanes scroll; a card that takes focus scrolls clear of it
 * (`findings-select.css`).
 */
export function SelectionBar(props: Context & { selection: Selection }) {
  const { selection, ...context } = props;
  const [open, setOpen] = useState(false);
  const [asked, setAsked] = useState<readonly string[]>([]);
  const authorBlock = useAtomValue(authorBlockReasonAtom);
  const count = selection.ids.length;
  const blocked =
    authorBlock ??
    (context.addressing ? ADDRESSING : null) ??
    (selection.tooMany ? `Select at most ${BULK_MAX} findings to dismiss at once` : null);
  const ask = () => {
    setAsked(selection.ids);
    setOpen(true);
  };
  return (
    <>
      {/* Mounted before the first tick, so "1 selected" is announced: a live region that appears
          with its text is not. The bar's own count is plain text, so it is not read twice. */}
      <span className="sr-only" aria-live="polite">
        {count > 0 ? `${count} selected` : ""}
      </span>
      {count > 0 && (
        <div className="findings-bar" role="region" aria-label="Selected findings">
          <span className="findings-bar__count">{count} selected</span>
          <DisabledReason look="secondary" reason={blocked} reasonPlacement="inline" onClick={ask}>
            <X aria-hidden="true" />
            Dismiss {count} selected
          </DisabledReason>
          <DisabledReason look="quiet" reason={null} onClick={selection.clear}>
            Clear selection
          </DisabledReason>
        </div>
      )}
      <DismissSelected
        {...context}
        asked={asked}
        live={selection.ids}
        open={open}
        onOpenChange={setOpen}
        onDismissed={selection.clear}
      />
    </>
  );
}
