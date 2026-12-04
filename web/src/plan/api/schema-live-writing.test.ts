import { describe, expect, it } from "vitest";
import notice from "./fixtures/live-notice.json";
import { socketCommandSchema, socketMessageSchema } from "./schema";

describe("live writing wire schemas", () => {
  it("test_parse_live_notice_fixture", () => {
    expect(socketMessageSchema.parse(notice)).toEqual(notice);
    expect(socketMessageSchema.safeParse({ ...notice, range: { start: -1, end: 8 } }).success).toBe(
      false,
    );
  });

  it("test_parse_write_now_command", () => {
    const command = { type: "live_writing", command: "write_now", path: notice.path };
    expect(socketCommandSchema.parse(command)).toEqual(command);
    expect(socketCommandSchema.safeParse({ ...command, extra: true }).success).toBe(false);
  });
});
