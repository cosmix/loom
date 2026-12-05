import { expect, it } from "vitest";
import { parseRoomArgs, RoomDeliveries } from "./room-run.mjs";

it("test_parse_room_load_options", () => {
  expect(parseRoomArgs([])).toEqual({ people: 20, seconds: 120 });
  expect(parseRoomArgs(["--people", "3", "--seconds", "8"])).toEqual({ people: 3, seconds: 8 });
  expect(() => parseRoomArgs(["--people", "1"])).toThrow("--people");
  expect(() => parseRoomArgs(["--seconds", "2.5"])).toThrow("--seconds");
  expect(() => parseRoomArgs(["--unknown"])).toThrow();
});

it("test_room_load_passes_only_within_the_p95_limit", () => {
  const deliveries = new RoomDeliveries();
  deliveries.send("first", "ada", ["ada", "bo"], 100);
  deliveries.receive("first", "ada", "bo", 500);
  expect(deliveries.result()).toMatchObject({ samples: [400], p95: 400, pass: true });

  deliveries.send("second", "bo", ["ada", "bo"], 1000);
  deliveries.receive("second", "bo", "ada", 1401);
  expect(deliveries.result()).toMatchObject({ samples: [400, 401], p95: 401, pass: false });
});

it("test_room_load_fails_when_one_recipient_misses_the_deadline", () => {
  const deliveries = new RoomDeliveries();
  deliveries.send("first", "ada", ["ada", "bo", "cass"], 100);
  deliveries.receive("first", "ada", "ada", 110);
  deliveries.receive("first", "ada", "bo", 150);
  deliveries.receive("first", "ada", "bo", 160);
  expect(deliveries.result()).toMatchObject({
    samples: [50],
    p95: 50,
    expected: 2,
    missing: [{ message: "first", recipient: "cass" }],
    pass: false,
  });
  deliveries.receive("first", "ada", "cass", 2101);
  expect(deliveries.result()).toMatchObject({
    samples: [50, 2001],
    p95: 2001,
    missing: [{ message: "first", recipient: "cass" }],
    pass: false,
  });
});
