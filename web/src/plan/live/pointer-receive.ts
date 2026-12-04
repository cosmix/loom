import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import type { getPlanSocket } from "@/plan/api/socket";
import { youAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

import { decodeFrame, FrameKind } from "./frames";
import { overviewOf, type ReadingAnchor } from "./pointer-anchors";
import { AnchorKind, decodeRelayedPointer, type PointerSample } from "./pointer-frames";
import { anchorsByFeatureAtom, presenceByFeatureAtom } from "./presence-atoms";

export type RemotePointer = {
  person: string;
  slot: number;
  sample: PointerSample;
  faded: boolean;
};

type Socket = NonNullable<ReturnType<typeof getPlanSocket>>;
type TimedPointer = RemotePointer & { cancel: () => void };
const FADE_MS = 3_000;
const HIDE_MS = 30_000;
const MODE_KIND = {
  document: AnchorKind.Document,
  concept: AnchorKind.Concept,
  diff: AnchorKind.Diff,
};

export function onPage(entry: LivePresenceEntry, view: ReadingAnchor, you?: string): boolean {
  if (!entry.person || entry.person === you || entry.sharing === false || entry.claude)
    return false;
  const { location } = entry;
  if (overviewOf(view)) return location.kind === "page" && location.label === "Product overview";
  return (
    location.kind === "document" &&
    location.path === view.path &&
    (location.summary === true) === (view.mode === "concept")
  );
}

function changed(a: PointerSample | undefined, b: PointerSample): boolean {
  return (
    !a ||
    a.kind !== b.kind ||
    a.key !== b.key ||
    a.offset !== b.offset ||
    a.selectionEnd !== b.selectionEnd
  );
}

function trackPerson(
  pointers: Map<string, TimedPointer>,
  publish: () => void,
  pointer: RemotePointer,
): void {
  const { person } = pointer;
  const previous = pointers.get(person);
  if (previous?.slot === pointer.slot && !changed(previous.sample, pointer.sample)) return;
  previous?.cancel();
  const tracked = {
    ...pointer,
    cancel: () => {
      clearTimeout(fade);
      clearTimeout(hide);
    },
  };
  const fade = setTimeout(() => {
    tracked.faded = true;
    publish();
  }, FADE_MS);
  const hide = setTimeout(() => {
    pointers.delete(person);
    publish();
  }, HIDE_MS);
  pointers.set(person, tracked);
  publish();
}

export function receivePointers(
  store: Store,
  socket: Socket,
  feature: string,
  readView: () => ReadingAnchor,
  receive: (pointers: RemotePointer[]) => void,
): () => void {
  const pointers = new Map<string, TimedPointer>();
  const entries = () => store.get(presenceByFeatureAtom).get(feature) ?? [];
  const allowed = (entry: LivePresenceEntry) =>
    onPage(entry, readView(), store.get(youAtom)?.person?.id);
  const publish = () => receive([...pointers.values()]);
  const offBinary = socket.onBinary((data) => {
    const frame = decodeFrame(data);
    if (frame?.kind !== FrameKind.Pointer || frame.channel !== 0) return;
    const record = decodeRelayedPointer(frame.payload);
    if (!record || record.kind !== MODE_KIND[readView().mode]) return;
    const entry = entries().find(({ slot }) => slot === record.slot);
    const key = store.get(anchorsByFeatureAtom).get(feature)?.get(record.anchor);
    if (!key || !entry || !allowed(entry)) return;
    trackPerson(pointers, publish, {
      person: entry.person,
      slot: record.slot,
      sample: { kind: record.kind, key, offset: record.offset, selectionEnd: record.selectionEnd },
      faded: false,
    });
  });
  const offList = store.sub(presenceByFeatureAtom, () => {
    const active = new Map(
      entries()
        .filter(allowed)
        .map((entry) => [entry.person, entry.slot]),
    );
    for (const [person, pointer] of pointers) {
      if (active.get(person) === pointer.slot) continue;
      pointer.cancel();
      pointers.delete(person);
    }
    publish();
  });
  const clear = () => {
    pointers.forEach((pointer) => pointer.cancel());
    pointers.clear();
  };
  const offResync = socket.onResync(() => {
    clear();
    publish();
  });
  return () => {
    offBinary();
    offList();
    offResync();
    clear();
  };
}
