import { MessageSquare } from "lucide-react";

import { Dialog, DialogTrigger } from "@/components/ui/dialog";
import { HEADING_BUTTON } from "@/plan/ui/doc-heading";

import { CommentSheetContent } from "./comment-sheet";
import { CommentsPanel } from "./document-comments";
import { useFeatureComments, useLoadComments } from "./state";
import { useCommentAccess } from "./thread";

function FeatureThreadList({ feature }: { feature: string }) {
  const comments = useFeatureComments(feature);
  const { canComment } = useCommentAccess(feature);
  return <CommentsPanel {...comments} canComment={canComment} />;
}

export function FeatureComments({ feature }: { feature: string }) {
  const hosted = useLoadComments(feature || null);
  if (!hosted) return null;
  return (
    <Dialog key={feature}>
      <DialogTrigger asChild>
        <button type="button" {...HEADING_BUTTON}>
          <MessageSquare aria-hidden="true" />
          Comments
        </button>
      </DialogTrigger>
      <CommentSheetContent
        description={
          <>
            Every document in <span className="comments-sheet__feature">{feature}</span>
          </>
        }
      >
        <FeatureThreadList feature={feature} />
      </CommentSheetContent>
    </Dialog>
  );
}
