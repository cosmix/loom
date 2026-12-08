import { apiPost, type ApiResult } from "@/plan/api/client";
import { saveResultSchema, type SaveResult } from "@/plan/api/schema-files";
import type { Importance } from "@/plan/api/schema-trace";
import { docsRoot } from "@/plan/files/docs-root";

// The ledger changes the Findings page posts: a drop (with an optional reason), a reopen, a move to
// a group and an edit of a group. Every request carries the ledger hash read with the trace on
// screen, so a ledger edited since then is refused as a conflict instead of being overwritten.

/** A status the reader sets. `detail` is the drop's reason and may be empty. */
export type StatusChange = { kind: "open" } | { kind: "dropped"; detail: string };

/** Where moved findings go: an existing group, or a new one with its title. */
export type MoveTarget = { group: string } | { group: "new"; title: string };

/** The fields of a group a reader changes. */
export interface GroupChange {
  title?: string;
  summary?: string;
  importance?: Importance;
}

/** The ledger's repository path. */
export function ledgerPath(feature: string): string {
  return `${docsRoot()}/plans/${feature}/findings.md`;
}

/**
 * The most findings one request takes, and the most a group holds. It matches the server's limit
 * (`loom/src/plan_server/trace/status_many_route.rs`); change both together.
 */
export const BULK_MAX = 200;

/** Why `count` findings are too many for one request; null when they fit. */
export function overLimit(count: number): string | null {
  return count > BULK_MAX ? `Select at most ${BULK_MAX} findings` : null;
}

/**
 * What blocks an action over `count` findings: the limit, drawn by the caller at `overId`, ahead of
 * the page's own `reason`, drawn at `pageId`.
 */
export function scopeGate(count: number, reason: string | null, pageId: string, overId: string) {
  const over = overLimit(count);
  return over === null ? { reason, reasonId: pageId } : { reason: over, reasonId: overId };
}

/** The longest drop reason the route takes. */
export const REASON_MAX = 200;

/**
 * A drop reason as the route takes it: one line (line breaks and tabs become spaces, as the server
 * does), other control characters removed, trimmed and at most `REASON_MAX` characters. Empty is a
 * drop without a reason.
 */
export function dropReason(input: string): string {
  const reason = input
    .replace(/[\n\r\t]/g, " ")
    .replace(/\p{Cc}/gu, "")
    .trim();
  return [...reason].slice(0, REASON_MAX).join("").trim();
}

/** What a failed or refused change tells the reader; null when the ledger was written. */
export function failureOf(result: ApiResult<SaveResult>): string | null {
  if (!result.ok) return result.message;
  if (result.value.result === "saved") return null;
  return result.value.result === "conflict"
    ? "The findings file changed while you were reading it. The page has reloaded; try again."
    : "The findings file did not accept the change.";
}

function post(path: string, body: unknown): Promise<ApiResult<SaveResult>> {
  return apiPost(path, body, saveResultSchema, {
    contentType: "json",
    resultStatuses: [409, 422],
  });
}

/** Rewrites one finding's status. */
export function setFindingStatus(
  feature: string,
  id: string,
  hash: string,
  status: StatusChange,
): Promise<ApiResult<SaveResult>> {
  return post("/api/findings/status", { feature, id, hash, status });
}

/**
 * Rewrites the status of every finding in `ids` in one save, so the ledger hash holds for all of
 * them. The route refuses an unknown or repeated id without writing anything.
 */
export function setFindingsStatus(
  feature: string,
  ids: readonly string[],
  hash: string,
  status: StatusChange,
): Promise<ApiResult<SaveResult>> {
  return post("/api/findings/status-many", { feature, ids, hash, status });
}

/** Moves findings into a group. */
export function moveFindings(
  feature: string,
  ids: readonly string[],
  hash: string,
  to: MoveTarget,
): Promise<ApiResult<SaveResult>> {
  return post("/api/findings/move", { feature, ids, hash, ...to });
}

/** Changes a group's title, summary or importance. */
export function editGroup(
  feature: string,
  id: string,
  hash: string,
  change: GroupChange,
): Promise<ApiResult<SaveResult>> {
  return post("/api/findings/group", { feature, id, hash, ...change });
}
