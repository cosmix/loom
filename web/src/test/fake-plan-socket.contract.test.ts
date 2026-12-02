import { describe, expect, it, vi } from "vitest";

import setName from "@/plan/api/fixtures/client-set-name.json";
import { fakePlanSocket } from "@/test/fake-plan-socket";

describe("fakePlanSocket contract", () => {
  it("refuses a frame the socket command schema rejects and counts subscribers", () => {
    const fake = fakePlanSocket();
    type Frame = Parameters<typeof fake.socket.send>[0];

    fake.socket.send(setName as Frame);
    expect(() => fake.socket.send({ type: "no_such_client_frame" } as unknown as Frame)).toThrow();

    expect(fake.sent).toHaveLength(1);
    expect(fake.sent[0]).toEqual(setName);
    expect(fake.send).toHaveBeenCalledTimes(2);

    expect(fake.count("presence")).toBe(0);
    fake.socket.subscribe("presence", vi.fn());
    expect(fake.count("presence")).toBe(1);
  });
});
