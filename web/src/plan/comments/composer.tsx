import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { apiGet } from "@/plan/api/client";
import { COMMENT_BODY_LIMIT } from "@/plan/api/schema-comments";
import { peopleViewSchema, type PersonView } from "@/plan/api/schema";
import { Untrusted } from "@/plan/chat/visible-controls";
import { ActionError } from "@/plan/ui/action-error";

/** How to reach someone from a comment: a mention lands in their inbox. */
const MENTION_HINT = "Write @name to notify someone.";

type Mention = { start: number; end: number; query: string };

function mentionAt(body: string, start: number, end: number): Mention | null {
  if (start !== end) return null;
  const match = /(?:^|[^\p{L}\p{N}_@])@([^\n@]{0,80})$/u.exec(body.slice(0, end));
  if (!match) return null;
  const query = match[1]!;
  return { start: end - query.length - 1, end, query: query.trim() };
}

function MentionList({
  query,
  onChoose,
}: {
  query: string;
  onChoose: (person: PersonView) => void;
}) {
  const [results, setResults] = useState<{ people: PersonView[]; error?: string }>();
  useEffect(() => {
    const controller = new AbortController();
    const timer = window.setTimeout(async () => {
      const result = await apiGet(
        `/api/people?${new URLSearchParams({ q: query })}`,
        peopleViewSchema,
        controller.signal,
      );
      if (!controller.signal.aborted) {
        setResults(result.ok ? result.value : { people: [], error: result.message });
      }
    }, 150);
    return () => {
      window.clearTimeout(timer);
      controller.abort();
    };
  }, [query]);
  return (
    <div aria-label="Mention suggestions" role="group">
      <span className="sr-only" role="status">
        {results ? `${results.people.length} people found` : "Looking up people"}
      </span>
      {results?.error && <ActionError message={results.error} title="Could not look up people" />}
      {results?.people.length ? (
        <ul className="max-h-40 overflow-auto rounded-md border border-hairline">
          {results.people.map((person) => (
            <li key={person.id}>
              <Button type="button" variant="ghost" size="sm" onClick={() => onChoose(person)}>
                <Untrusted text={person.display_name} />
                {person.email && <Untrusted text={person.email} />}
              </Button>
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}

function useCommentInput(initialBody: string) {
  const [body, setBody] = useState(initialBody);
  const [mention, setMention] = useState<Mention | null>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  const restoreCaret = useRef<number | null>(null);
  const clearMention = () => setMention(null);
  useEffect(() => input.current?.focus(), []);
  useLayoutEffect(() => {
    if (restoreCaret.current === null) return;
    const caret = restoreCaret.current;
    restoreCaret.current = null;
    input.current?.focus();
    input.current?.setSelectionRange(caret, caret);
  }, [body, mention]);

  const choose = (person: PersonView) => {
    if (!mention) return;
    const prefix = `${body.slice(0, mention.start)}@${person.display_name} `;
    restoreCaret.current = prefix.length;
    setBody(prefix + body.slice(mention.end));
    clearMention();
  };

  function update(target: HTMLTextAreaElement) {
    setBody(target.value);
    setMention(mentionAt(target.value, target.selectionStart, target.selectionEnd));
  }

  return { body, mention, input, choose, update, clearMention };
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
  return (
    <div
      className="grid gap-1"
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) field.clearMention();
      }}
    >
      <label htmlFor={id}>{label}</label>
      <textarea
        id={id}
        ref={field.input}
        value={field.body}
        rows={4}
        readOnly={busy}
        placeholder={MENTION_HINT}
        className="w-full rounded-md border border-input bg-background p-2 text-sm"
        aria-invalid={tooLong || undefined}
        aria-describedby={tooLong ? `${id}-limit` : undefined}
        onChange={(event) => field.update(event.currentTarget)}
        onSelect={(event) => {
          if (field.mention) field.update(event.currentTarget);
        }}
        onKeyDown={(event) => {
          if (event.key === "Escape") field.clearMention();
        }}
      />
      {field.mention && !busy && (
        <MentionList
          key={field.mention.query}
          query={field.mention.query}
          onChoose={field.choose}
        />
      )}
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
    <div className="grid gap-1">
      <label className="flex items-center gap-2">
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
          <label htmlFor={id}>Replacement text</label>
          <textarea
            id={id}
            rows={4}
            value={replacement}
            readOnly={busy}
            className="w-full rounded-md border border-input bg-background p-2 text-sm"
            onChange={(event) => update(event.currentTarget.value)}
          />
          <p className="text-muted-foreground">Leave empty to remove the passage.</p>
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
  const field = useCommentInput(initialBody);
  const [replacement, setReplacement] = useState<string>();
  const tooLong = Array.from(field.body).length > COMMENT_BODY_LIMIT;
  const canSubmit = !busy && !tooLong && field.body.trim() !== "";
  return (
    <form
      className="grid gap-2"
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
        <p id={`${id}-limit`} role="status">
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
      <div className="flex flex-wrap gap-1">
        <Button type="submit" size="sm" disabled={!canSubmit}>
          {submitLabel}
        </Button>
        <Button type="button" size="sm" variant="ghost" onClick={onCancel} disabled={busy}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
