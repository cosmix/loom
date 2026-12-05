import { atom, useAtomValue, useStore } from "jotai";
import { useEffect } from "react";

import { connectionPhaseAtom, planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { screenAtom } from "./session-home";
import { chatCollapsedAtom, chatSheetOpenAtom } from "./sheet-state";

export const roomFeatureAtom = atom((get) =>
  get(serverInfoAtom)?.hosted ? (get(screenAtom)?.feature ?? null) : null,
);

export function useRoomPanel(desktop: boolean): void {
  const store = useStore();
  const screen = useAtomValue(screenAtom);
  const feature = useAtomValue(roomFeatureAtom);
  const selected = useAtomValue(selectRoomAtom);
  const socket = useAtomValue(planSocketAtom);
  const phase = useAtomValue(connectionPhaseAtom);
  const collapsed = useAtomValue(chatCollapsedAtom);
  const sheetOpen = useAtomValue(chatSheetOpenAtom);
  const visible = desktop ? !collapsed : sheetOpen;
  const openFeature = useAtomValue(roomSnapshotAtom)?.chat.feature;
  const leftFeature = screen !== null && openFeature !== undefined && openFeature !== feature;
  useEffect(() => {
    if (selected !== null && (!visible || leftFeature)) store.set(selectRoomAtom, null);
  }, [store, visible, selected, leftFeature]);
  useEffect(() => {
    if (phase === "open" && feature !== null)
      socket?.send({ type: "chat", command: "list", feature });
  }, [feature, phase, socket]);
}
