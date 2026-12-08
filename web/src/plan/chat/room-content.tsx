import { useAtomValue } from "jotai";

import { LoadState } from "@/plan/ui/load-state";
import { ChatList } from "./chat-list";
import { ContextPrompts } from "./context-prompts";
import { RoomComposer } from "./room-composer";
import { RoomControls } from "./room-controls";
import { RoomGuide } from "./room-guide";
import { roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { roomViewAtom } from "./room-panel-state";
import { RoomTranscript } from "./room-transcript";

/** The hosted room's transcript, controls and composer: the part of the panel below its head. */
export default function RoomContent({ feature }: { feature: string }) {
  const view = useAtomValue(roomViewAtom);
  const room = useAtomValue(roomSnapshotAtom);
  const selected = useAtomValue(selectRoomAtom);
  const open = room?.chat.feature === feature ? room : null;
  return (
    <>
      {open && <RoomTranscript key={`transcript:${open.chat.id}`} room={open} />}
      {!open && selected && <LoadState state="loading" title="Opening chat…" size="compact" />}
      {!open && view === "new" && <RoomGuide />}
      {!open && view === "list" && <ChatList feature={feature} />}
      {(open || view === "new") && (
        <div
          className="chat-composer chat-room-composer font-sans"
          key={`composer:${open?.chat.id ?? feature}`}
        >
          {open && <RoomControls room={open} />}
          {!open && view === "new" && (
            // The room's composer has no gap, so the pills bring their own.
            <div className="mb-3 empty:hidden">
              <ContextPrompts room={{ feature, chat: null }} />
            </div>
          )}
          <RoomComposer chat={open?.chat ?? null} feature={feature} />
        </div>
      )}
    </>
  );
}
