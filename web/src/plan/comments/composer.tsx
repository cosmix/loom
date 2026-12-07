import { useEffect, useId, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { COMMENT_BODY_LIMIT } from "@/plan/api/schema-comments";
import { MentionList } from "@/plan/mentions/mention-list";
import { useMentions } from "@/plan/mentions/use-mentions";

import "./comment-thread.css";

/** How to reach someone from a comment: a mention lands in their inbox. */
const MENTION_HINT = "Write @name to notify someone.";

function useCommentInput(initialBody: string, busy: boolean) {
  const [body, setBody] = useState(initialBody);
  const input = useRef<HTMLTextAreaElement>(null);
  useEffect(() => input.current?.focus(), []);
  const mentions = useMentions({
    field: input,
    text: body,
    claude: false,
    disabled: busy,
    onPick: setBody,
  });
  return { body, input, mentions, change: setBody };
}

function CommentInput({
  field,
  id,
  label,
  busy,
  tooLong,
}: {
  field: ReturnType<typeof useCommentInput>;
  id: string;
  label: string;
  busy: boolean;
  tooLong: boolean;
}) {
  const { mentions } = field;
  return (
    <div className="comment-composer__field">
      <label htmlFor={id} className="comment-composer__label">
        {label}
      </label>
      <textarea
        id={id}
        ref={field.input}
        value={field.body}
        rows={3}
        readOnly={busy}
        placeholder={MENTION_HINT}
        className="comment-composer__input"
        aria-invalid={tooLong || undefined}
        aria-describedby={tooLong ? `${id}-limit` : undefined}
        {...mentions.fieldProps}
        onChange={(event) => {
          field.change(event.currentTarget.value);
          mentions.sync(event.currentTarget);
        }}
        onKeyDown={mentions.onKeyDown}
      />
      {!busy && <MentionList menu={mentions} />}
    </div>
  );
}

export type CommentComposerProps = {
  label: string;
  submitLabel: string;
  initialBody?: string;
  busy?: boolean;
  suggest?: boolean;
  onSubmit: (body: string, replacement?: string) => void;
  onCancel: () => void;
};

function ReplacementInput({
  id,
  replacement,
  update,
  busy,
}: {
  id: string;
  replacement: string | undefined;
  update: (replacement: string | undefined) => void;
  busy: boolean;
}) {
  return (
    <div className="comment-composer__field">
      <label className="comment-composer__check">
        <input
          type="checkbox"
          checked={replacement !== undefined}
          disabled={busy}
          onChange={(event) => update(event.currentTarget.checked ? "" : undefined)}
        />
        Suggest an edit
      </label>
      {replacement !== undefined && (
        <>
          <label htmlFor={id} className="comment-composer__label">
            Replacement text
          </label>
          <textarea
            id={id}
            rows={3}
            value={replacement}
            readOnly={busy}
            className="comment-composer__input comment-composer__replacement"
            aria-describedby={`${id}-hint`}
            onChange={(event) => update(event.currentTarget.value)}
          />
          <p id={`${id}-hint`} className="plan-fine">
            Leave empty to remove the passage.
          </p>
        </>
      )}
    </div>
  );
}

export function CommentComposer({
  label,
  submitLabel,
  initialBody = "",
  busy = false,
  suggest = false,
  onSubmit,
  onCancel,
}: CommentComposerProps) {
  const id = useId();
  const field = useCommentInput(initialBody, busy);
  const [replacement, setReplacement] = useState<string>();
  const tooLong = Array.from(field.body).length > COMMENT_BODY_LIMIT;
  const canSubmit = !busy && !tooLong && field.body.trim() !== "";
  return (
    <form
      className="comment-composer"
      data-comment-composer=""
      // A list of mentions takes its own Escape (and stops it); otherwise Escape cancels the
      // composer and the sheet around it stays open for another Escape to close.
      onKeyDown={(event) => {
        if (event.key !== "Escape" || event.nativeEvent.isComposing) return;
        event.stopPropagation();
        if (!busy) onCancel();
      }}
      onSubmit={(event) => {
        event.preventDefault();
        if (canSubmit) {
          if (suggest && replacement !== undefined) onSubmit(field.body, replacement);
          else onSubmit(field.body);
        }
      }}
    >
      <CommentInput field={field} id={id} label={label} busy={busy} tooLong={tooLong} />
      {tooLong && (
        <p id={`${id}-limit`} role="status" className="comment-composer__limit">
          A comment can contain at most 10,000 characters.
        </p>
      )}
      {suggest && (
        <ReplacementInput
          id={`${id}-replacement`}
          replacement={replacement}
          update={setReplacement}
          busy={busy}
        />
      )}
      <div className="comment-composer__actions">
        <Button type="button" size="sm" variant="ghost" onClick={onCancel} disabled={busy}>
          Cancel
        </Button>
        <Button type="submit" size="sm" disabled={!canSubmit}>
          {submitLabel}
        </Button>
      </div>
    </form>
  );
}
