import type { getPlanSocket } from "@/plan/api/socket";
import { serverInfoAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

import { createPointerSender } from "./pointer-frames";
import { shareMyPointerAtom } from "./presence-atoms";

type Socket = NonNullable<ReturnType<typeof getPlanSocket>>;
type Sender = ReturnType<typeof createPointerSender>;
const senders = new WeakMap<Socket, Sender>();

/** Reading surfaces share the sender even when a diff opens over another reading view. */
export function senderFor(store: Store, socket: Socket): Sender {
  const existing = senders.get(socket);
  if (existing) return existing;
  const sender = createPointerSender({
    canShare: () => store.get(serverInfoAtom)?.hosted != null && store.get(shareMyPointerAtom),
    register: (id, key) => socket.send({ type: "live_presence", command: "anchor", id, key }),
    send: socket.sendBinary,
  });
  socket.onResync(sender.resync);
  const offHello = socket.subscribe("hello", () => {
    offHello();
    sender.resync();
  });
  senders.set(socket, sender);
  return sender;
}
