import { useEffect, useRef } from "react";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { Untrusted } from "@/plan/chat/visible-controls";
import { ActionError } from "@/plan/ui/action-error";

export type SuggestionConfirmation =
  | { kind: "changed"; seen: string; then: string }
  | { kind: "invalid"; seen: string; errors: string[] };

function Passage({ label, text }: { label: string; text: string }) {
  return (
    <div className="space-y-1">
      <p className="font-medium">{label}</p>
      <blockquote className="border-l-2 border-hairline pl-2 whitespace-pre-wrap [overflow-wrap:anywhere]">
        {text === "" ? (
          <span className="text-muted-foreground">Empty passage</span>
        ) : (
          <Untrusted text={text} />
        )}
      </blockquote>
    </div>
  );
}

export function SuggestionDialog({
  confirmation,
  replacement,
  busy,
  error,
  close,
  confirm,
  restoreFocus,
}: {
  confirmation: SuggestionConfirmation;
  replacement: string;
  busy: boolean;
  error?: string;
  close: () => void;
  confirm: () => void;
  restoreFocus: () => void;
}) {
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => title.current?.focus({ preventScroll: true }), [confirmation]);
  const changed = confirmation.kind === "changed";
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open && !busy) close();
      }}
    >
      <DialogContent
        showCloseButton={false}
        className="max-h-[85dvh] overflow-y-auto sm:max-w-lg"
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          title.current?.focus();
        }}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          restoreFocus();
        }}
      >
        <DialogTitle ref={title} tabIndex={-1}>
          {changed ? "This passage changed" : "Save with errors"}
        </DialogTitle>
        <DialogDescription>
          {changed
            ? "Review the current passage before replacing it."
            : "Applying this suggestion leaves plan validation errors."}
        </DialogDescription>
        {changed ? (
          <div className="grid gap-3">
            <Passage label="Passage now" text={confirmation.seen} />
            <Passage label="Passage then" text={confirmation.then} />
            <Passage label="Suggestion" text={replacement} />
          </div>
        ) : (
          <div className="space-y-3">
            <Passage label="Passage now" text={confirmation.seen} />
            <ul className="list-disc space-y-1 pl-5">
              {confirmation.errors.map((message, index) => (
                <li key={index}>
                  <Untrusted text={message} />
                </li>
              ))}
            </ul>
          </div>
        )}
        {error && <ActionError message={error} />}
        <div className="flex flex-wrap justify-end gap-2">
          <Button type="button" variant="outline" disabled={busy} onClick={close}>
            Cancel
          </Button>
          <Button
            type="button"
            variant={changed ? "default" : "destructive"}
            disabled={busy}
            onClick={confirm}
          >
            {changed ? "Confirm" : "Save with errors"}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
