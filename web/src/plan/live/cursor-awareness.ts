import * as Y from "yjs";

import { type Colour, colourSchema } from "@/plan/api/schema-live-presence";

import type { LiveDocHandle } from "./provider";

/** The awareness user the server stamps on each peer; `colour` is the colour behind `color`. */
type User = { id: string; name: string; color: string; colorLight: string; colour?: Colour };
type Selection = { anchor: Y.RelativePosition; head: Y.RelativePosition };

export type RemoteCursor = {
  client: number;
  user: User;
  anchor: number;
  head: number;
  activeAt: number;
};

function selectionAt(state: Record<string, unknown> | undefined): Selection | undefined {
  const cursor = state?.cursor as Partial<Selection> | undefined;
  if (!cursor?.anchor || !cursor.head) return undefined;
  return { anchor: cursor.anchor, head: cursor.head };
}

function userAt(state: Record<string, unknown> | undefined): User | undefined {
  const user = state?.user as (Partial<Omit<User, "colour">> & { colour?: unknown }) | undefined;
  if (
    !user ||
    typeof user.id !== "string" ||
    !user.id ||
    typeof user.name !== "string" ||
    typeof user.color !== "string" ||
    typeof user.colorLight !== "string"
  )
    return undefined;
  const { id, name, color, colorLight } = user;
  const colour = colourSchema.safeParse(user.colour);
  return { id, name, color, colorLight, ...(colour.success ? { colour: colour.data } : {}) };
}

function sameSelection(a: Selection | undefined, b: Selection): boolean {
  return (
    !!a &&
    Y.compareRelativePositions(a.anchor, b.anchor) &&
    Y.compareRelativePositions(a.head, b.head)
  );
}

export function publishSelection(
  handle: LiveDocHandle,
  selection: { anchor: number; head: number } | null,
) {
  const state = handle.awareness.getLocalState();
  if (!state) return;
  if (!selection) {
    if (state.cursor != null) handle.awareness.setLocalStateField("cursor", null);
    return;
  }
  const cursor = {
    anchor: Y.createRelativePositionFromTypeIndex(handle.ytext, selection.anchor),
    head: Y.createRelativePositionFromTypeIndex(handle.ytext, selection.head),
  };
  if (!sameSelection(selectionAt(state), cursor))
    handle.awareness.setLocalStateField("cursor", cursor);
}

type Activity = { selection: Selection; at: number };

function absoluteCursor(
  handle: LiveDocHandle,
  client: number,
  activity: Activity,
): RemoteCursor | null {
  const { selection, at } = activity;
  const { awareness, ydoc, ytext } = handle;
  const user = userAt(awareness.getStates().get(client));
  if (!user) return null;
  const anchor = Y.createAbsolutePositionFromRelativePosition(selection.anchor, ydoc);
  const head = Y.createAbsolutePositionFromRelativePosition(selection.head, ydoc);
  return anchor?.type === ytext && head?.type === ytext
    ? { client, user, anchor: anchor.index, head: head.index, activeAt: at }
    : null;
}

export function observeCursors(handle: LiveDocHandle, refresh: () => void) {
  const clients = new Map<number, Activity>();
  const { awareness, ytext } = handle;
  function updateClients(ids: number[]) {
    let remoteChanged = false;
    for (const client of ids) {
      if (client === awareness.clientID) continue;
      const selection = selectionAt(awareness.getStates().get(client));
      remoteChanged = true;
      if (!selection) clients.delete(client);
      else if (!sameSelection(clients.get(client)?.selection, selection)) {
        clients.set(client, { selection, at: Date.now() });
      }
    }
    if (remoteChanged) refresh();
  }
  function onAwareness({
    added,
    updated,
    removed,
  }: {
    added: number[];
    updated: number[];
    removed: number[];
  }) {
    updateClients([...added, ...updated, ...removed]);
  }
  function onText(_event: Y.YTextEvent, transaction: Y.Transaction) {
    // Inserts carry the author's Yjs client id even when the relative cursor did not change.
    for (const [client, activity] of clients) {
      if (
        transaction.afterState.get(client) !== transaction.beforeState.get(client) &&
        transaction.afterState.has(client)
      )
        activity.at = Date.now();
    }
    refresh();
  }

  updateClients([...awareness.getStates().keys()]);
  awareness.on("change", onAwareness);
  ytext.observe(onText);
  return {
    read: () =>
      [...clients].flatMap(([client, activity]) => {
        const cursor = absoluteCursor(handle, client, activity);
        return cursor ? [cursor] : [];
      }),
    close() {
      awareness.off("change", onAwareness);
      ytext.unobserve(onText);
    },
  };
}
