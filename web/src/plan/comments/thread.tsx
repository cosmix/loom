import { useAtomValue } from "jotai/react";
import {
  Check,
  CircleCheck,
  CircleSlash,
  FilePen,
  Reply,
  RotateCcw,
  type LucideIcon,
} from "lucide-react";
import { useRef, type ReactNode } from "react";

import type { ThreadView } from "@/plan/api/schema-comments";
import { Untrusted } from "@/plan/chat/visible-controls";
import { PresenceAvatar } from "@/plan/live/presence-bar";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { ActionError } from "@/plan/ui/action-error";
import { HEADING_BUTTON } from "@/plan/ui/doc-heading";

import { reopenThread, replyToThread, resolveThread } from "./api";
import { CommentEntry, CommentTime } from "./comment-entry";
import { CommentComposer } from "./composer";
import { useComposerOpen, usePanelResolved } from "./panel-state";
import { otherQuotes } from "./thread-groups";
import { useThreadAction } from "./thread-action";
import { ThreadToChat } from "./thread-to-chat";

import "./comment-thread.css";

export function useCommentAccess(feature: string) {
  const info = useAtomValue(serverInfoAtom);
  const you = useAtomValue(youAtom) ?? info?.you;
  const role = useAtomValue(roleForFeatureAtom)(feature || null);
  const hosted = info?.hosted != null;
  return {
    hosted,
    viewer: you?.person?.id,
    person: you?.person ?? undefined,
    canComment: hosted && (role === "commenter" || canEditRole(role)),
    canModerate: hosted && canEditRole(role),
  };
}

/** A passage quoted from a document, in the reading face. */
export function ThreadQuote({ quote, small = false }: { quote: string; small?: boolean }) {
  return (
    <blockquote className="comments-quote" data-size={small ? "small" : undefined}>
      <Untrusted text={quote} />
    </blockquote>
  );
}

const PLACEMENT_WORDS: Partial<Record<ThreadView["placement"], string>> = {
  passage_removed: "Passage removed",
  document_removed: "Document removed",
};

/** Where the thread's passage went, and the quotes its group's heading does not show. */
function ThreadFacts({
  thread,
  quote,
  path,
}: {
  thread: ThreadView;
  quote: string | null | undefined;
  path?: string;
}) {
  const placement = PLACEMENT_WORDS[thread.placement];
  const grouped = quote !== undefined;
  const quotes = otherQuotes(thread, quote ?? null, path);
  return (
    <>
      {placement && <ThreadFact icon={CircleSlash}>{placement}</ThreadFact>}
      {thread.kind === "change_request" && <ThreadFact icon={FilePen}>Change requested</ThreadFact>}
      {quotes.length > 0 && (
        <div className="comments-thread__quotes">
          {grouped && <p className="comments-thread__label">Also about</p>}
          {quotes.map((other, index) => (
            <ThreadQuote key={index} quote={other} small={grouped} />
          ))}
        </div>
      )}
    </>
  );
}

function ThreadFact({ icon: Icon, children }: { icon: LucideIcon; children: ReactNode }) {
  return (
    <p className="comments-thread__fact">
      <Icon aria-hidden="true" />
      <span>{children}</span>
    </p>
  );
}

function ResolvedStatus({ thread }: { thread: ThreadView }) {
  if (thread.state !== "resolved") return null;
  return (
    <ThreadFact icon={CircleCheck}>
      Resolved
      {thread.resolved_by && (
        <>
          {" "}
          by <Untrusted text={thread.resolved_by.display_name} />
        </>
      )}
      {thread.resolved_at && (
        <>
          {", "}
          <CommentTime at={thread.resolved_at} />
        </>
      )}
    </ThreadFact>
  );
}

type Action = ReturnType<typeof useThreadAction>;

function ResolveButton({ thread, action }: { thread: ThreadView; action: Action }) {
  const open = thread.state === "open";
  const Icon = open ? Check : RotateCcw;
  // In a panel the thread may leave the list (the Open filter), taking its own status along:
  // the panel announces and moves focus instead.
  const resolved = usePanelResolved();
  const message = open ? "Thread resolved" : "Thread reopened";
  const toggle = () =>
    void action.run(
      () => (open ? resolveThread : reopenThread)(thread.id),
      resolved ? "" : message,
      () => resolved?.(thread.id, message),
    );
  return (
    <button type="button" {...HEADING_BUTTON} disabled={action.busy} onClick={toggle}>
      <Icon aria-hidden="true" />
      {open ? "Resolve" : "Reopen"}
    </button>
  );
}

type ControlsProps = {
  thread: ThreadView;
  docPath?: string;
  action: Action;
  canReply: boolean;
  canResolve: boolean;
  viewer: ReturnType<typeof useCommentAccess>["person"];
};

/** The reply being written, set in the thread as its next comment under the writer's avatar. */
function ReplyDraft({
  thread,
  action,
  viewer,
  close,
}: Pick<ControlsProps, "thread" | "action" | "viewer"> & { close: () => void }) {
  const postReply = (body: string, replacement?: string) =>
    void action.run(
      () =>
        replyToThread({
          thread: thread.id,
          body,
          suggestion: replacement === undefined ? undefined : { replacement },
        }),
      "Reply posted",
      close,
    );
  return (
    <div className="comment" data-composer="">
      <span className="comment__avatar">
        {viewer && (
          <PresenceAvatar
            feature={thread.feature}
            personId={viewer.id}
            name={viewer.display_name}
            avatar={viewer.avatar}
            size={20}
          />
        )}
      </span>
      <div className="comment__body">
        <CommentComposer
          label="Reply"
          submitLabel="Post reply"
          busy={action.busy}
          onCancel={close}
          onSubmit={postReply}
          suggest={thread.placement === "anchored" && thread.anchors.length === 1}
        />
      </div>
    </div>
  );
}

function ThreadControls({ thread, docPath, action, canReply, canResolve, viewer }: ControlsProps) {
  const [replying, setReplying] = useComposerOpen(`reply:${thread.id}`);
  const reply = useRef<HTMLButtonElement>(null);
  const close = () => {
    setReplying(false);
    requestAnimationFrame(() => reply.current?.focus());
  };
  return (
    <>
      {replying && canReply && (
        <ReplyDraft thread={thread} action={action} viewer={viewer} close={close} />
      )}
      <div className="comments-thread__actions">
        {canReply && !replying && (
          <button
            ref={reply}
            type="button"
            {...HEADING_BUTTON}
            disabled={action.busy}
            onClick={() => setReplying(true)}
          >
            <Reply aria-hidden="true" />
            Reply
          </button>
        )}
        {canResolve && <ResolveButton thread={thread} action={action} />}
        <ThreadToChat thread={thread} docPath={docPath} />
      </div>
    </>
  );
}

type CommentThreadProps = {
  thread: ThreadView;
  docPath?: string;
  passageText?: string;
  /** The quote the thread's group shows above it, not repeated inside; undefined outside a group. */
  quote?: string | null;
};

export function CommentThread({ thread, docPath, passageText, quote }: CommentThreadProps) {
  const access = useCommentAccess(thread.feature);
  const action = useThreadAction(thread.feature, thread.id);
  if (!access.hosted) return null;
  const viewer = access.viewer;
  const canResolve = access.canModerate || (access.canComment && viewer === thread.created_by.id);
  return (
    <article
      aria-label="Comment thread"
      tabIndex={-1}
      className="comments-thread"
      data-thread-id={thread.id}
      data-state={thread.state}
    >
      <ThreadFacts thread={thread} quote={quote} path={docPath} />
      <ResolvedStatus thread={thread} />
      <ol className="comments-thread__comments">
        {thread.comments.map((comment) => (
          <CommentEntry
            key={comment.id}
            comment={comment}
            thread={thread}
            action={action}
            canDecide={access.canModerate}
            passageText={passageText}
            own={access.canComment && viewer === comment.author.id}
          />
        ))}
      </ol>
      <ThreadControls
        thread={thread}
        docPath={docPath}
        action={action}
        canReply={access.canComment}
        canResolve={canResolve}
        viewer={access.person}
      />
      {action.error && <ActionError message={action.error} />}
      <span className="sr-only" role="status">
        {action.status}
      </span>
    </article>
  );
}
