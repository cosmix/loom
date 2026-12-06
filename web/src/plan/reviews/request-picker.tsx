import { ClipboardCheck } from "lucide-react";
import { useEffect, useState } from "react";

import { Dialog, DialogContent, DialogTitle, DialogTrigger } from "@/components/ui/dialog";
import { Untrusted } from "@/plan/chat/visible-controls";
import { PersonAvatar } from "@/plan/members/level-row";
import { HEADING_BUTTON } from "@/plan/ui/doc-heading";
import { ActionError } from "@/plan/ui/action-error";
import { LoadState } from "@/plan/ui/load-state";

import { fetchReviewCandidates } from "./api";
import {
  QUIET_BUTTON,
  REVIEW_NOTE_LIMIT,
  useReviewAction,
  type ReviewDocument,
} from "./review-action";

import "./request-picker.css";

function useCandidates(feature: string, query: string) {
  const [attempt, setAttempt] = useState(0);
  const [loaded, setLoaded] = useState<{
    query: string;
    attempt: number;
    result: Awaited<ReturnType<typeof fetchReviewCandidates>>;
  }>();
  useEffect(() => {
    const controller = new AbortController();
    void fetchReviewCandidates(feature, query, controller.signal).then((result) => {
      if (!controller.signal.aborted) setLoaded({ query, attempt, result });
    });
    return () => controller.abort();
  }, [feature, query, attempt]);
  return {
    result: loaded?.query === query && loaded.attempt === attempt ? loaded.result : undefined,
    retry: () => setAttempt((n) => n + 1),
  };
}

function CandidateList({
  feature,
  query,
  selected,
  toggle,
}: {
  feature: string;
  query: string;
  selected: ReadonlyMap<string, string>;
  toggle: (id: string, name: string) => void;
}) {
  const { result, retry } = useCandidates(feature, query);
  if (!result) return <LoadState state="loading" size="compact" title="Loading reviewers" />;
  if (!result.ok) {
    return (
      <LoadState
        state="error"
        size="compact"
        title="Could not load reviewers"
        message={result.message}
      >
        <button {...QUIET_BUTTON} onClick={retry}>
          Retry
        </button>
      </LoadState>
    );
  }
  if (!result.value.candidates.length) {
    return (
      <p role="status" className="plan-empty">
        {query ? "No matching people. " : "Nobody to ask yet. "}
        People appear here once they have opened this planner.
      </p>
    );
  }
  return (
    <ul className="review-candidates" aria-label="Review candidates">
      {result.value.candidates.map(({ person, role }) => (
        <li key={person.id}>
          <label className="review-candidate" data-disabled={role === "viewer" || undefined}>
            <input
              type="checkbox"
              checked={role !== "viewer" && selected.has(person.id)}
              disabled={role === "viewer"}
              onChange={() => toggle(person.id, person.display_name)}
            />
            <PersonAvatar person={person} />
            <span className="review-candidate__name">
              <Untrusted text={person.display_name} />
              {" · "}
              <span className="review-candidate__role">{role}</span>
            </span>
          </label>
        </li>
      ))}
    </ul>
  );
}

function SelectedReviewers({
  selected,
  toggle,
}: {
  selected: ReadonlyMap<string, string>;
  toggle: (id: string, name: string) => void;
}) {
  if (!selected.size) return null;
  return (
    <ul className="flex flex-wrap gap-1" aria-label="Selected reviewers">
      {[...selected].map(([id, name]) => (
        <li key={id}>
          <button {...QUIET_BUTTON} onClick={() => toggle(id, name)}>
            Remove <Untrusted text={name} />
          </button>
        </li>
      ))}
    </ul>
  );
}

function PickerForm({ doc, onSaved }: { doc: ReviewDocument; onSaved: () => void }) {
  const [query, setQuery] = useState("");
  const [note, setNote] = useState("");
  const [selected, setSelected] = useState(new Map<string, string>());
  const { busy, error, run } = useReviewAction(doc);
  const value = note.trim();
  const tooLong = Array.from(value).length > REVIEW_NOTE_LIMIT;
  function toggle(id: string, name: string) {
    setSelected((current) => {
      const next = new Map(current);
      if (next.has(id)) next.delete(id);
      else next.set(id, name);
      return next;
    });
  }
  return (
    <form
      className="space-y-3"
      onSubmit={(event) => {
        event.preventDefault();
        if (!selected.size || tooLong) return;
        void run({
          kind: "request",
          reviewers: [...selected.keys()],
          note: value || undefined,
        }).then((ok) => {
          if (ok) onSaved();
        });
      }}
    >
      <label className="grid gap-1">
        Search reviewers
        <input
          type="search"
          className="rounded border border-hairline bg-background p-2"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      </label>
      <CandidateList
        feature={doc.feature}
        query={query.trim()}
        selected={selected}
        toggle={toggle}
      />
      <SelectedReviewers selected={selected} toggle={toggle} />
      <label className="grid gap-1">
        Note (optional)
        <textarea
          className="rounded border border-hairline bg-background p-2"
          value={note}
          aria-invalid={tooLong || undefined}
          onChange={(event) => setNote(event.target.value)}
        />
      </label>
      {tooLong && <ActionError message="Use at most 1,000 characters." />}
      {!tooLong && error && <ActionError message={error} />}
      <button
        className="plan-button"
        type="submit"
        disabled={tooLong || selected.size === 0}
        aria-disabled={busy}
      >
        {busy ? "Sending request…" : "Send review request"}
      </button>
    </form>
  );
}

/**
 * The request picker's dialog and its trigger. `heading` draws the trigger as a toolbar button with
 * its glyph (the document heading's always-visible entry); the Reviews dialog keeps the quiet one.
 */
export function RequestPicker({
  doc,
  onSaved,
  heading = false,
}: {
  doc: ReviewDocument;
  onSaved: () => void;
  heading?: boolean;
}) {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        {heading ? (
          <button type="button" {...HEADING_BUTTON}>
            <ClipboardCheck aria-hidden="true" />
            Request review
          </button>
        ) : (
          <button {...QUIET_BUTTON}>Request review</button>
        )}
      </DialogTrigger>
      <DialogContent
        data-loom-plan
        aria-describedby={undefined}
        className="max-h-[85dvh] overflow-y-auto sm:max-w-xl"
      >
        <DialogTitle>Request review</DialogTitle>
        <PickerForm
          doc={doc}
          onSaved={() => {
            setOpen(false);
            onSaved();
          }}
        />
      </DialogContent>
    </Dialog>
  );
}
