import { z } from "@/api/zod";
import { pageKeyOfPath } from "@/plan/api/page-key";
import { screenOfPath } from "@/plan/chat/session-home";

import { decodeFrame, encodeFrame, FrameKind } from "./frames";

const MAX_VIEW_BYTES = 8 * 1024;
const SLOT_BYTES = 2;
const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: true });
const ORIGIN = "https://planner.invalid";

function hasControl(value: string, lastControl: number): boolean {
  for (const char of value) {
    const code = char.charCodeAt(0);
    if (code <= lastControl || code === 0x7f) return true;
  }
  return false;
}

function inAppRoute(value: string): boolean {
  if (
    !value.startsWith("/") ||
    value.startsWith("//") ||
    value.includes("\\") ||
    hasControl(value, 0x20)
  ) {
    return false;
  }
  try {
    const url = new URL(value, ORIGIN);
    const rawPath = value.split(/[?#]/, 1)[0]!;
    if (url.origin !== ORIGIN || url.pathname !== rawPath) return false;
    return rawPath.split("/").every((piece) => {
      const decoded = decodeURIComponent(piece);
      return (
        !decoded.includes("/") &&
        !decoded.includes("\\") &&
        !hasControl(decoded, 0x1f) &&
        decoded !== "." &&
        decoded !== ".."
      );
    });
  } catch {
    return false;
  }
}

const id = z.string().min(1).max(512);
const anchor = z.object({
  // A local text scope (sentence, passage or diff side); null for the main document.
  scope: id.nullable(),
  offset: z.number().int().min(0).max(0x7fff_ffff),
});

const viewSchema = z.object({
  route: z.string().max(4096).refine(inAppRoute),
  mode: z.enum(["concept", "file"]),
  editor: z.boolean(),
  chat: id.nullable(),
  // The first text in the leader's view; null at the top of the page.
  anchor: anchor.nullable(),
  // The last text in the leader's view; null (or absent) where it is not known: the editor, an
  // empty page.
  end: anchor.nullable().default(null),
  // The line the leader points at, or else the end of their selection, while it is in their
  // view; null (or absent) when there is none.
  focus: anchor.nullable().default(null),
  // A full snapshot of open sites. Any site omitted from it is folded.
  open: z.array(z.tuple([id, id.nullable()])).optional(),
});

export type FollowView = z.infer<typeof viewSchema>;
export type FollowAnchor = z.infer<typeof anchor>;

export function routeMode(pathname: string): FollowView["mode"] {
  return pageKeyOfPath(pathname) ? "concept" : "file";
}

export function readView(frame: ArrayBuffer, feature: string) {
  const decoded = decodeFrame(frame);
  if (!decoded || decoded.kind !== FrameKind.View || decoded.channel !== 0) return null;
  const { payload } = decoded;
  if (payload.length <= SLOT_BYTES || payload.length > SLOT_BYTES + MAX_VIEW_BYTES) return null;
  try {
    const result = viewSchema.safeParse(JSON.parse(decoder.decode(payload.subarray(SLOT_BYTES))));
    if (!result.success) return null;
    const view = result.data;
    const url = new URL(view.route, ORIGIN);
    const { pathname, searchParams } = url;
    if (
      screenOfPath(pathname).feature !== feature ||
      routeMode(pathname) !== view.mode ||
      searchParams.has("edit")
    )
      return null;
    if (view.editor && !/^\/(?:files\/|f\/[^/]+\/source\/).+/.test(pathname)) return null;
    const slot = new DataView(payload.buffer, payload.byteOffset, SLOT_BYTES).getUint16(0, true);
    return { slot, view: { ...view, route: viewRoute(url) } };
  } catch {
    return null;
  }
}

export function viewFrame(json: string): Uint8Array | null {
  const payload = encoder.encode(json);
  return payload.length <= MAX_VIEW_BYTES ? encodeFrame(FrameKind.View, 0, payload) : null;
}

type Route = { pathname: string; search: string; hash: string };

/** The editor flag travels separately from the location's ordinary query parameters. */
export function viewRoute({ pathname, search, hash }: Route, editor = false): string {
  const query = new URLSearchParams(search);
  query.delete("edit");
  if (editor) query.set("edit", "1");
  const suffix = query.toString();
  return pathname + (suffix ? "?" + suffix : "") + hash;
}
