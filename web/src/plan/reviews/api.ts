import { apiGet, apiPost } from "@/plan/api/client";
import { reviewCandidatesSchema, reviewPanelViewSchema } from "@/plan/api/schema-reviews";

export function fetchReviewPanel(feature: string, path: string, signal?: AbortSignal) {
  const query = new URLSearchParams({ feature, doc: path });
  return apiGet(`/api/reviews?${query}`, reviewPanelViewSchema, signal);
}

export function fetchReviewCandidates(feature: string, q: string, signal: AbortSignal) {
  const query = new URLSearchParams({ feature, q });
  return apiGet(`/api/reviews/candidates?${query}`, reviewCandidatesSchema, signal);
}

export type ReviewAnswer =
  | { verdict: "approve"; version: string; note?: string }
  | { verdict: "changes"; body: string };

export type ReviewAction =
  | { kind: "request"; reviewers: string[]; note?: string }
  | { kind: "withdraw"; reviewer: string }
  | ({ kind: "answer"; client_id: string } & ReviewAnswer);

export function postReviewAction(path: string, { kind, ...body }: ReviewAction) {
  return apiPost(`/api/reviews/${kind}`, { doc_path: path, ...body }, reviewPanelViewSchema, {
    contentType: "json",
  });
}
