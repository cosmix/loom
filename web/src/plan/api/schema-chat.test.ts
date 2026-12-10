import { existsSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import commands from "@/plan/api/fixtures/chat-commands.json";
import deltas from "@/plan/api/fixtures/chat-deltas.json";
import frames from "@/plan/api/fixtures/chat-frames.json";
import snapshot from "@/plan/api/fixtures/chat-snapshot.json";
import {
  anyAttachmentInputSchema,
  attachmentInputSchema,
  attachmentKindSchema,
  attachmentSchema,
  chatCommandSchema,
  chatDeltaSchema,
  chatFrameSchema,
  chatMessageSchema,
  chatSnapshotSchema,
  chatWireCommandSchema,
  deliverySchema,
  denyReasonSchema,
  failureKindSchema,
  itemSchema,
  lockedTagSchema,
  noticeKindSchema,
  originSchema,
  permissionStatusSchema,
  sessionStateSchema,
  sessionViewSchema,
  tokenCountsSchema,
  toolStatusSchema,
  turnSchema,
} from "./schema-chat";
import { roomCommandSchema } from "./schema-rooms";

describe("chat wire fixtures", () => {
  it("parses the complete snapshot without losing fields", () => {
    expect(chatSnapshotSchema.parse(snapshot)).toEqual(snapshot);
  });

  it.each(deltas)("parses delta $op without losing fields", (delta) => {
    expect(chatDeltaSchema.parse(delta)).toEqual(delta);
  });

  it.each(commands)("parses command $command without losing fields", (command) => {
    expect(chatCommandSchema.parse(command)).toEqual(command);
  });

  it.each(frames)("parses frame $frame without losing fields", (frame) => {
    expect(chatFrameSchema.parse(frame)).toEqual(frame);
    const message = { type: "chat", ...frame };
    expect(chatMessageSchema.parse(message)).toEqual(message);
  });

  it("refuses the frames of one unnamed chat", () => {
    expect(chatFrameSchema.safeParse({ frame: "snapshot", ...snapshot }).success).toBe(false);
    expect(chatFrameSchema.safeParse({ frame: "delta", ...deltas[0] }).success).toBe(false);
  });

  it.each(["send", "confirm_kickoff"])("requires a session on %s", (name) => {
    const named = commands.find((command) => command.command === name);
    const { session: _session, ...sessionless } = named as Record<string, unknown>;

    expect(chatCommandSchema.safeParse(sessionless).success).toBe(false);
    expect(chatCommandSchema.safeParse({ ...sessionless, session: null }).success).toBe(false);
  });

  const items = snapshot.turns.flatMap<{ type: string; id: string }>((turn) => turn.items);
  it.each(items)("parses item $type ($id) without losing fields", (item) => {
    expect(itemSchema.parse(item)).toEqual(item);
  });

  it("covers every item type in the snapshot", () => {
    expect([...new Set(items.map((item) => item.type))].sort()).toEqual([
      "notice",
      "permission",
      "text",
      "thinking",
      "tool",
      "user",
    ]);
  });
});

describe("chat wire enums", () => {
  const cases = [
    [
      "SessionState",
      sessionStateSchema,
      ["starting", "idle", "working", "permission", "ending", "ended", "failed"],
    ],
    ["FailureKind", failureKindSchema, ["spawn", "died"]],
    ["Delivery", deliverySchema, ["sent", "delivered", "undelivered"]],
    ["Origin", originSchema, ["offer", "closing"]],
    ["ToolStatus", toolStatusSchema, ["pending", "done", "error", "denied", "not_finished"]],
    ["PermissionStatus", permissionStatusSchema, ["pending", "allowed", "denied"]],
    [
      "DenyReason",
      denyReasonSchema,
      [
        "holder",
        "timeout",
        "session_ended",
        "server_stopping",
        "hook_error",
        "interrupt",
        "summary_session",
      ],
    ],
    ["NoticeKind", noticeKindSchema, ["interrupted", "compacted", "api_error", "stopped", "info"]],
    ["AttachmentKind", attachmentKindSchema, ["source", "summary"]],
    ["LockedTag", lockedTagSchema, ["running", "done", "retired", "knowledge", "brief"]],
  ] as const;

  it.each(cases)("accepts every %s value and rejects unknown values", (_name, schema, values) => {
    expect(values.map((value) => schema.parse(value))).toEqual(values);
    expect(schema.safeParse("unknown").success).toBe(false);
  });
});

describe("chat wire boundaries", () => {
  it("requires nullable session fields while accepting null values", () => {
    const nullable = {
      ...snapshot.session,
      holder: null,
      away_until: null,
      working_since: null,
      last_activity: null,
      failure: null,
      offer: null,
    };
    const { holder: _holder, ...missingHolder } = nullable;

    expect(sessionViewSchema.parse(nullable)).toEqual(nullable);
    expect(sessionViewSchema.safeParse(missingHolder).success).toBe(false);
  });

  it("requires the command key on a user item and accepts a populated one", () => {
    const user = {
      type: "user",
      id: "u1",
      text: "/loom-plan:args x",
      attachments: [],
      delivery: "delivered",
      origin: null,
      command: null,
    };
    const command = { name: "loom-plan:args", args: "x" };
    const { command: _command, ...missing } = user;

    expect(itemSchema.parse({ ...user, command })).toEqual({ ...user, command });
    expect(itemSchema.safeParse(missing).success).toBe(false);
    expect(itemSchema.safeParse({ ...user, command: { name: "a" } }).success).toBe(false);
    expect(itemSchema.safeParse({ ...user, command: { ...command, extra: 1 } }).success).toBe(
      false,
    );
  });

  it("accepts an empty snapshot with no current or previous session", () => {
    const empty = { session: null, turns: [], queue: [], previous: null };

    expect(chatSnapshotSchema.parse(empty)).toEqual(empty);
  });

  it.each(commands)("rejects extra fields on command $command", (command) => {
    expect(chatCommandSchema.safeParse({ ...command, unexpected: true }).success).toBe(false);
  });

  it.each(frames)("rejects extra fields on frame $frame", (frame) => {
    expect(chatFrameSchema.safeParse({ ...frame, unexpected: true }).success).toBe(false);
  });
});

describe("chat wire tags and integer ranges", () => {
  it("rejects unknown discriminator values", () => {
    expect(chatFrameSchema.safeParse({ frame: "unknown" }).success).toBe(false);
    expect(
      chatFrameSchema.safeParse({ frame: "session", session_id: "s", delta: { op: "unknown" } })
        .success,
    ).toBe(false);
    expect(chatDeltaSchema.safeParse({ op: "unknown" }).success).toBe(false);
    expect(itemSchema.safeParse({ type: "unknown" }).success).toBe(false);
    expect(chatCommandSchema.safeParse({ command: "unknown" }).success).toBe(false);
  });

  it("rejects wrapped payloads in place of flattened frame fields", () => {
    const result = { client_id: null, ok: true, error: null };

    expect(chatFrameSchema.safeParse({ frame: "result", result }).success).toBe(false);
  });

  it.each([-1, 0.5, 4294967296])("rejects invalid u32 count %s", (queued) => {
    expect(sessionViewSchema.safeParse({ ...snapshot.session, queued }).success).toBe(false);
  });

  it("accepts the maximum u32 count", () => {
    expect(sessionViewSchema.parse({ ...snapshot.session, queued: 4294967295 }).queued).toBe(
      4294967295,
    );
  });

  it.each([-1, 0.5])("rejects invalid u64 count or duration %s", (value) => {
    expect(
      tokenCountsSchema.safeParse({ input: value, output: 0, cache_read: 0, cache_write: 0 })
        .success,
    ).toBe(false);
    expect(turnSchema.safeParse({ ...snapshot.turns[0], duration_ms: value }).success).toBe(false);
  });
});

describe("kickoff command wire fields", () => {
  const setAside = commands.find((command) => command.command === "set_aside_kickoff");
  const discard = commands.find((command) => command.command === "discard_kickoff");

  it("carries now on set_aside_kickoff and delete_files on discard_kickoff", () => {
    expect(setAside).toMatchObject({ now: expect.any(Boolean) });
    expect(discard).toMatchObject({ delete_files: expect.any(Boolean) });
    expect(chatCommandSchema.parse(setAside)).toEqual(setAside);
    expect(chatCommandSchema.parse(discard)).toEqual(discard);
  });

  it("rejects the commands without their flag or with a non-boolean one", () => {
    const { now: _now, ...bareSetAside } = setAside as Record<string, unknown>;
    const { delete_files: _deleteFiles, ...bareDiscard } = discard as Record<string, unknown>;

    expect(chatCommandSchema.safeParse(bareSetAside).success).toBe(false);
    expect(chatCommandSchema.safeParse(bareDiscard).success).toBe(false);
    expect(chatCommandSchema.safeParse({ ...setAside, now: "yes" }).success).toBe(false);
    expect(chatCommandSchema.safeParse({ ...discard, delete_files: 1 }).success).toBe(false);
  });
});

describe("chat attachment wire boundaries", () => {
  const input = commands[0].attachments?.[0];
  it("preserves repo-relative attachment paths and rests_on addresses", () => {
    const attachment = {
      ...input,
      kind: "summary",
      path: "doc/loom/summaries/bridge.md",
      anchor: "s-1234abcd",
      summary_sentence: "s-1234abcd",
      rests_on: ["doc/plans/bridge.md#overview"],
    };

    expect(attachmentInputSchema.parse(attachment)).toEqual(attachment);
  });

  it("distinguishes input provenance from resolved attachment state", () => {
    const { selected_hash: _hash, ...shared } = attachmentInputSchema.parse(input);
    const resolved = { ...shared, changed_since_selected: true, locked: null };

    expect(attachmentSchema.parse(resolved)).toEqual(resolved);
    expect(attachmentSchema.safeParse(input).success).toBe(false);
    expect(attachmentInputSchema.safeParse(resolved).success).toBe(false);
  });

  it("takes a findings scope by its ids, as sent and as delivered", () => {
    const scope = { feature: "atlas", ids: ["F-1"], group: null, label: "F-1" };
    const sent = { kind: "findings", ...scope };
    const { selected_hash: _hash, ...shared } = attachmentInputSchema.parse(input);
    const flags = { changed_since_selected: false, locked: null };
    const delivered = { ...shared, ...flags, kind: "findings", findings: scope };

    expect(anyAttachmentInputSchema.parse(sent)).toEqual(sent);
    expect(anyAttachmentInputSchema.safeParse({ ...sent, quote: "F-1 text" }).success).toBe(false);
    expect(attachmentSchema.parse(delivered)).toEqual(delivered);
  });

  it.each([[1], [1, 2, 3], [-1, 2], [1, 0.5], [1, 4294967296]])(
    "rejects malformed attachment line tuple %j",
    (...lines) => {
      expect(attachmentInputSchema.safeParse({ ...input, lines }).success).toBe(false);
    },
  );
});

describe("hosted chat wire", () => {
  const roomCommandsPath = new URL("./fixtures/chat-room-commands.json", import.meta.url);
  if (existsSync(roomCommandsPath)) {
    const roomCommands: unknown[] = JSON.parse(readFileSync(roomCommandsPath, "utf8"));
    it.each(roomCommands)("parses room command %j without losing fields", (command) => {
      const wrapped = command && typeof command === "object" && "type" in command;
      const wire = wrapped ? command : { type: "chat", ...(command as object) };
      expect(chatWireCommandSchema.parse(wire)).toEqual(wire);
    });
  }

  const post = {
    command: "post",
    client_id: "post-1",
    chat: null,
    feature: "demo",
    plan: null,
    offer: null,
    text: "@Dana please take a look",
    attachments: [],
    mentions: ["dana"],
  };

  it.each([
    { command: "open", chat: "room-1" },
    { command: "close", chat: "room-1" },
    { command: "typing", chat: "room-1" },
    { command: "list", feature: "demo" },
    { command: "reclaim", chat: "room-1", message: "msg-1" },
    post,
  ])("test_parse_hosted_command_$command", (command) => {
    expect(roomCommandSchema.parse(command)).toEqual(command);
    const wire = { type: "chat", ...command };
    expect(chatWireCommandSchema.parse(wire)).toEqual(wire);
  });

  it("rejects a room target on Send", () => {
    const send = commands.find((command) => command.command === "send");
    expect(chatCommandSchema.safeParse({ ...send, chat: "room-1" }).success).toBe(false);
  });

  it("preserves document attachments on Post", () => {
    const document = commands[0].attachments?.[0];
    const withDocument = { ...post, attachments: [document] };
    expect(roomCommandSchema.parse(withDocument)).toEqual(withDocument);
  });

  it("preserves uploads on Post", () => {
    const withUpload = {
      ...post,
      attachments: [{ kind: "file", id: "upload", name: "notes.txt" }],
    };
    expect(roomCommandSchema.parse(withUpload)).toEqual(withUpload);
  });

  it("rejects an attachment of an unknown kind on Post", () => {
    expect(
      roomCommandSchema.safeParse({
        ...post,
        attachments: [{ kind: "link", id: "upload", name: "notes.txt" }],
      }).success,
    ).toBe(false);
  });

  it("rejects a to_claude field on Post: only the words address Claude", () => {
    expect(roomCommandSchema.safeParse({ ...post, to_claude: true }).success).toBe(false);
  });

  it("test_reject_extra_correlation_id_on_open", () => {
    const open = { command: "open", chat: "room-1", client_id: "unexpected" };
    expect(roomCommandSchema.safeParse(open).success).toBe(false);
  });

  it("test_allow_room_target_on_existing_commands", () => {
    const targeted = commands.filter(({ command }) =>
      ["withdraw", "permission", "allow_session_fetches", "interrupt", "end"].includes(command),
    );
    expect(targeted.length).toBeGreaterThan(0);
    for (const command of targeted) {
      const roomCommand = { ...command, chat: "room-1" };
      expect(chatCommandSchema.parse(roomCommand)).toEqual(roomCommand);
    }
  });

  it.each([
    {
      frame: "session",
      session_id: snapshot.session.id,
      delta: { op: "session", session: snapshot.session },
    },
    { frame: "session_snapshot", session_id: snapshot.session.id, snapshot },
  ])("test_parse_scoped_$frame", (frame) => {
    expect(chatFrameSchema.parse(frame)).toEqual(frame);
    const message = { type: "chat", ...frame };
    expect(chatMessageSchema.parse(message)).toEqual(message);
    const { session_id: _sessionId, ...missing } = frame;
    expect(chatFrameSchema.safeParse(missing).success).toBe(false);
  });
});
