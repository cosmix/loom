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
  /** The layout epoch the mouse sample arrived in; `undefined` when no mouse sample is held. */
  epoch?: number;
};

type Socket = NonNullable<ReturnType<typeof getPlanSocket>>;
type Held = { mouse?: MouseSample; selection?: PointerSample; epoch?: number };
type Holds = ReadonlyMap<number, Held>;

const HIDE_MS = 30_000;
/**
 * How long a sample measured against an older layout stays hidden after the viewer's layout
 * changed. The sharer's next mouse sample, measured against the new layout, normally arrives
 * within one sample interval plus network delay. If none comes (the mouse is still, or the
 * sample went out before the layout changed), the held sample is shown again so a pointer is
 * never hidden for good.
 */
export const LAYOUT_SETTLE_MS = 600;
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

/**
 * The pointers of the people holding one in `entries`, newest state per sharer. `stale` names
 * the pointers to leave out: those whose mouse sample was measured against a layout that is gone.
 */
export function remotePointers(
  holds: Holds,
  entries: readonly LivePresenceEntry[] | undefined,
  stale?: (person: string, epoch: number) => boolean,
): RemotePointer[] {
  return (entries ?? []).flatMap((entry) => {
    const held = entry.person ? holds.get(entry.slot) : undefined;
    const sample = held && markerOf(held);
    if (!held || !sample) return [];
    // A caret from a selection alone does not depend on the sharer's box, so it is never stale.
    if (held.mouse && stale?.(entry.person, held.epoch!)) return [];
    return [
      {
        person: entry.person,
        slot: entry.slot,
        sample,
        selection: held.selection,
        epoch: held.mouse ? held.epoch : undefined,
      },
    ];
  });
}

function createRegistry(store: Store, socket: Socket) {
  const byFeature = new Map<string, Holds>();
  const timers = new Map<string, ReturnType<typeof setTimeout>>();
  const listeners = new Set<() => void>();
  const notify = () => listeners.forEach((listener) => listener());
  // Layout epochs: every mouse sample takes the next number on arrival, and a layout change on a
  // page takes the next one as that page's floor. A sample numbered at or below the floor was
  // measured before the change. One counter serves every page, so a sample needs no page at
  // arrival.
  let counter = 0;
  const floors = new Map<string, number>();
  const settling = new Map<string, ReturnType<typeof setTimeout>>();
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
      return set(feature, record.slot, { ...held, mouse, epoch: ++counter });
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

  /** The viewed page's layout changed: hold back samples measured before, until they settle. */
  function layoutChanged(page: string) {
    floors.set(page, ++counter);
    clearTimeout(settling.get(page));
    settling.set(
      page,
      setTimeout(() => {
        settling.delete(page);
        floors.delete(page);
        notify();
      }, LAYOUT_SETTLE_MS),
    );
    notify();
  }

  socket.onBinary(receive);
  store.sub(presenceByFeatureAtom, prune);
  // The server replays each sharer's last pointer to a tab that rejoins.
  socket.onResync(() => {
    timers.forEach(clearTimeout);
    timers.clear();
    settling.forEach(clearTimeout);
    settling.clear();
    floors.clear();
    byFeature.clear();
    notify();
  });
  return {
    holds: (feature: string): Holds => byFeature.get(feature) ?? NONE,
    layoutChanged,
    /** Samples numbered at or below this on `page` were measured before its layout changed. */
    floor: (page: string) => floors.get(page) ?? 0,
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
