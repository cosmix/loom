import { useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";

import { z } from "@/api/zod";
import { Dialog, DialogContent, DialogTitle, DialogTrigger } from "@/components/ui/dialog";
import { apiGet, apiPost, type ApiResult } from "@/plan/api/client";
import { Untrusted } from "@/plan/chat/visible-controls";
import { ActionError } from "@/plan/ui/action-error";
import { BusyText } from "@/plan/ui/busy-text";
import { HEADING_BUTTON } from "@/plan/ui/doc-heading";

const changesSchema = z.object({ paths: z.array(z.string()) });
const commitSchema = z.object({
  ok: z.boolean(),
  commit: z.string().nullable(),
  output: z.string(),
});

type Changes = z.infer<typeof changesSchema>;
type Commit = z.infer<typeof commitSchema>;

function useCommitChanges(feature: string, open: boolean) {
  const query = new URLSearchParams({ feature });
  const changesUrl = `/api/feature/changes?${query}`;
  const [changes, setChanges] = useState<ApiResult<Changes>>();
  const [result, setResult] = useState<ApiResult<Commit>>();
  const [busy, setBusy] = useState(false);
  const [revision, setRevision] = useState(0);
  const sending = useRef(false);

  function reload() {
    setChanges(undefined);
    setRevision((value) => value + 1);
  }

  function reset() {
    setChanges(undefined);
    setResult(undefined);
  }

  useEffect(() => {
    if (!open) return;
    const controller = new AbortController();
    void apiGet(changesUrl, changesSchema, controller.signal).then((answer) => {
      if (!controller.signal.aborted) setChanges(answer);
    });
    return () => controller.abort();
  }, [open, changesUrl, revision]);

  async function submit(message: string) {
    if (sending.current || !changes?.ok || !changes.value.paths.length) return;
    sending.current = true;
    setBusy(true);
    setResult(undefined);
    const answer = await apiPost(
      `/api/feature/commit?${query}`,
      { paths: changes.value.paths, message },
      commitSchema,
      { contentType: "json" },
    );
    if (!answer.ok && answer.error === "invalid_paths") reload();
    setResult(answer);
    setBusy(false);
    sending.current = false;
  }

  return { changes, result, busy, sending, submit, reload, reset };
}

type FormProps = {
  paths: string[];
  message: string;
  setMessage: (message: string) => void;
  action: ReturnType<typeof useCommitChanges>;
};

function CommitForm({ paths, message, setMessage, action }: FormProps) {
  const { busy, result, submit } = action;
  const value = message.trim();
  const tooLong = new TextEncoder().encode(value).length > 2_000;
  const invalid = tooLong || value.includes("\0");
  const locked = busy || (result?.ok && result.value.ok);

  function onSubmit(event: FormEvent) {
    event.preventDefault();
    if (!invalid && value && !locked) void submit(value);
  }

  return (
    <form className="space-y-3 [overflow-wrap:anywhere]" onSubmit={onSubmit}>
      <ul aria-label="Changed documents" className="list-disc space-y-1 pl-5 font-mono">
        {paths.map((path) => (
          <li key={path}>
            <Untrusted text={path} />
          </li>
        ))}
      </ul>
      <label className="grid gap-1">
        Commit message
        <textarea
          className="rounded border border-hairline bg-background p-2"
          rows={3}
          required
          aria-invalid={invalid || undefined}
          readOnly={locked}
          value={message}
          onChange={(event) => setMessage(event.target.value)}
        />
      </label>
      {invalid && <ActionError message="Use a message of up to 2,000 bytes with no NUL byte." />}
      <button
        type="submit"
        className="plan-button"
        data-look="primary"
        disabled={invalid || !value}
        aria-disabled={locked || undefined}
      >
        Commit changes
      </button>
    </form>
  );
}

type StatusProps = Pick<ReturnType<typeof useCommitChanges>, "changes" | "result" | "busy">;

function CommitStatus({ changes, result, busy }: StatusProps) {
  const answer = result?.ok ? result.value : undefined;
  let status: ReactNode;
  if (busy) {
    status = <BusyText>Committing changes…</BusyText>;
  } else if (answer) {
    status = answer.ok ? (
      <p className="[overflow-wrap:anywhere]">
        {answer.commit ? (
          <>
            Committed as{" "}
            <code>
              <Untrusted text={answer.commit} />
            </code>
            .
          </>
        ) : (
          "Changes committed."
        )}
      </p>
    ) : (
      <p>Changes were not committed.</p>
    );
  } else if (!changes) {
    status = <BusyText>Loading changed documents…</BusyText>;
  } else if (changes.ok) {
    const count = changes.value.paths.length;
    status =
      count > 0 ? (
        <span className="sr-only">
          {count} changed {count === 1 ? "document" : "documents"}.
        </span>
      ) : (
        <p>No changed documents.</p>
      );
  }

  return (
    <>
      <div role="status">{status}</div>
      {result && !result.ok && <ActionError title="Commit failed" message={result.message} />}
      {answer?.output && (
        <pre className="rounded bg-muted p-2 whitespace-pre-wrap [overflow-wrap:anywhere]">
          <Untrusted text={answer.output} />
        </pre>
      )}
    </>
  );
}

export function CommitChangesDialog({ feature }: { feature: string }) {
  const [open, setOpen] = useState(false);
  const [message, setMessage] = useState("");
  const action = useCommitChanges(feature, open);
  const { changes, result, busy, sending, reload, reset } = action;

  function changeOpen(next: boolean) {
    if (sending.current) return;
    if (!next) {
      reset();
      setMessage("");
    }
    setOpen(next);
  }

  return (
    <Dialog open={open} onOpenChange={changeOpen}>
      <DialogTrigger asChild>
        <button type="button" {...HEADING_BUTTON}>
          Commit changes
        </button>
      </DialogTrigger>
      <DialogContent
        data-loom-plan
        aria-describedby={undefined}
        showCloseButton={!busy}
        className="max-h-[85dvh] overflow-y-auto sm:max-w-lg"
      >
        <DialogTitle>Commit changes</DialogTitle>
        {changes?.ok && changes.value.paths.length > 0 && (
          <CommitForm
            paths={changes.value.paths}
            message={message}
            setMessage={setMessage}
            action={action}
          />
        )}
        {changes && !changes.ok && (
          <div className="space-y-2">
            <ActionError title="Could not load changed documents" message={changes.message} />
            <button type="button" className="plan-button" data-look="secondary" onClick={reload}>
              Retry
            </button>
          </div>
        )}
        <CommitStatus changes={changes} result={result} busy={busy} />
      </DialogContent>
    </Dialog>
  );
}
