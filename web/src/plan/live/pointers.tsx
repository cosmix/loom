import { useAtomValue, useStore } from "jotai/react";
import {
  useContext,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";

import { useMediaQuery } from "@/lib/use-media-query";
import type { DocView } from "@/plan/api/schema-files";
import { getPlanSocket } from "@/plan/api/socket";
import { ColumnContext } from "@/plan/concept/column-context";
import { featureOfDocPath } from "@/plan/feature/source-href";
import { docRel } from "@/plan/files/address";
import { planSourceTail } from "@/plan/files/plan/source-offset";
import { planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";

import { targetFor, type ReadingAnchor, type ReadingMode } from "./pointer-anchors";
import { cursorTarget, useCursorPointers, type CursorPointer } from "./pointer-cursors";
import { PointerDisplay } from "./pointer-display";
import { trackPointer } from "./pointer-input";
import {
  layoutPointer,
  visibleBounds,
  watchPointerLayout,
  type PointerLayout,
} from "./pointer-layout";
import { onPage, receivePointers, type RemotePointer } from "./pointer-receive";
import { senderFor } from "./pointer-sender";
import {
  personColour,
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

function useOthers(socket: Socket, feature: string, view: ReadingAnchor) {
  const store = useStore();
  const [pointers, setPointers] = useState<RemotePointer[]>([]);
  const readView = useEffectEvent(() => view);
  useEffect(
    () => receivePointers(store, socket, feature, () => readView(), setPointers),
    [store, socket, feature],
  );
  return pointers;
}

type OverlayPointer = RemotePointer | CursorPointer;
type Positioned = { pointer: OverlayPointer; layout: PointerLayout };
type Geometry = { origin: { x: number; y: number }; positions: Positioned[] };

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
      const target =
        "cursor" in pointer
          ? cursorTarget(element, view, pointer)
          : targetFor(element, view, pointer.sample);
      const position = target && layoutPointer(element, bounds, target);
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
    () =>
      pointers.filter((pointer) => {
        const entry = entries?.find(({ person }) => person === pointer.person);
        if (
          !entry ||
          !entry.person ||
          entry.person === you ||
          entry.sharing === false ||
          entry.claude
        )
          return false;
        return "cursor" in pointer || onPage(entry, view, you);
      }),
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
            name={cursor?.user.name ?? entry.name ?? entry.person}
            colour={cursor?.user.color ?? personColour(feature, pointer.person)}
            selectionColour={cursor?.user.colorLight}
            faded={pointer.faded}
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
  const key = JSON.stringify([feature, view.path, view.mode, view.column?.pageKey]);
  return <SocketPointers key={key} {...{ root, view, feature, socket, source }} />;
}

function SocketPointers(props: HostedProps & { socket: Socket }) {
  const { root, view, feature, socket, source } = props;
  const show = useAtomValue(showOthersPointersAtom);
  useSharing(socket, feature, root, view);
  const readers = useOthers(socket, feature, view);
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
