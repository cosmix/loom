import { useLayoutEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import type { SummaryPassage } from "@/plan/api/schema-comments";
import { Untrusted } from "@/plan/chat/visible-controls";
import { startThread } from "@/plan/comments/api";
import { CommentComposer } from "@/plan/comments/composer";
import { ThreadQuote } from "@/plan/comments/thread";
import { useThreadAction } from "@/plan/comments/thread-action";
import { ActionError } from "@/plan/ui/action-error";

export type CommentTarget = {
  summary: string;
  id: string;
  sourceSummary: string;
  text: string;
  passages: SummaryPassage[];
};

function PassagePicker({
  passages,
  pick,
}: {
  passages: SummaryPassage[];
  pick: (passages: SummaryPassage[]) => void;
}) {
  return (
    <div role="group" aria-label="Cited passages" className="grid gap-2">
      <p>Choose which passages to comment on.</p>
      {passages.map((passage, index) => (
        <Button
          key={index}
          type="button"
          variant="outline"
          className="h-auto min-w-0 flex-col items-start gap-1 whitespace-normal [overflow-wrap:anywhere]"
          onClick={() => pick([passage])}
        >
          <span className="font-mono text-xs">
            <Untrusted text={passage.doc_path} />
          </span>
          <span className="line-clamp-3 text-left">
            <Untrusted text={passage.quote} />
          </span>
        </Button>
      ))}
      <Button type="button" variant="outline" onClick={() => pick(passages)}>
        All passages
      </Button>
    </div>
  );
}

function PassageComposer({
  choice,
  feature,
  posted,
  close,
  focusOnMount,
}: {
  choice: CommentTarget;
  feature: string;
  posted: () => void;
  close: () => void;
  focusOnMount: boolean;
}) {
  const [picked, setPicked] = useState<SummaryPassage[]>();
  const anchors = choice.passages.length === 1 ? choice.passages : picked;
  const first = anchors?.[0];
  const action = useThreadAction(feature);
  const root = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (picked || focusOnMount)
      root.current?.querySelector<HTMLElement>("textarea, button")?.focus();
  }, [focusOnMount, picked]);
  return (
    <div ref={root} className="grid gap-2">
      <ThreadQuote quote={choice.text} />
      {anchors && first ? (
        <CommentComposer
          label="Comment on sentence"
          submitLabel="Post comment"
          busy={action.busy}
          onCancel={close}
          onSubmit={(body) =>
            void action.run(
              () =>
                startThread({
                  feature,
                  doc_path: first.doc_path,
                  kind: "passage",
                  anchors,
                  summary_id: choice.summary,
                  summary_quote: choice.text,
                  body,
                }),
              "Comment posted",
              posted,
            )
          }
        />
      ) : (
        <PassagePicker passages={choice.passages} pick={setPicked} />
      )}
      {action.error && <ActionError message={action.error} />}
    </div>
  );
}

export function SummaryCommentComposer({
  targets,
  selected,
  feature,
  posted,
  close,
}: {
  targets: CommentTarget[];
  selected: CommentTarget | undefined;
  feature: string;
  posted: () => void;
  close: () => void;
}) {
  const [chosen, setChosen] = useState<CommentTarget>();
  const choice = chosen ?? selected ?? (targets.length === 1 ? targets[0] : undefined);
  if (targets.length === 0 && !choice) return <p role="status">No cited passages</p>;
  if (choice) {
    return (
      <PassageComposer
        choice={choice}
        feature={feature}
        posted={posted}
        close={close}
        focusOnMount={chosen !== undefined}
      />
    );
  }
  return (
    <div role="group" aria-label="Summary sentences" className="grid gap-2">
      <p>Choose a sentence to comment on.</p>
      {targets.map((target) => (
        <Button
          type="button"
          variant="outline"
          key={`${target.summary}|${target.id}`}
          className="h-auto justify-start whitespace-normal text-left [overflow-wrap:anywhere]"
          onClick={() => setChosen(target)}
        >
          <Untrusted text={target.text} />
        </Button>
      ))}
    </div>
  );
}
