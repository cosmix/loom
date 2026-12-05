import { describe, expect, it } from "vitest";
import notice from "./fixtures/live-notice.json";
import others from "./fixtures/live-notice-others.json";
import repository from "./fixtures/live-notice-repository.json";
import { socketCommandSchema, socketMessageSchema } from "@/plan/api/schema";

describe("live writing wire schemas", () => {
  it("test_parse_live_notice_fixture", () => {
    expect(socketMessageSchema.parse(notice)).toEqual(notice);
    expect(socketMessageSchema.safeParse({ ...notice, range: { start: -1, end: 8 } }).success).toBe(
      false,
    );
  });

  it.each([others, repository])("test_parse_merge_notice_fixture_$notice.kind", (fixture) => {
    expect(socketMessageSchema.parse(fixture)).toEqual(fixture);
    const { merged_at_ms: _time, ...untimed } = fixture.notice;
    expect(socketMessageSchema.safeParse({ ...fixture, notice: untimed }).success).toBe(false);
    expect(
      socketMessageSchema.safeParse({
        ...fixture,
        notice: { ...fixture.notice, merged_at_ms: -1 },
      }).success,
    ).toBe(false);
  });

  it("test_parse_write_now_command", () => {
    const command = { type: "live_writing", command: "write_now", path: notice.path };
    expect(socketCommandSchema.parse(command)).toEqual(command);
    expect(socketCommandSchema.safeParse({ ...command, extra: true }).success).toBe(false);
  });
});
