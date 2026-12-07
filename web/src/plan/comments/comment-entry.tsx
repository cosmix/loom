import { Pencil, Trash2 } from "lucide-react";
import { useRef, type ReactNode, type RefObject } from "react";

import { useNow } from "@/components/hooks/use-now";
import { Button } from "@/components/ui/button";
import type { CommentView, ThreadView } from "@/plan/api/schema-comments";
import { AssistantProse } from "@/plan/chat/items";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { relativeTime } from "@/plan/files/heading-parts";
import { PresenceAvatar } from "@/plan/live/presence-bar";

import { deleteComment, editComment } from "./api";
import { CommentComposer } from "./composer";
import { useComposerOpen } from "./panel-state";
import { CommentSuggestion } from "./suggestion";
import type { useThreadAction } from "./thread-action";

/** A time as its age ("2 h ago"), the full local date and time on hover. */
export function CommentTime({ at }: { at: string }) {
  const now = useNow(60_000);
  const date = new Date(at);
  if (Number.isNaN(date.valueOf())) return <time dateTime={at}>Unknown time</time>;
  return (
    <time dateTime={at} title={date.toLocaleString()}>
      {relativeTime(at, now)}
    </time>
  );
}

function OwnActions({
  author,
  editing,
  edit,
  busy,
  toggle,
  remove,
}: {
  author: string;
  editing: boolean;
  edit: RefObject<HTMLButtonElement | null>;
  busy: boolean;
  toggle: () => void;
  remove: () => void;
}) {
  return (
    <span className="comment__own">
      <Button
        ref={edit}
        type="button"
        size="icon-xs"
        variant="ghost"
        aria-label={`Edit comment by ${author}`}
        title="Edit"
        disabled={busy}
        aria-expanded={editing}
        onClick={toggle}
      >
        <Pencil aria-hidden="true" />
      </Button>
      <Button
        type="button"
        size="icon-xs"
        variant="ghost"
        aria-label={`Delete comment by ${author}`}
        title="Delete"
        disabled={busy}
        onClick={remove}
      >
        <Trash2 aria-hidden="true" />
      </Button>
    </span>
  );
}

/** The name, the age, and the author's own actions at the row's end. */
function CommentHead({ comment, children }: { comment: CommentView; children?: ReactNode }) {
  return (
    <header className="comment__head">
      <span className="comment__name">
        <Untrusted text={comment.author.display_name} />
      </span>
      <span className="comment__time">
        <CommentTime at={comment.created_at} />
        {comment.edited_at && (
          <>
            {", edited "}
            <CommentTime at={comment.edited_at} />
          </>
        )}
      </span>
      {children}
    </header>
  );
}

type EntryProps = {
  comment: CommentView;
  thread: ThreadView;
  own: boolean;
  action: ReturnType<typeof useThreadAction>;
  canDecide: boolean;
  passageText?: string;
};

/** The comment's words, or the field editing them; then the edit it suggests. */
function CommentWords({
  comment,
  thread,
  action,
  canDecide,
  passageText,
  editing,
  close,
}: Omit<EntryProps, "own"> & { editing: boolean; close: () => void }) {
  const save = (body: string) =>
    void action.run(() => editComment({ comment: comment.id, body }), "Comment edited", close);
  return (
    <div className="comment__body">
      {comment.deleted ? (
        <p className="comment__deleted">Comment deleted</p>
      ) : editing ? (
        <CommentComposer
          label="Edit comment"
          submitLabel="Save"
          initialBody={comment.body}
          busy={action.busy}
          onCancel={close}
          onSubmit={save}
        />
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
    </div>
  );
}

export function CommentEntry({ own, ...props }: EntryProps) {
  const { comment, thread, action } = props;
  const [editing, setEditing] = useComposerOpen(`edit:${comment.id}`);
  const edit = useRef<HTMLButtonElement>(null);
  const close = () => {
    setEditing(false);
    requestAnimationFrame(() => edit.current?.focus());
  };
  const mine = own && !comment.deleted;
  return (
    <li className="comment">
      <span className="comment__avatar">
        <PresenceAvatar
          feature={thread.feature}
          personId={comment.author.id}
          name={comment.author.display_name}
          avatar={comment.author.avatar}
          size={20}
        />
      </span>
      <CommentHead comment={comment}>
        {mine && (
          <OwnActions
            author={visibleControls(comment.author.display_name)}
            editing={editing}
            edit={edit}
            busy={action.busy}
            toggle={() => setEditing(!editing)}
            remove={() => void action.run(() => deleteComment(comment.id), "Comment deleted")}
          />
        )}
      </CommentHead>
      <CommentWords {...props} editing={editing && mine} close={close} />
    </li>
  );
}
