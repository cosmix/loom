import { beforeEach, expect, it, vi } from "vitest";

import { FakeWebSocket } from "@/test/fake-web-socket";

const URL = "ws://localhost/socket";

beforeEach(() => FakeWebSocket.reset());

it("tracks constructed sockets and the newest instance", () => {
  const first = new FakeWebSocket(URL);
  const second = new FakeWebSocket(URL);

  expect(FakeWebSocket.instances).toEqual([first, second]);
  expect(FakeWebSocket.last).toBe(second);
  expect(second.url).toBe(URL);
  expect(second.readyState).toBe(0);
  expect(second.binaryType).toBe("blob");
  expect(second.closed).toBe(false);
});

it("resets the instance list and the newest instance", () => {
  const socket = new FakeWebSocket(URL);
  const previous = FakeWebSocket.instances;

  FakeWebSocket.reset();

  expect(previous).toEqual([socket]);
  expect(FakeWebSocket.instances).toEqual([]);
  expect(FakeWebSocket.last).toBeUndefined();
});

it("records sent data unchanged", () => {
  const socket = new FakeWebSocket(URL);
  const data = new ArrayBuffer(4);
  socket.send(data);

  expect(socket.sent).toHaveLength(1);
  expect(socket.sent[0]).toBe(data);
});

it("decodes sent JSON frames in order", () => {
  const socket = new FakeWebSocket(URL);
  socket.send('{"type":"first"}');
  socket.send('{"type":"second"}');

  expect(socket.sentJson<{ type: string }>()).toEqual([{ type: "first" }, { type: "second" }]);
});

it("receives text and binary data unchanged", () => {
  const socket = new FakeWebSocket(URL);
  const onmessage = vi.fn();
  const binary = new ArrayBuffer(4);
  socket.onmessage = onmessage;

  socket.receive("hello");
  socket.receive(binary);

  expect(onmessage).toHaveBeenNthCalledWith(1, { data: "hello" });
  expect(onmessage.mock.calls[1]?.[0].data).toBe(binary);
});

it("receives JSON frames as encoded text", () => {
  const socket = new FakeWebSocket(URL);
  const onmessage = vi.fn();
  socket.onmessage = onmessage;

  socket.receiveJson({ type: "presence" });

  expect(onmessage).toHaveBeenCalledExactlyOnceWith({ data: '{"type":"presence"}' });
});

it("closes without firing a close event", () => {
  const socket = new FakeWebSocket(URL);
  const onclose = vi.fn();
  socket.onclose = onclose;
  socket.open();

  socket.close();

  expect(socket.closed).toBe(true);
  expect(socket.readyState).toBe(3);
  expect(onclose).not.toHaveBeenCalled();
});

it("fires a server close event with the supplied code and reason", () => {
  const socket = new FakeWebSocket(URL);
  const onclose = vi.fn();
  socket.onclose = onclose;
  socket.open();

  socket.closeFromServer(1000, "done");

  expect(socket.readyState).toBe(3);
  expect(onclose).toHaveBeenCalledExactlyOnceWith({ code: 1000, reason: "done" });
});

it("defaults a server close to code 1006 and an empty reason", () => {
  const socket = new FakeWebSocket(URL);
  const onclose = vi.fn();
  socket.onclose = onclose;

  socket.closeFromServer();

  expect(onclose).toHaveBeenCalledExactlyOnceWith({ code: 1006, reason: "" });
});

it("sets the open state and fires an open event", () => {
  const socket = new FakeWebSocket(URL);
  const onopen = vi.fn();
  socket.onopen = onopen;

  socket.open();

  expect(socket.readyState).toBe(FakeWebSocket.OPEN);
  expect(FakeWebSocket.OPEN).toBe(1);
  expect(onopen).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ type: "open" }));
});

it("fires an error event on failure", () => {
  const socket = new FakeWebSocket(URL);
  const onerror = vi.fn();
  socket.onerror = onerror;

  socket.fail();

  expect(onerror).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ type: "error" }));
});
