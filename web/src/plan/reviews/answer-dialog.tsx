import { useState } from "react";

import { Dialog, DialogContent, DialogTitle, DialogTrigger } from "@/components/ui/dialog";
import { Untrusted } from "@/plan/chat/visible-controls";
import { ActionError } from "@/plan/ui/action-error";

import {
  CHANGE_COMMENT_LIMIT,
  QUIET_BUTTON,
  REVIEW_NOTE_LIMIT,
  useReviewAction,
  type ReviewDocument,
} from "./review-action";

type Props = {
  doc: ReviewDocument;
  mode: "approve" | "changes";
  version?: string | null;
  onSaved: () => void;
};

function AnswerForm({
  mode,
  version,
  text,
  setText,
  action,
  onSaved,
}: {
  mode: Props["mode"];
  version?: string | null;
  text: string;
  setText: (text: string) => void;
  action: ReturnType<typeof useReviewAction>;
  onSaved: () => void;
}) {
  const { busy, error, run } = action;
  const changes = mode === "changes";
  const value = text.trim();
  const limit = changes ? CHANGE_COMMENT_LIMIT : REVIEW_NOTE_LIMIT;
  const tooLong = Array.from(value).length > limit;
  const invalid = tooLong || (changes ? !value : !version);
  function submit() {
    if (invalid) return;
    const answer = changes
      ? value && ({ verdict: "changes", body: value } as const)
      : version && ({ verdict: "approve", version, note: value || undefined } as const);
    if (answer)
      void run({ kind: "answer", ...answer }).then((ok) => {
        if (ok) onSaved();
      });
  }
  return (
    <form
      className="space-y-3"
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      {!changes && version && (
        <p>
          Version{" "}
          <code title={version}>
            <Untrusted text={version.slice(0, 12)} />
          </code>
        </p>
      )}
      <label className="grid gap-1">
        {changes ? "Comment (required)" : "Note (optional)"}
        <textarea
          className="rounded border border-hairline bg-background p-2"
          rows={4}
          required={changes}
          aria-invalid={tooLong || undefined}
          disabled={busy}
          value={text}
          onChange={(event) => setText(event.target.value)}
        />
      </label>
      {tooLong && <ActionError message={`Use at most ${limit.toLocaleString()} characters.`} />}
      {!tooLong && error && <ActionError message={error} />}
      <button className="plan-button" type="submit" disabled={invalid} aria-disabled={busy}>
        {busy ? "Sending answer…" : changes ? "Send change request" : "Approve version"}
      </button>
    </form>
  );
}

export function AnswerDialog({ doc, mode, version, onSaved }: Props) {
  const [open, setOpen] = useState(false);
  const [openedVersion, setOpenedVersion] = useState<string | null>();
  const [text, setText] = useState("");
  const action = useReviewAction(doc);
  const title = mode === "approve" ? "Approve" : "Request changes";
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (next) setOpenedVersion(version);
        setOpen(next);
      }}
    >
      <DialogTrigger asChild>
        <button {...QUIET_BUTTON} disabled={mode === "approve" && !version}>
          {title}
        </button>
      </DialogTrigger>
      <DialogContent data-loom-plan aria-describedby={undefined} className="sm:max-w-lg">
        <DialogTitle>{title}</DialogTitle>
        <AnswerForm
          mode={mode}
          version={openedVersion}
          text={text}
          setText={setText}
          action={action}
          onSaved={() => {
            setOpen(false);
            setText("");
            onSaved();
          }}
        />
      </DialogContent>
    </Dialog>
  );
}
