import { installChatSubscription } from "@/plan/chat/model";
import { disposers, harness } from "@/plan/chat/start-chat-test-kit";
import { planSocketAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

/**
 * The start harness with the page's chat subscription, so the server's answers to a follow-up's
 * room post reach the store: `accept` takes the latest post as the first message of `chat-1`.
 */
export function followUpHarness(...args: Parameters<typeof harness>) {
  const h = harness(...args);
  const fake = fakePlanSocket();
  h.store.set(planSocketAtom, fake.socket);
  disposers.push(installChatSubscription(h.store));
  const sent = () =>
    fake.send.mock.calls.flatMap(([frame]) => (frame.type === "chat" ? [frame] : []));
  const result = (index = 0, error: string | null = null) => {
    const client_id = sent()[index]?.client_id ?? null;
    fake.receive({ type: "chat", frame: "result", client_id, ok: error === null, error });
  };
  const accept = () => {
    const post = sent().findLast((frame) => frame.command === "post");
    if (post?.command !== "post") throw new Error("Expected a room post");
    fake.receive({
      type: "chat",
      frame: "room",
      room: "accepted",
      chat: "chat-1",
      client_id: post.client_id,
      id: "message-1",
    });
  };
  return { ...h, send: fake.send, result, accept };
}
