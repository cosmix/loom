import { useAtomValue, useStore } from "jotai/react";
import {
  useCallback,
  useContext,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";

import { useMediaQuery } from "@/lib/use-media-query";
import type { DocView } from "@/plan/api/schema-files";
import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { getPlanSocket } from "@/plan/api/socket";
import { ColumnContext } from "@/plan/concept/column-context";
import { openRunsAtom } from "@/plan/concept/view-state";
import { featureOfDocPath } from "@/plan/feature/source-href";
import { docRel } from "@/plan/files/address";
import { planSourceTail } from "@/plan/files/plan/source-offset";
import { planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

import { targetFor, type ReadingAnchor, type ReadingMode } from "./pointer-anchors";
import { cursorTarget, useCursorPointers, type CursorPointer } from "./pointer-cursors";
import { PointerDisplay } from "./pointer-display";
import { presenceName } from "./person-place";
import { trackPointer } from "./pointer-input";
import {
  layoutPointer,
  selectionBoxes,
  visibleBounds,
  watchPointerLayout,
  type PointerLayout,
} from "./pointer-layout";
import { onPage, pointerRegistry, remotePointers, type RemotePointer } from "./pointer-receive";
import { selectionTarget } from "./pointer-selection";
import { senderFor } from "./pointer-sender";
import {
  followTargetAtom,
  personColour,
  personInk,
  presenceByFeatureAtom,
  presenceRouteFeatureAtom,
  shareMyPointerAtom,
  showOthersPointersAtom,
} from "./presence-atoms";

import "./pointers.css";

type Socket = NonNullable<ReturnType<typeof getPlanSocket>>;

type Props = {
  root: RefObject<HTMLElement | null>;
  mode: ReadingMode;
  path: string | null;
  feature?: string | null;
  document?: DocView;
  diffAfter?: string | null;
};

function useSharing(socket: Socket, feature: string, root: Props["root"], view: ReadingAnchor) {
  const store = useStore();
  const share = useAtomValue(shareMyPointerAtom);
  const readView = useEffectEvent(() => view);
  useEffect(() => {
    const element = root.current;
    if (!share || !element) return;
    const sender = senderFor(store, socket);
    const owner = Symbol();
    const untrack = trackPointer(
      element,
      () => readView(),
      (sample) => sender.offer(owner, feature, sample),
      {
        selection: (sample) => sender.offerSelection(owner, feature, sample),
        left: () => sender.left(owner, feature),
        gone: () => sender.gone(owner, feature),
      },
    );
    const offFeature = store.sub(presenceRouteFeatureAtom, () => {
      sender.clear(owner);
      sender.resync();
    });
    return () => {
      offFeature();
      untrack();
      sender.clear(owner);
    };
  }, [store, socket, feature, root, share]);
}

/** Which runs a page shows open, as a string that is equal when the set is. */
const openSet = (store: Store, page: string) =>
  store
    .get(openRunsAtom(page))
    .map((run) => `${run.parent ?? ""}|${run.sentenceId}`)
    .sort()
    .join("\n");

/**
 * A run opening or folding moves the text under a still mouse, so a mouse sample sent before
 * names text the sharer no longer points at. Tell the registry when the open set of `page`
 * changes, whoever changed it.
 */
function useLayoutChanges(registry: ReturnType<typeof pointerRegistry>, page: string | null) {
  const store = useStore();
  useEffect(() => {
    if (!page) return;
    let before = openSet(store, page);
    return store.sub(openRunsAtom(page), () => {
      const now = openSet(store, page);
      if (now === before) return;
      before = now;
      registry.layoutChanged(page);
    });
  }, [store, registry, page]);
}

function useOthers(socket: Socket, feature: string, page: string | null) {
  const store = useStore();
  const registry = pointerRegistry(store, socket);
  useLayoutChanges(registry, page);
  const holds = useSyncExternalStore(registry.subscribe, () => registry.holds(feature));
  const floor = useSyncExternalStore(registry.subscribe, () => (page ? registry.floor(page) : 0));
  const entries = useAtomValue(presenceByFeatureAtom).get(feature);
  const followed = useAtomValue(followTargetAtom);
  // Only the person being followed has the viewer's runs: they open and fold here as they do for
  // them, so the text under their still mouse changes here too, and the held sample would ride
  // with the old text until their next sample. Anyone else's runs are their own; the viewer's
  // own click moves the text under the marker as it moves under any marker, and the marker
  // stays on that text, so hiding it would only make it flicker.
  const stale = useCallback(
    (person: string, epoch: number) => person === followed && epoch <= floor,
    [followed, floor],
  );
  return useMemo(() => remotePointers(holds, entries, stale), [holds, entries, stale]);
}

type OverlayPointer = RemotePointer | CursorPointer;
type Positioned = { pointer: OverlayPointer; layout: PointerLayout };
type Geometry = { origin: { x: number; y: number }; positions: Positioned[] };

/**
 * Where `pointer` shows. A reader's selection is its own range, apart from the mouse marker, and
 * shows without the marker when the mouse position is out of date, gone or has no place here.
 */
function placeOf(
  element: HTMLElement,
  bounds: ReturnType<typeof visibleBounds>,
  view: ReadingAnchor,
  pointer: OverlayPointer,
): PointerLayout | null {
  if ("cursor" in pointer) {
    const target = cursorTarget(element, view, pointer);
    return target && layoutPointer(element, bounds, target, pointer.sample.at);
  }
  const range = pointer.selection && selectionTarget(element, view, pointer.selection);
  const selection = range ? selectionBoxes(element, bounds, range) : [];
  const target = pointer.markerless ? null : targetFor(element, view, pointer.sample);
  const position = target && layoutPointer(element, bounds, target, pointer.sample.at);
  if (position) return { ...position, selection };
  const [first] = selection;
  return first
    ? { x: first.left, y: first.top, scroll: () => {}, selection, markerless: true }
    : null;
}

function useGeometry(root: Props["root"], pointers: OverlayPointer[], view: ReadingAnchor) {
  const layer = useRef<HTMLDivElement>(null);
  const [geometry, setGeometry] = useState<Geometry | null>(null);
  const layout = useEffectEvent(() => {
    const element = root.current;
    const origin = layer.current?.getBoundingClientRect();
    if (!element || !origin) return;
    const bounds = visibleBounds(element);
    const shown = new Set<string>();
    const positions = pointers.flatMap((pointer) => {
      if (shown.has(pointer.person)) return [];
      const position = placeOf(element, bounds, view, pointer);
      if (!position) return [];
      shown.add(pointer.person);
      return [{ pointer, layout: position }];
    });
    setGeometry({ origin: { x: origin.left, y: origin.top }, positions });
  });
  useLayoutEffect(() => {
    layout();
  }, [pointers, view, root]);
  useEffect(() => {
    const element = root.current;
    return element ? watchPointerLayout(element, () => layout()) : undefined;
  }, [root]);
  return { layer, geometry };
}

/** The pointers of people who share here, on the page `view` shows; a cursor is shown wherever it is. */
function visiblePointers(
  pointers: OverlayPointer[],
  entries: readonly LivePresenceEntry[] | undefined,
  view: ReadingAnchor,
  you: string | undefined,
): OverlayPointer[] {
  return pointers.filter((pointer) => {
    const entry = entries?.find(({ person }) => person === pointer.person);
    if (
      !entry ||
      !entry.person ||
      entry.person === you ||
      entry.sharing === false ||
      entry.claude
    ) {
      return false;
    }
    return "cursor" in pointer || onPage(entry, view, you);
  });
}

function OtherPointers(props: {
  root: Props["root"];
  view: ReadingAnchor;
  feature: string;
  pointers: OverlayPointer[];
}) {
  const { root, view, feature, pointers } = props;
  const entries = useAtomValue(presenceByFeatureAtom).get(feature);
  const you = useAtomValue(youAtom)?.person?.id;
  const reducedMotion = useMediaQuery("(prefers-reduced-motion: reduce)");
  const visible = useMemo(
    () => visiblePointers(pointers, entries, view, you),
    [pointers, entries, you, view],
  );
  const { layer, geometry } = useGeometry(root, visible, view);
  const element = root.current;
  const portal =
    element?.closest("[data-slot='dialog-content'], [data-slot='popover-content'], dialog") ??
    element?.ownerDocument.body;
  if (!portal) return null;
  return createPortal(
    <div className="live-pointer-layer" ref={layer} aria-hidden="true">
      {geometry?.positions.map(({ pointer, layout }) => {
        const entry = entries?.find(({ person }) => person === pointer.person);
        if (!entry) return null;
        const cursor = "cursor" in pointer ? pointer.cursor : undefined;
        return (
          <PointerDisplay
            key={pointer.person}
            layout={layout}
            sample={pointer.sample}
            name={cursor?.user.name || presenceName(entry)}
            colour={personColour(feature, pointer.person)}
            ink={personInk(feature, pointer.person)}
            selectionColour={cursor?.user.colorLight}
            reducedMotion={reducedMotion}
            origin={geometry.origin}
          />
        );
      })}
    </div>,
    portal,
  );
}

type HostedProps = {
  root: Props["root"];
  view: ReadingAnchor;
  feature: string;
  source: string | null;
};

function HostedPointers({ root, view, feature, source }: HostedProps) {
  const store = useStore();
  const atomSocket = useAtomValue(planSocketAtom);
  const socket = getPlanSocket(store) ?? atomSocket;
  if (!socket) return null;
  // No key: a follow navigation within one document must keep the overlay, its listeners and the
  // sender's state. The received pointers live in the registry, so even a remount shows them.
  return <SocketPointers {...{ root, view, feature, socket, source }} />;
}

function SocketPointers(props: HostedProps & { socket: Socket }) {
  const { root, view, feature, socket, source } = props;
  const show = useAtomValue(showOthersPointersAtom);
  useSharing(socket, feature, root, view);
  const readers = useOthers(socket, feature, view.column?.pageKey ?? null);
  const cursors = useCursorPointers(root, view, source);
  const pointers = [...readers, ...cursors];
  return show && pointers.length > 0 ? (
    <OtherPointers {...{ root, view, feature, pointers }} />
  ) : null;
}

/** One overlay for the rendered reading surface; solo has no listeners or overlay DOM. */
export function PointerOverlay({ root, path, mode, feature, document: doc, diffAfter }: Props) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const column = useContext(ColumnContext);
  const scope = feature === undefined && path ? featureOfDocPath(path) : feature;
  const text = doc?.text ?? diffAfter ?? null;
  const source = useMemo(
    () => (hosted && !doc?.truncated ? (text?.replace(/\r\n?/g, "\n") ?? null) : null),
    [hosted, doc?.truncated, text],
  );
  const offsets = useMemo(() => {
    if (!hosted || text === null) return {};
    return {
      carriageReturns: Array.from(text.matchAll(/\r(?=\n)/g), (match) => match.index),
      recordOffset: doc ? planSourceTail(doc) : undefined,
    };
  }, [hosted, doc, text]);
  if (!hosted || !scope) return null;
  const relative = path ? docRel(path) : `product/${scope}/index.md`;
  return (
    <HostedPointers
      root={root}
      feature={scope}
      source={source}
      view={{ path: relative, mode, column, ...offsets }}
    />
  );
}
