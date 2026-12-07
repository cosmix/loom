import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import type { getPlanSocket } from "@/plan/api/socket";
import type { Store } from "@/state/store";

import { decodeFrame, FrameKind } from "./frames";
import { overviewOf, type ReadingAnchor } from "./pointer-anchors";
import {
  decodeRelayedPointer,
  type MouseSample,
  type RelayedPointer,
  type PointerSample,
  type SelectionSample,
} from "./pointer-frames";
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
  selection?: SelectionSample;
  /** No mouse position is held, or it is out of date: show the selection alone, with no marker. */
  markerless?: boolean;
};

type Socket = NonNullable<ReturnType<typeof getPlanSocket>>;
type Held = { mouse?: MouseSample; selection?: SelectionSample; epoch?: number };
type Holds = ReadonlyMap<number, Held>;

const HIDE_MS = 30_000;
/**
 * How long a followed person's sample stays hidden after the viewer's layout changed. The
 * sharer's next mouse sample, measured against the new layout, normally arrives within one
 * sample interval plus network delay. If none comes (the mouse is still, or the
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

/**
 * The pointers of the people holding one in `entries`, newest state per sharer. `stale` names
 * the mouse samples to leave out: those measured against a layout that is gone. A selection is
 * anchored to text offsets, not to the sharer's mouse or box, so it outlives its mouse sample,
 * stale or gone with the mouse out of the document; only the marker goes.
 */
export function remotePointers(
  holds: Holds,
  entries: readonly LivePresenceEntry[] | undefined,
  stale?: (person: string, epoch: number) => boolean,
): RemotePointer[] {
  return (entries ?? []).flatMap((entry): RemotePointer[] => {
    const held = entry.person ? holds.get(entry.slot) : undefined;
    if (!held) return [];
    const { person, slot } = entry;
    const { mouse, selection } = held;
    if (mouse && !stale?.(person, held.epoch!)) return [{ person, slot, sample: mouse, selection }];
    if (!selection) return [];
    const sample = { kind: selection.kind, ...selection.start };
    return [{ person, slot, sample, selection, markerless: true }];
  });
}

/**
 * What a relayed record makes `slot` hold, given what it held and the anchor keys the sender
 * registered: `{ held }`, undefined meaning nothing held, or null when the record names an anchor
 * this tab has no key for. A mouse sample takes the next layout epoch on arrival.
 */
function changeOf(
  record: RelayedPointer,
  held: Held,
  keys: ReadonlyMap<number, string> | undefined,
  nextEpoch: () => number,
): { held: Held | undefined } | null {
  if (record.type === "gone") return { held: undefined };
  if (record.type === "left") return { held: { selection: held.selection } };
  if (record.type === "pointer") {
    const key = keys?.get(record.anchor);
    if (!key) return null;
    const mouse = { kind: record.kind, key, offset: record.offset, at: record.at };
    return { held: { ...held, mouse, epoch: nextEpoch() } };
  }
  const { kind, start, end } = record;
  if (start.anchor === end.anchor && start.offset === end.offset) {
    return { held: { ...held, selection: undefined } };
  }
  const [from, to] = [keys?.get(start.anchor), keys?.get(end.anchor)];
  if (!from || !to) return null;
  const selection = {
    kind,
    start: { key: from, offset: start.offset },
    end: { key: to, offset: end.offset },
  };
  return { held: { ...held, selection } };
}

/**
 * The layout floors: a layout change on a page takes the next epoch as that page's floor, and the
 * floor lapses `LAYOUT_SETTLE_MS` later. A mouse sample numbered at or below its page's floor was
 * measured before the change.
 */
function layoutFloors(nextEpoch: () => number, notify: () => void) {
  const floors = new Map<string, number>();
  const settling = new Map<string, ReturnType<typeof setTimeout>>();
  return {
    /** The viewed page's layout changed: hold back samples measured before, until they settle. */
    changed(page: string) {
      floors.set(page, nextEpoch());
      clearTimeout(settling.get(page));
      const settle = () => {
        settling.delete(page);
        floors.delete(page);
        notify();
      };
      settling.set(page, setTimeout(settle, LAYOUT_SETTLE_MS));
      notify();
    },
    floor: (page: string) => floors.get(page) ?? 0,
    reset() {
      settling.forEach(clearTimeout);
      settling.clear();
      floors.clear();
    },
  };
}

/** What each sharer's pointer holds, by feature and slot. */
function createHolds(notify: () => void) {
  const byFeature = new Map<string, Holds>();
  const timers = new Map<string, ReturnType<typeof setTimeout>>();

  /**
   * Hold `held` for `slot`. A still mouse hides after HIDE_MS; a selection stays until the
   * sharer clears it, leaves the page or stops sharing, which the relay and the roster report.
   */
  function set(feature: string, slot: number, held: Held | undefined) {
    const next = new Map(byFeature.get(feature));
    const key = `${feature}\0${slot}`;
    clearTimeout(timers.get(key));
    timers.delete(key);
    if (held && (held.mouse || held.selection)) {
      next.set(slot, held);
      if (held.mouse) {
        const still = () => {
          timers.delete(key);
          set(feature, slot, { selection: byFeature.get(feature)?.get(slot)?.selection });
        };
        timers.set(key, setTimeout(still, HIDE_MS));
      }
    } else {
      next.delete(slot);
    }
    byFeature.set(feature, next);
    notify();
  }

  return {
    set,
    of: (feature: string): Holds => byFeature.get(feature) ?? NONE,
    /** Forget slots that left the roster or stopped sharing; a new tenant must not inherit one. */
    prune(presence: ReadonlyMap<string, readonly LivePresenceEntry[]>) {
      for (const [feature, holds] of byFeature) {
        const entries = presence.get(feature);
        if (!entries) continue;
        for (const slot of holds.keys()) {
          const entry = entries.find((candidate) => candidate.slot === slot);
          if (!entry || entry.sharing === false) set(feature, slot, undefined);
        }
      }
    },
    reset() {
      timers.forEach(clearTimeout);
      timers.clear();
      byFeature.clear();
    },
  };
}

function createRegistry(store: Store, socket: Socket) {
  const listeners = new Set<() => void>();
  const notify = () => listeners.forEach((listener) => listener());
  // Every mouse sample takes the next number on arrival, and so does every layout change; one
  // counter serves every page, so a sample needs no page at arrival.
  let counter = 0;
  const nextEpoch = () => ++counter;
  const layout = layoutFloors(nextEpoch, notify);
  const holds = createHolds(notify);

  function receive(data: ArrayBuffer) {
    const frame = decodeFrame(data);
    if (frame?.kind !== FrameKind.Pointer || frame.channel !== 0) return;
    const record = decodeRelayedPointer(frame.payload);
    const feature = store.get(presenceRouteFeatureAtom);
    if (!record || !feature) return;
    const held = holds.of(feature).get(record.slot) ?? {};
    const keys = store.get(anchorsByFeatureAtom).get(feature);
    const change = changeOf(record, held, keys, nextEpoch);
    if (change) holds.set(feature, record.slot, change.held);
  }

  socket.onBinary(receive);
  store.sub(presenceByFeatureAtom, () => holds.prune(store.get(presenceByFeatureAtom)));
  // The server replays each sharer's last pointer to a tab that rejoins.
  socket.onResync(() => {
    holds.reset();
    layout.reset();
    notify();
  });
  return {
    holds: holds.of,
    layoutChanged: layout.changed,
    /** Samples numbered at or below this on `page` were measured before its layout changed. */
    floor: layout.floor,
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
