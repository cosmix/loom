import { useAtomValue } from "jotai";

import { LoadState } from "@/plan/ui/load-state";
import { RoomComposer } from "./room-composer";
import { RoomControls } from "./room-controls";
import { RoomGuide } from "./room-guide";
import { roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { RoomTranscript } from "./room-transcript";
import { canStartChatHereAtom } from "./session-home";

/** The hosted room's transcript, controls and composer: the part of the panel below its head. */
export default function RoomContent({ feature }: { feature: string }) {
  const canStart = useAtomValue(canStartChatHereAtom);
  const room = useAtomValue(roomSnapshotAtom);
  const selected = useAtomValue(selectRoomAtom);
  const open = room?.chat.feature === feature ? room : null;
  return (
    <>
      {open && <RoomTranscript key={`transcript:${open.chat.id}`} room={open} />}
      {!open && selected && <LoadState state="loading" title="Opening chat…" size="compact" />}
      {!open && selected === null && <RoomGuide canStart={canStart} />}
      {(open || (selected === null && canStart)) && (
        <div
          className="chat-composer chat-room-composer font-sans"
          key={`composer:${open?.chat.id ?? feature}`}
        >
          {open && <RoomControls room={open} />}
          <RoomComposer chat={open?.chat ?? null} feature={feature} />
        </div>
      )}
    </>
  );
}
