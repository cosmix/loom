import { toAddress } from "@/plan/files/address";

export function openDiff(kind: "turn" | "open" | "head", path: string, turn?: string): string {
  const turnQuery = turn === undefined ? "" : `&turn=${encodeURIComponent(turn)}`;
  return `${toAddress(path)}?diff=${kind}${turnQuery}`;
}

export function openHistoryDiff(
  path: string,
  from: string,
  to = "current",
  kind: "head" | "open" = "head",
): string {
  const query = new URLSearchParams({ diff: kind, from, to });
  return `${toAddress(path)}?${query}`;
}
