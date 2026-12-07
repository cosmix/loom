import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import type { getPlanSocket } from "@/plan/api/socket";
import type { Store } from "@/state/store";

import { decodeFrame, FrameKind } from "./frames";
import { overviewOf, type ReadingAnchor } from "./pointer-anchors";
import { decodeRelayedPointer, type MouseSample, type PointerSample } from "./pointer-frames";
import {
  anchorsByFeatureAtom,
  presenceByFeatureAtom,
  presenceRouteFeatureAtom,
} from "./presence-atoms";

/** What a sharer's pointer shows: the mouse marker, and a selection when one is held. */
export type RemotePointer = {
  person: string;
  slot: number;
  sample: PointerSample;
  selection?: PointerSample;
};

type Socket = NonNullable<ReturnType<typeof getPlanSocket>>;
type Held = { mouse?: MouseSample; selection?: PointerSample };
type Holds = ReadonlyMap<number, Held>;

const HIDE_MS = 30_000;
const NONE: Holds = new Map();

/**
 * Whether `entry` is on the page `view` shows. A chat panel open beside the document is not part
 * of the page, so the location's `chat` never counts, like the server's `same_page`.
 */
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

/** A selection with no mouse position still needs a marker: the end the sharer is moving. */
function markerOf({ mouse, selection }: Held): PointerSample | undefined {
  if (mouse) return mouse;
  if (!selection) return undefined;
  return { kind: selection.kind, key: selection.key, offset: selection.selectionEnd! };
}

/** The pointers of the people holding one in `entries`, newest state per sharer. */
export function remotePointers(
  holds: Holds,
  entries: readonly LivePresenceEntry[] | undefined,
): RemotePointer[] {
  return (entries ?? []).flatMap((entry) => {
    const held = entry.person ? holds.get(entry.slot) : undefined;
    const sample = held && markerOf(held);
    return held && sample
      ? [{ person: entry.person, slot: entry.slot, sample, selection: held.selection }]
      : [];
  });
}

function createRegistry(store: Store, socket: Socket) {
  const byFeature = new Map<string, Holds>();
  const timers = new Map<string, ReturnType<typeof setTimeout>>();
  const listeners = new Set<() => void>();
  const notify = () => listeners.forEach((listener) => listener());
  const timerKey = (feature: string, slot: number) => `${feature}\0${slot}`;

  function set(feature: string, slot: number, held: Held | undefined) {
    const next = new Map(byFeature.get(feature));
    const key = timerKey(feature, slot);
    clearTimeout(timers.get(key));
    timers.delete(key);
    if (held && (held.mouse || held.selection)) {
      next.set(slot, held);
      timers.set(
        key,
        setTimeout(() => {
          timers.delete(key);
          set(feature, slot, undefined);
        }, HIDE_MS),
      );
    } else {
      next.delete(slot);
    }
    byFeature.set(feature, next);
    notify();
  }

  function receive(data: ArrayBuffer) {
    const frame = decodeFrame(data);
    if (frame?.kind !== FrameKind.Pointer || frame.channel !== 0) return;
    const record = decodeRelayedPointer(frame.payload);
    const feature = store.get(presenceRouteFeatureAtom);
    if (!record || !feature) return;
    const held = byFeature.get(feature)?.get(record.slot) ?? {};
    if (record.type === "gone") return set(feature, record.slot, undefined);
    const key = store.get(anchorsByFeatureAtom).get(feature)?.get(record.anchor);
    if (!key) return;
    if (record.type === "pointer") {
      const mouse = { kind: record.kind, key, offset: record.offset, at: record.at };
      return set(feature, record.slot, { ...held, mouse });
    }
    // Equal ends clear the selection.
    const selection =
      record.start === record.end
        ? undefined
        : { kind: record.kind, key, offset: record.start, selectionEnd: record.end };
    set(feature, record.slot, { ...held, selection });
  }

  /** Forget slots that left the roster or stopped sharing; a new tenant must not inherit one. */
  function prune() {
    const presence = store.get(presenceByFeatureAtom);
    for (const [feature, holds] of byFeature) {
      const entries = presence.get(feature);
      if (!entries) continue;
      for (const slot of holds.keys()) {
        const entry = entries.find((candidate) => candidate.slot === slot);
        if (!entry || entry.sharing === false) set(feature, slot, undefined);
      }
    }
  }

  socket.onBinary(receive);
  store.sub(presenceByFeatureAtom, prune);
  // The server replays each sharer's last pointer to a tab that rejoins.
  socket.onResync(() => {
    timers.forEach(clearTimeout);
    timers.clear();
    byFeature.clear();
    notify();
  });
  return {
    holds: (feature: string): Holds => byFeature.get(feature) ?? NONE,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
  };
}

type Registry = ReturnType<typeof createRegistry>;
const registries = new WeakMap<Socket, Registry>();

/**
 * The tab's received pointers, kept outside any component so a remounted or late-mounted overlay
 * shows what already arrived, including the replay the server sends on joining a page. It lives
 * as long as the socket; call it as soon as the socket exists to miss no frame.
 */
export function pointerRegistry(store: Store, socket: Socket): Registry {
  let registry = registries.get(socket);
  if (!registry) {
    registry = createRegistry(store, socket);
    registries.set(socket, registry);
  }
  return registry;
}
