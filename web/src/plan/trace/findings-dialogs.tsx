import { useState, type ReactNode } from "react";

import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { Untrusted } from "@/plan/chat/visible-controls";
import { scopeLabel } from "@/plan/findings-chat/discuss";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { plural } from "@/plan/ui/plural";

import { dropReason, editGroup, REASON_MAX, setFindingsStatus } from "./findings-actions";
import { sendMove, type FindingsContext, type OpenAsk } from "./findings-context";

import "./findings-overlays.css";

// The three small questions of the page: why drop (optional), what to call a new group, and a
// group's title and summary. A dialog sends the ledger hash read when it opened and closes as it is
// confirmed; a refusal is told under the block or in the bar that asked, and what was typed is kept
// for the next try.

function Frame(props: {
  title: string;
  note?: string;
  confirm: string;
  /** Why the confirm cannot run; null when it can. */
  blocked: string | null;
  from: HTMLElement | null;
  onConfirm: () => void;
  onClose: () => void;
  children: ReactNode;
}) {
  const { title, note, confirm, blocked, from, onConfirm, onClose, children } = props;
  const submit = () => {
    if (blocked === null) onConfirm();
  };
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent
        data-loom-plan=""
        showCloseButton={false}
        className="findings-dialog"
        // Radix describes the dialog by its note; with none it wants the attribute left out.
        {...(note === undefined && { "aria-describedby": undefined })}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          if (from?.isConnected) from.focus();
        }}
      >
        <DialogTitle className="findings-dialog__title">
          <Untrusted text={title} />
        </DialogTitle>
        {note !== undefined && (
          <DialogDescription className="findings-dialog__note">{note}</DialogDescription>
        )}
        <form
          className="findings-dialog__form"
          onSubmit={(event) => {
            event.preventDefault();
            submit();
          }}
        >
          {children}
          <div className="maps-actions">
            <DisabledReason reason={blocked} onClick={submit}>
              {confirm}
            </DisabledReason>
            <DisabledReason look="quiet" reason={null} onClick={onClose}>
              Cancel
            </DisabledReason>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function Field(props: { label: string; children: ReactNode }) {
  return (
    <label className="findings-field">
      <span className="plan-fine">{props.label}</span>
      {props.children}
    </label>
  );
}

/** What a reader typed and has not saved yet; an untouched field is absent. */
interface Draft {
  reason?: string;
  title?: string;
  summary?: string;
}

interface Props<Kind extends OpenAsk> {
  ctx: FindingsContext;
  ask: Kind;
  draft: Draft;
  keep: (typed: Draft) => void;
  /** Lets the draft go, once the ledger took it. */
  forget: () => void;
  onClose: () => void;
}

type IdsAsk = OpenAsk & { kind: "drop" | "new-group" };

function DropDialog({ ctx, ask, draft, keep, forget, onClose }: Props<IdsAsk>) {
  const { ids, send, done, from, hash } = ask;
  const text = draft.reason ?? "";
  const drop = async () => {
    if (hash === null) return;
    const status = { kind: "dropped", detail: dropReason(text) } as const;
    const settle = ctx.follow(ids);
    onClose();
    if (!(await send(() => setFindingsStatus(ctx.feature, ids, hash, status)))) return;
    forget();
    done?.();
    settle(`Dropped ${scopeLabel(ids, null)}`);
  };
  return (
    <Frame
      title={ids.length === 1 ? `Drop ${ids[0]}` : `Drop ${plural(ids.length, "finding")}`}
      note="Dropped findings are listed under Closed. Reopen puts one back."
      confirm="Confirm drop"
      blocked={ctx.gate.writeReason}
      from={from}
      onConfirm={() => void drop()}
      onClose={onClose}
    >
      <Field label="Reason (optional)">
        <input
          type="text"
          value={text}
          maxLength={REASON_MAX}
          onChange={(event) => keep({ reason: event.currentTarget.value })}
        />
      </Field>
    </Frame>
  );
}

function NewGroupDialog({ ctx, ask, draft, keep, forget, onClose }: Props<IdsAsk>) {
  const { ids, send, done, from, hash } = ask;
  const title = draft.title ?? "";
  const named = title.trim();
  const move = async () => {
    if (hash === null) return;
    const to = { group: "new", title: named } as const;
    onClose();
    if (!(await sendMove(ctx, send, { ids, hash, to }))) return;
    forget();
    done?.();
  };
  return (
    <Frame
      title={`Move ${plural(ids.length, "finding")} to a new group`}
      confirm="Create group"
      blocked={ctx.gate.writeReason ?? (named === "" ? "Write a title" : null)}
      from={from}
      onConfirm={() => void move()}
      onClose={onClose}
    >
      <Field label="Group title">
        <input type="text" value={title} onChange={(e) => keep({ title: e.currentTarget.value })} />
      </Field>
    </Frame>
  );
}

function RenameDialog(props: Props<OpenAsk & { kind: "rename" }>) {
  const { ctx, ask, draft, keep, forget, onClose } = props;
  const { group, send, hash } = ask;
  const title = draft.title ?? group.title;
  const summary = draft.summary ?? group.summary;
  const named = title.trim();
  const save = async () => {
    if (hash === null) return;
    const change = { title: named, summary: summary.trim() };
    onClose();
    if (await send(() => editGroup(ctx.feature, group.id, hash, change))) forget();
  };
  return (
    <Frame
      title="Rename group"
      confirm="Save group"
      blocked={ctx.gate.writeReason ?? (named === "" ? "Write a title" : null)}
      from={ask.from}
      onConfirm={() => void save()}
      onClose={onClose}
    >
      <Field label="Title">
        <input type="text" value={title} onChange={(e) => keep({ title: e.currentTarget.value })} />
      </Field>
      <Field label="Summary">
        <textarea
          rows={4}
          value={summary}
          onChange={(e) => keep({ summary: e.currentTarget.value })}
        />
      </Field>
    </Frame>
  );
}

export function FindingsDialogs(props: {
  ctx: FindingsContext;
  ask: OpenAsk | null;
  onClose: () => void;
}) {
  const { ctx, ask, onClose } = props;
  // A draft outlives its dialog, so a refused change keeps what was typed for the same scope.
  const [drafts, setDrafts] = useState<Record<string, Draft>>({});
  if (ask === null) return null;
  const key = `${ask.kind} ${ask.kind === "rename" ? ask.group.id : ask.ids.join(",")}`;
  const shared = {
    ctx,
    onClose,
    draft: drafts[key] ?? {},
    keep: (typed: Draft) => setDrafts((held) => ({ ...held, [key]: { ...held[key], ...typed } })),
    forget: () => setDrafts(({ [key]: _saved, ...rest }) => rest),
  };
  if (ask.kind === "rename") return <RenameDialog {...shared} ask={ask} />;
  if (ask.kind === "new-group") return <NewGroupDialog {...shared} ask={ask} />;
  return <DropDialog {...shared} ask={ask} />;
}
