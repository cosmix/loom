import { useAtomValue } from "jotai/react";
import { Check, X } from "lucide-react";
import { useMemo, useRef, useState, type RefObject } from "react";

import { Button } from "@/components/ui/button";
import type {
  AcceptSuggestionResult,
  SuggestionView,
  ThreadView,
} from "@/plan/api/schema-comments";
import { Untrusted } from "@/plan/chat/visible-controls";
import { wordMarks } from "@/plan/diff/word-diff";
import { repoRel } from "@/plan/files/address";
import { openDocAtom, treeAtom } from "@/plan/files/atoms";
import { treeDocs } from "@/plan/files/tree-docs";
import { Markdown } from "@/plan/markdown";
import { returnFocusTo } from "@/plan/review/focus-return";
import { ActionError } from "@/plan/ui/action-error";

import { acceptSuggestion, rejectSuggestion } from "./api";
import { SuggestionDialog, type SuggestionConfirmation } from "./suggestion-dialog";
import type { useThreadAction } from "./thread-action";

import "@/plan/diff/diff.css";

const noPaths: ReadonlySet<string> = new Set();
const noAnchors = () => null;
const stay = () => {};

function SuggestionDiff({ before, after, path }: { before: string; after: string; path: string }) {
  const words = useMemo(() => wordMarks(before, after), [before, after]);
  return (
    <div role="group" aria-label="Suggested edit" className="diff-view gap-1">
      {(["before", "after"] as const).map((side) => {
        const source = side === "before" ? before : after;
        return (
          <div key={side} className="diff-side" data-diff-side={side}>
            <span className="sr-only">{side === "before" ? "Replace:" : "With:"}</span>
            <span className="diff-side__mark" aria-hidden="true">
              {side === "before" ? "−" : "+"}
            </span>
            {source === "" ? (
              <span className="text-muted-foreground">Empty passage</span>
            ) : (
              <Markdown
                source={source}
                path={path}
                sections={[]}
                docPaths={noPaths}
                anchorsOf={noAnchors}
                onNavigate={stay}
                headingIds={false}
                wordMarks={words?.[side]}
              />
            )}
          </div>
        );
      })}
    </div>
  );
}

function useLocked(path: string) {
  const doc = useAtomValue(openDocAtom)?.doc;
  const tree = useAtomValue(treeAtom);
  const treeLock = useMemo(
    () =>
      tree !== null &&
      treeDocs(tree).some(
        ({ locked, path: candidate }) =>
          locked && candidate !== null && repoRel(candidate) === path,
      ),
    [path, tree],
  );
  return treeLock || (doc?.lock != null && repoRel(doc.path) === path);
}

function acceptConfirmation(
  result: AcceptSuggestionResult,
  against: string,
  previouslySeen: string | undefined,
): SuggestionConfirmation | undefined {
  if (result.outcome === "confirm_changed" && result.now !== undefined) {
    return {
      kind: "changed",
      seen: result.now,
      // oxlint-disable-next-line unicorn/no-thenable -- wire field name
      then: result.then ?? against,
    };
  }
  if (result.outcome === "confirm_invalid") {
    return {
      kind: "invalid",
      seen: result.now ?? previouslySeen ?? against,
      errors: result.errors ?? [],
    };
  }
}

const outcomes = {
  applied: "Suggestion accepted",
  removed: "The passage was removed",
  answered: "This suggestion has already been answered",
};

function useAccept(suggestion: SuggestionView) {
  const [confirmation, setConfirmation] = useState<SuggestionConfirmation>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [outcome, setOutcome] = useState<keyof typeof outcomes>();
  const pending = useRef(false);
  const statusRef = useRef<HTMLParagraphElement>(null);
  const cancel = () => {
    setConfirmation(undefined);
    setError(undefined);
  };
  async function submit(confirm?: SuggestionConfirmation) {
    if (pending.current) return;
    pending.current = true;
    setBusy(true);
    setError(undefined);
    try {
      const result = await acceptSuggestion({
        id: suggestion.id,
        seen: confirm?.seen,
        confirm: confirm?.kind,
      });
      if (!result.ok) {
        setError(result.message);
        return;
      }
      const next = acceptConfirmation(result.value, suggestion.against_text, confirm?.seen);
      const { outcome } = result.value;
      if (next) setConfirmation(next);
      else if (outcome === "confirm_changed" || outcome === "confirm_invalid")
        setError("Invalid server response");
      else {
        setOutcome(outcome);
        setConfirmation(undefined);
      }
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }
  return { confirmation, busy, error, outcome, statusRef, cancel, submit };
}

function SuggestionAnswer({ suggestion }: { suggestion: SuggestionView }) {
  const { state, answered_by: person, answered_at: at } = suggestion;
  if (state !== "accepted" && state !== "rejected") return null;
  return (
    <p className="text-muted-foreground">
      {state === "accepted" ? "Accepted" : "Rejected"}
      {person && (
        <>
          {" "}
          by <Untrusted text={person.display_name} />
        </>
      )}
      {at && (
        <>
          {" "}
          · <time dateTime={at}>{new Date(at).toLocaleString()}</time>
        </>
      )}
    </p>
  );
}

/** Accept (when this person may apply it here) and Reject. */
function SuggestionDecision({
  suggestion,
  action,
  mayAccept,
  busy,
  trigger,
  accept,
}: {
  suggestion: SuggestionView;
  action: ReturnType<typeof useThreadAction>;
  mayAccept: boolean;
  busy: boolean;
  trigger: RefObject<HTMLButtonElement | null>;
  accept: () => void;
}) {
  return (
    <div className="comment-suggestion__actions">
      {mayAccept && (
        <Button
          ref={trigger}
          type="button"
          size="sm"
          variant="outline"
          disabled={busy}
          onClick={accept}
        >
          <Check aria-hidden="true" />
          Accept
        </Button>
      )}
      <Button
        type="button"
        size="sm"
        variant="ghost"
        disabled={busy}
        onClick={() =>
          void action.run(() => rejectSuggestion(suggestion.id), "Suggestion rejected")
        }
      >
        <X aria-hidden="true" />
        Reject
      </Button>
    </div>
  );
}

/** What became of an accept, announced where focus can land after the dialog closes. */
function AcceptStatus({
  suggestion,
  accept,
}: {
  suggestion: SuggestionView;
  accept: ReturnType<typeof useAccept>;
}) {
  return (
    <>
      <p
        role="status"
        tabIndex={-1}
        ref={accept.statusRef}
        className="text-muted-foreground empty:sr-only"
      >
        {accept.outcome
          ? outcomes[accept.outcome]
          : suggestion.state === "accepting"
            ? "Applying suggestion…"
            : ""}
      </p>
      {accept.error && !accept.confirmation && <ActionError message={accept.error} />}
    </>
  );
}

type SuggestionProps = {
  suggestion: SuggestionView;
  thread: ThreadView;
  canDecide: boolean;
  action: ReturnType<typeof useThreadAction>;
  passageText?: string;
};

export function CommentSuggestion({
  suggestion,
  thread,
  canDecide,
  action,
  passageText,
}: SuggestionProps) {
  const accept = useAccept(suggestion);
  const trigger = useRef<HTMLButtonElement>(null);
  const locked = useLocked(thread.doc_path);
  const pending =
    suggestion.state === "pending" && accept.outcome !== "applied" && accept.outcome !== "answered";
  const mayAccept =
    canDecide &&
    pending &&
    !locked &&
    thread.placement === "anchored" &&
    accept.outcome !== "removed";
  const busy = action.busy || accept.busy;
  const before = pending ? (passageText ?? suggestion.against_text) : suggestion.against_text;
  const restoreFocus = () => returnFocusTo(trigger.current ?? accept.statusRef.current);
  return (
    <div className="comment-suggestion">
      <SuggestionDiff before={before} after={suggestion.replacement} path={thread.doc_path} />
      <SuggestionAnswer suggestion={suggestion} />
      <AcceptStatus suggestion={suggestion} accept={accept} />
      {canDecide && pending && (
        <SuggestionDecision
          suggestion={suggestion}
          action={action}
          mayAccept={mayAccept}
          busy={busy}
          trigger={trigger}
          accept={() => void accept.submit()}
        />
      )}
      {mayAccept && accept.confirmation && (
        <SuggestionDialog
          confirmation={accept.confirmation}
          replacement={suggestion.replacement}
          error={accept.error}
          busy={busy}
          close={accept.cancel}
          restoreFocus={restoreFocus}
          confirm={() => void accept.submit(accept.confirmation)}
        />
      )}
    </div>
  );
}
