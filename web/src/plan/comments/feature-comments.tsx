import { MessageSquare } from "lucide-react";

import { Dialog, DialogContent, DialogTitle, DialogTrigger } from "@/components/ui/dialog";
import { HEADING_BUTTON } from "@/plan/ui/doc-heading";

import { CommentsPanel } from "./document-comments";
import { useFeatureComments, useLoadComments } from "./state";

function FeatureThreadList({ feature }: { feature: string }) {
  const comments = useFeatureComments(feature);
  return <CommentsPanel {...comments} />;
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
      <DialogContent
        data-loom-plan
        aria-describedby={undefined}
        className="max-h-[85dvh] overflow-y-auto sm:max-w-xl"
      >
        <DialogTitle>Feature comments</DialogTitle>
        <FeatureThreadList feature={feature} />
      </DialogContent>
    </Dialog>
  );
}
