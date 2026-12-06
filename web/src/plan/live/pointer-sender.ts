import type { getPlanSocket } from "@/plan/api/socket";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

import { createPointerSender } from "./pointer-frames";
import { presenceByFeatureAtom, shareMyPointerAtom } from "./presence-atoms";

type Socket = NonNullable<ReturnType<typeof getPlanSocket>>;
type Sender = ReturnType<typeof createPointerSender>;
const senders = new WeakMap<Socket, Sender>();

/** Reading surfaces share the sender even when a diff opens over another reading view. */
export function senderFor(store: Store, socket: Socket): Sender {
  const existing = senders.get(socket);
  if (existing) return existing;
  const sender = createPointerSender({
    canShare: () => store.get(serverInfoAtom)?.hosted != null && store.get(shareMyPointerAtom),
    // The tab's own entry in the feature's list proves the server processed its `here`.
    joined: (feature) => {
      const you = store.get(youAtom)?.person?.id;
      return (
        !!you &&
        !!store
          .get(presenceByFeatureAtom)
          .get(feature)
          ?.some((e) => e.person === you)
      );
    },
    register: (id, key) => socket.send({ type: "live_presence", command: "anchor", id, key }),
    send: socket.sendBinary,
  });
  socket.onResync(sender.resync);
  store.sub(presenceByFeatureAtom, sender.kick);
  const offHello = socket.subscribe("hello", () => {
    offHello();
    sender.resync();
  });
  senders.set(socket, sender);
  return sender;
}
