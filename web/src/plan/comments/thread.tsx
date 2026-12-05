import { useAtomValue } from "jotai/react";
import { useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import type { CommentView, ThreadView } from "@/plan/api/schema-comments";
import { AssistantProse } from "@/plan/chat/items";
import { Untrusted } from "@/plan/chat/visible-controls";
import { repoRel } from "@/plan/files/address";
import { PresenceAvatar } from "@/plan/live/presence-bar";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { ActionError } from "@/plan/ui/action-error";

import { deleteComment, editComment, reopenThread, replyToThread, resolveThread } from "./api";
import { CommentComposer } from "./composer";
import { CommentSuggestion } from "./suggestion";
import { useThreadAction } from "./thread-action";
import { ThreadToChat } from "./thread-to-chat";

export function useCommentAccess(feature: string) {
  const info = useAtomValue(serverInfoAtom);
  const you = useAtomValue(youAtom) ?? info?.you;
  const role = useAtomValue(roleForFeatureAtom)(feature || null);
  const hosted = info?.hosted != null;
  return {
    hosted,
    viewer: you?.person?.id,
    canComment: hosted && (role === "commenter" || canEditRole(role)),
    canModerate: hosted && canEditRole(role),
  };
}

function CommentTime({ at }: { at: string }) {
  const date = new Date(at);
  return (
    <time dateTime={at}>
      {Number.isNaN(date.valueOf()) ? "Unknown time" : date.toLocaleString()}
    </time>
  );
}

function CommentByline({ comment, feature }: { comment: CommentView; feature: string }) {
  const { author } = comment;
  return (
    <header className="flex flex-wrap items-center gap-x-2 gap-y-1">
      <PresenceAvatar
        feature={feature}
        personId={author.id}
        name={author.display_name}
        avatar={author.avatar}
        size={20}
      />
      <strong>
        <Untrusted text={author.display_name} />
      </strong>
      <span className="text-xs text-muted-foreground">
        <CommentTime at={comment.created_at} />
      </span>
      {comment.edited_at && (
        <span className="text-xs text-muted-foreground">
          edited <CommentTime at={comment.edited_at} />
        </span>
      )}
    </header>
  );
}

function CommentEntry({
  comment,
  thread,
  own,
  action,
  canDecide,
  passageText,
}: {
  comment: CommentView;
  thread: ThreadView;
  own: boolean;
  action: ReturnType<typeof useThreadAction>;
  canDecide: boolean;
  passageText?: string;
}) {
  const [editing, setEditing] = useState(false);
  const edit = useRef<HTMLButtonElement>(null);
  const close = () => {
    setEditing(false);
    requestAnimationFrame(() => edit.current?.focus());
  };
  return (
    <li className="grid gap-1 border-b border-hairline pb-2">
      <CommentByline comment={comment} feature={thread.feature} />
      {comment.deleted ? (
        <p className="text-muted-foreground">Comment deleted</p>
      ) : (
        <AssistantProse markdown={comment.body} />
      )}
      {!comment.deleted && comment.suggestion && (
        <CommentSuggestion
          key={comment.suggestion.id}
          suggestion={comment.suggestion}
          thread={thread}
          action={action}
          canDecide={canDecide}
          passageText={passageText}
        />
      )}
      {own && !comment.deleted && (
        <div className="flex flex-wrap gap-1">
          <Button
            ref={edit}
            type="button"
            size="sm"
            variant="ghost"
            disabled={action.busy}
            aria-expanded={editing}
            onClick={() => setEditing(!editing)}
          >
            Edit
          </Button>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            disabled={action.busy}
            onClick={() => void action.run(() => deleteComment(comment.id), "Comment deleted")}
          >
            Delete
          </Button>
        </div>
      )}
      {editing && own && !comment.deleted && (
        <CommentComposer
          label="Edit comment"
          submitLabel="Save"
          initialBody={comment.body}
          busy={action.busy}
          onCancel={close}
          onSubmit={(body) =>
            void action.run(
              () => editComment({ comment: comment.id, body }),
              "Comment edited",
              close,
            )
          }
        />
      )}
    </li>
  );
}

function ThreadQuotes({ thread, docPath }: { thread: ThreadView; docPath?: string }) {
  const local = docPath
    ? thread.anchors.filter((anchor) => anchor.doc_path === repoRel(docPath))
    : [];
  const anchors = local.length > 0 ? local : thread.anchors;
  return (
    <>
      {thread.placement === "passage_removed" && <p>Passage removed</p>}
      {thread.placement === "document_removed" && <p>Document removed</p>}
      {thread.kind === "change_request" && <p>Change requested</p>}
      {thread.summary_quote && <ThreadQuote quote={thread.summary_quote} />}
      {anchors.map((anchor, index) => (
        <ThreadQuote key={index} quote={anchor.quote} />
      ))}
    </>
  );
}

export function ThreadQuote({ quote }: { quote: string }) {
  return (
    <blockquote className="border-l-2 border-hairline pl-2 whitespace-pre-wrap [overflow-wrap:anywhere]">
      <Untrusted text={quote} />
    </blockquote>
  );
}

type ThreadControlsProps = {
  thread: ThreadView;
  docPath?: string;
  action: ReturnType<typeof useThreadAction>;
  canReply: boolean;
  canResolve: boolean;
};

function ResolveButton({ thread, action }: Pick<ThreadControlsProps, "thread" | "action">) {
  const open = thread.state === "open";
  const toggle = () =>
    void action.run(
      () => (open ? resolveThread : reopenThread)(thread.id),
      open ? "Thread resolved" : "Thread reopened",
    );
  return (
    <Button type="button" size="sm" variant="outline" disabled={action.busy} onClick={toggle}>
      {open ? "Resolve" : "Reopen"}
    </Button>
  );
}

function submitReply(
  thread: string,
  action: ThreadControlsProps["action"],
  close: () => void,
  body: string,
  replacement?: string,
) {
  return action.run(
    () =>
      replyToThread({
        thread,
        body,
        suggestion: replacement === undefined ? undefined : { replacement },
      }),
    "Reply posted",
    close,
  );
}

function ThreadControls({ thread, docPath, action, canReply, canResolve }: ThreadControlsProps) {
  const [replying, setReplying] = useState(false);
  const reply = useRef<HTMLButtonElement>(null);
  const close = () => {
    setReplying(false);
    requestAnimationFrame(() => reply.current?.focus());
  };
  const suggest = thread.placement === "anchored" && thread.anchors.length === 1;
  const postReply = (body: string, replacement?: string) =>
    void submitReply(thread.id, action, close, body, replacement);
  return (
    <>
      <div className="flex flex-wrap gap-1">
        {canReply && (
          <Button
            ref={reply}
            type="button"
            size="sm"
            variant="outline"
            aria-expanded={replying}
            disabled={action.busy}
            onClick={() => setReplying(!replying)}
          >
            Reply
          </Button>
        )}
        {canResolve && <ResolveButton thread={thread} action={action} />}
        <ThreadToChat thread={thread} docPath={docPath} />
      </div>
      {replying && canReply && (
        <CommentComposer
          label="Reply"
          submitLabel="Post reply"
          busy={action.busy}
          onCancel={close}
          onSubmit={postReply}
          suggest={suggest}
        />
      )}
    </>
  );
}

function ResolvedStatus({ thread }: { thread: ThreadView }) {
  if (thread.state !== "resolved") return null;
  return (
    <p className="text-muted-foreground">
      Resolved
      {thread.resolved_by && (
        <>
          {" "}
          by <Untrusted text={thread.resolved_by.display_name} />
        </>
      )}
      {thread.resolved_at && (
        <>
          {" "}
          · <CommentTime at={thread.resolved_at} />
        </>
      )}
    </p>
  );
}

type CommentThreadProps = {
  thread: ThreadView;
  docPath?: string;
  passageText?: string;
};

export function CommentThread({ thread, docPath, passageText }: CommentThreadProps) {
  const access = useCommentAccess(thread.feature);
  const action = useThreadAction(thread.feature, thread.id);
  if (!access.hosted) return null;
  const canResolve =
    access.canModerate || (access.canComment && access.viewer === thread.created_by.id);
  return (
    <article
      aria-label="Comment thread"
      className="grid min-w-0 gap-2 text-sm [overflow-wrap:anywhere]"
    >
      <ThreadQuotes thread={thread} docPath={docPath} />
      <ResolvedStatus thread={thread} />
      <ol className="grid gap-2">
        {thread.comments.map((comment) => (
          <CommentEntry
            key={comment.id}
            comment={comment}
            thread={thread}
            action={action}
            canDecide={access.canModerate}
            passageText={passageText}
            own={access.canComment && access.viewer === comment.author.id}
          />
        ))}
      </ol>
      <ThreadControls
        thread={thread}
        docPath={docPath}
        action={action}
        canReply={access.canComment}
        canResolve={canResolve}
      />
      {action.error && <ActionError message={action.error} />}
      <span className="sr-only" role="status">
        {action.status}
      </span>
    </article>
  );
}
