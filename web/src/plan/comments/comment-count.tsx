import { MessageSquare } from "lucide-react";

import { plural } from "@/plan/ui/plural";

import { useCommentCount } from "./state";

export function CommentCount({
  feature,
  docPath,
}: {
  feature: string | null | undefined;
  docPath: string;
}) {
  const count = useCommentCount(feature, docPath);
  if (count === null) return null;
  const label = plural(count, "open comment");
  return (
    <span role="status" aria-atomic="true" className={count === 0 ? "sr-only" : undefined}>
      <span className="sr-only">{label}</span>
      {count > 0 && (
        <span
          title={label}
          aria-hidden="true"
          className="inline-flex items-center gap-1 text-xs text-muted-foreground"
        >
          <MessageSquare size={13} />
          {count}
        </span>
      )}
    </span>
  );
}
