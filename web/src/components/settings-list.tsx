import { XIcon } from "lucide-react";
import type { ClipboardEvent, ReactElement } from "react";
import { useLayoutEffect, useRef, useState } from "react";

import type { ControlProps } from "@/components/settings-control";

/// The entries of a `list` value: one comma-separated string on the wire.
/// Blanks and repeats are dropped.
export function listEntries(text: string): string[] {
  const parts = text.split(/[,\r\n]+/).map((part) => part.trim());
  return [...new Set(parts.filter(Boolean))];
}

/// The text in the add field. `typed` is false for text the control put
/// there itself after a refused write, which leaving the field must not resend.
interface Draft {
  text: string;
  typed: boolean;
}

const EMPTY: Draft = { text: "", typed: false };

/// The add field's draft. A refused write puts the text it was given back into
/// the field as typed, ahead of anything typed since: splitting it would lose
/// parts of a glob holding a comma. `submitted` holds those unsettled texts.
function useDraft(entries: string[], refusal: ControlProps["refusal"]) {
  const [draft, setDraft] = useState<Draft>(EMPTY);
  const [submitted, setSubmitted] = useState<string[]>([]);
  const [seen, setSeen] = useState<ControlProps["refusal"]>(undefined);
  if (refusal !== seen) {
    setSeen(refusal);
    // A text whose entries are all saved went through in an earlier write.
    const refused = refusal
      ? submitted.filter((text) => listEntries(text).some((e) => !entries.includes(e)))
      : [];
    if (refused.length > 0) {
      // An input holds no line breaks, so a pasted text's become commas.
      const text = [...refused, draft.text].filter(Boolean).join(", ");
      setDraft({ text: text.replace(/[\r\n]+/g, ", "), typed: false });
    }
  }
  return { draft, setDraft, setSubmitted };
}

/// The text a paste would leave in the field, or null when it holds no
/// separator. An input strips newlines itself, so the clipboard is read here.
function pastedList(event: ClipboardEvent<HTMLInputElement>): string | null {
  const pasted = event.clipboardData.getData("text");
  if (!/[,\r\n]/.test(pasted)) return null;
  const field = event.currentTarget;
  const before = field.value.slice(0, field.selectionStart ?? field.value.length);
  const after = field.value.slice(field.selectionEnd ?? field.value.length);
  return `${before}${pasted}${after}`;
}

/// Entry editing: what is shown is the in-flight list while a write is
/// pending, so a second edit builds on the first.
function useListEditing({ value, pending, refusal, onCommit }: ControlProps) {
  const entries = listEntries(String(value));
  const { draft, setDraft, setSubmitted } = useDraft(entries, refusal);
  const root = useRef<HTMLDivElement>(null);
  const removedAt = useRef<number | null>(null);

  // After a removal: the entry that moved up, else the one above, else the field.
  // A layout effect: a passive one left over from an earlier commit is flushed
  // before the next render, and would run against the list being removed from.
  useLayoutEffect(() => {
    const index = removedAt.current;
    if (index === null) return;
    removedAt.current = null;
    const buttons = root.current?.querySelectorAll("button") ?? [];
    const next = buttons[index] ?? buttons[index - 1] ?? root.current?.querySelector("input");
    next?.focus();
  });

  const add = (text: string) => {
    setDraft(EMPTY);
    const merged = listEntries([...entries, text].join(","));
    if (merged.length === entries.length) return;
    setSubmitted((earlier) => (pending ? [...earlier, text] : [text]));
    onCommit(merged.join(", "));
  };
  const remove = (index: number) => {
    removedAt.current = index;
    if (!pending) setSubmitted([]);
    const kept = entries.filter((_, i) => i !== index);
    onCommit(kept.length > 0 ? kept.join(", ") : null);
  };

  return { entries, draft, setDraft, root, add, remove };
}

type Editing = ReturnType<typeof useListEditing>;

function Entries({
  editing,
  label,
  emptyText,
}: {
  editing: Editing;
  label: string;
  emptyText: string;
}): ReactElement {
  if (editing.entries.length === 0) return <p className="settings-list-empty">{emptyText}</p>;
  return (
    <ul className="settings-list-items" aria-label={label}>
      {editing.entries.map((entry, index) => (
        <li key={entry}>
          <span>{entry}</span>
          <button
            type="button"
            className="settings-clear"
            aria-label={`remove ${entry} from ${label}`}
            // Keeps a draft in the add field from committing under the click.
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => editing.remove(index)}
          >
            <XIcon aria-hidden="true" className="size-3" />
          </button>
        </li>
      ))}
    </ul>
  );
}

function AddField({ editing, control }: { editing: Editing; control: ControlProps }) {
  const { draft, setDraft, add, root } = editing;
  return (
    <input
      id={control.id}
      type="text"
      autoComplete="off"
      spellCheck={false}
      placeholder="add a glob"
      className="settings-ctl settings-list-add"
      value={draft.text}
      data-draft={draft.text !== "" || undefined}
      aria-label={`add to ${control.label}`}
      aria-busy={control.pending || undefined}
      aria-invalid={control.invalid || undefined}
      aria-describedby={control.describedBy}
      onChange={(event) => setDraft({ text: event.target.value, typed: true })}
      onPaste={(event) => {
        const text = pastedList(event);
        if (text === null) return;
        event.preventDefault();
        add(text);
      }}
      onBlur={(event) => {
        if (draft.typed && !root.current?.contains(event.relatedTarget)) add(draft.text);
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter" && !event.nativeEvent.isComposing) {
          event.preventDefault();
          add(draft.text);
        } else if (event.key === "Escape") {
          setDraft(EMPTY);
        }
      }}
    />
  );
}

/// The control for a `list` key: each entry removable on its own, and a field
/// that adds one, or several from a pasted list.
export function ListField(props: ControlProps): ReactElement {
  const editing = useListEditing(props);
  return (
    <div className="settings-list" ref={editing.root}>
      <Entries editing={editing} label={props.label} emptyText={props.emptyText ?? "empty"} />
      <AddField editing={editing} control={props} />
    </div>
  );
}
