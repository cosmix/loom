import type { InboxItemView } from "@/plan/api/schema-inbox";
import { featureSourceHref } from "@/plan/feature/source-href";

export function itemHref({ feature, place }: InboxItemView): string {
  const overview = feature ? `/f/${encodeURIComponent(feature)}` : "/";
  // The feature index redirects to its current landing page and drops the search parameters.
  const roomPage = feature ? `${overview}/vision` : overview;
  switch (place.kind) {
    case "thread":
      return `${featureSourceHref(feature || null, place.doc_path)}?${new URLSearchParams({ thread: place.thread })}`;
    case "review_panel":
      return `${featureSourceHref(feature || null, place.doc_path)}?reviews=1`;
    case "chat":
      return `${roomPage}?${new URLSearchParams({ room: place.chat, message: place.message })}`;
    case "room":
      return `${roomPage}?${new URLSearchParams({ room: place.chat, prompt: place.request })}`;
    case "people":
      return "/?people=1";
    case "feature":
      return overview;
  }
}
