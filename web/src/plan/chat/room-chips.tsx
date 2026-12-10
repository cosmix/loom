import { useAtomValue, useStore } from "jotai";

import { cappedTargetAtom } from "./attach-target";
import { ChipList } from "./chips";
import { ATTACHMENT_LIMIT_NOTE } from "./drafts";
import { roomDraftAtom, roomDraftsAtom, roomTargetKey, type RoomTarget } from "./room-drafts";

/** The chips of one chat's message: what its next post carries. */
export function RoomChips({ target }: { target: RoomTarget }) {
  const store = useStore();
  const { attachments } = useAtomValue(roomDraftAtom(target));
  const capped = useAtomValue(cappedTargetAtom) === roomTargetKey(target);
  const remove = (index: number) => {
    store.set(cappedTargetAtom, null);
    store.set(roomDraftsAtom, target, (draft) => ({
      ...draft,
      attachments: draft.attachments.filter((_, at) => at !== index),
    }));
  };
  return (
    <ChipList items={attachments} note={capped ? ATTACHMENT_LIMIT_NOTE : null} onRemove={remove} />
  );
}
