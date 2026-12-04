import { useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import type { ApiResult } from "@/plan/api/client";
import { Untrusted } from "@/plan/chat/visible-controls";
import { returnFocusTo } from "@/plan/review/focus-return";
import { ActionError } from "@/plan/ui/action-error";
import { BusyText } from "@/plan/ui/busy-text";

import {
  fetchRestorePreview,
  restoreVersion,
  type RestorePreview,
  type RestoreRequest,
} from "./api";

type BlockTarget = NonNullable<RestoreRequest["block"]> & { expected: string };
export type RestoreTarget = Omit<RestoreRequest, "with_errors" | "block"> & {
  block?: BlockTarget;
};

interface Props {
  target: RestoreTarget;
  onClose: () => void;
  onRestored: () => void;
  onCompareAgain?: () => void;
  opener?: HTMLElement | null;
}

function useRestorePreview({ path, version }: RestoreTarget) {
  const [preview, setPreview] = useState<ApiResult<RestorePreview>>();
  useEffect(() => {
    const controller = new AbortController();
    let timer: ReturnType<typeof setTimeout>;
    async function refresh() {
      const result = await fetchRestorePreview(path, version, controller.signal);
      if (controller.signal.aborted) return;
      setPreview(result);
      timer = setTimeout(() => void refresh(), 2_000);
    }
    void refresh();
    return () => {
      controller.abort();
      clearTimeout(timer);
    };
  }, [path, version]);
  return preview;
}

function RestoreImpact({ preview }: { preview: RestorePreview }) {
  const people = preview.open_by.map(({ display_name }) => display_name);
  return (
    <div aria-live="polite" className="space-y-2">
      {people.length > 0 && (
        <p>
          Open now · <Untrusted text={people.join(", ")} />
        </p>
      )}
      {preview.running_turn && (
        <p>
          Claude is running <Untrusted text={preview.running_turn.turn} /> in chat{" "}
          <Untrusted text={preview.running_turn.chat} />.
        </p>
      )}
      {preview.locked ? (
        <p>This document is locked and cannot be restored.</p>
      ) : (
        preview.has_errors && <p>This version has plan validation errors.</p>
      )}
    </div>
  );
}

function useRestore({ target, onRestored }: Props, preview?: RestorePreview) {
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<{
    message: string;
    compareAgain: boolean;
    hasErrors: boolean;
  }>();
  const submitting = useRef(false);
  const withErrors = !!(preview?.has_errors || failure?.hasErrors);

  async function submit() {
    if (submitting.current || !preview || preview.locked || failure?.compareAgain) return;
    submitting.current = true;
    setBusy(true);
    const result = await restoreVersion({ ...target, with_errors: withErrors });
    submitting.current = false;
    setBusy(false);
    if (result.ok) onRestored();
    else {
      setFailure({
        message: result.message,
        compareAgain:
          !!target.block &&
          (result.status === 409 || (result.status === 400 && result.message === "No such block.")),
        hasErrors: result.status === 422,
      });
    }
  }

  return { busy, failure, withErrors, submit };
}

function RestoreButtons({
  label,
  busy,
  disabled,
  onClose,
  onConfirm,
}: {
  label: string;
  busy: boolean;
  disabled: boolean;
  onClose: () => void;
  onConfirm?: () => void;
}) {
  return (
    <div className="flex flex-wrap justify-end gap-2">
      <Button
        type="button"
        className="plan-button"
        data-look="quiet"
        disabled={busy}
        onClick={onClose}
      >
        Cancel
      </Button>
      <Button
        type="button"
        className="plan-button"
        data-look="primary"
        disabled={disabled}
        onClick={onConfirm}
      >
        {busy ? <BusyText>Saving…</BusyText> : label}
      </Button>
    </div>
  );
}

export function RestoreDialog(props: Props) {
  const { target, onClose, onCompareAgain } = props;
  const previewResult = useRestorePreview(target);
  const preview = previewResult?.ok ? previewResult.value : undefined;
  const { busy, failure, withErrors, submit } = useRestore(props, preview);
  const [opener] = useState(() =>
    document.activeElement instanceof HTMLElement ? document.activeElement : null,
  );
  const verb = target.block ? "Revert this block" : "Restore version";
  const previewError = previewResult && !previewResult.ok ? previewResult.message : undefined;
  const error = failure?.message ?? previewError;

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open && !busy) onClose();
      }}
    >
      <DialogContent
        showCloseButton={false}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          returnFocusTo(props.opener ?? opener);
        }}
      >
        <DialogTitle>{verb}</DialogTitle>
        <DialogDescription>
          {target.block
            ? "Replace this passage with its text from the earlier side of the comparison."
            : "Replace the document with this version, including any edits made while you confirm."}
        </DialogDescription>
        {!previewResult && (
          <p role="status">
            <BusyText>Checking the document…</BusyText>
          </p>
        )}
        {preview && <RestoreImpact preview={preview} />}
        {error && <ActionError message={error} />}
        <RestoreButtons
          label={failure?.compareAgain ? "Compare again" : withErrors ? "Save with errors" : verb}
          busy={busy}
          disabled={failure?.compareAgain ? !onCompareAgain : busy || !preview || preview.locked}
          onClose={onClose}
          onConfirm={failure?.compareAgain ? onCompareAgain : () => void submit()}
        />
      </DialogContent>
    </Dialog>
  );
}
