import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { RoomContentChunk } from "./room-chunk";

const content = vi.hoisted(() => {
  const state = { broken: false, arrive: () => {}, arrived: Promise.resolve() };
  state.arrived = new Promise<void>((resolve) => {
    state.arrive = resolve;
  });
  return state;
});

vi.mock("./room-content", async () => {
  // The chunk arrives only once the test lets it.
  await content.arrived;
  return {
    default: ({ feature }: { feature: string }) => {
      if (content.broken) throw new Error("render failed");
      return <p>Chats of {feature}</p>;
    },
  };
});

beforeEach(() => vi.spyOn(console, "error").mockImplementation(() => undefined));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

it("test_the_panel_body_says_it_is_loading_until_the_chunk_arrives_then_shows_the_chats", async () => {
  content.broken = false;
  render(<RoomContentChunk feature="alpha" />);
  expect(screen.getByRole("status", { name: "Loading chats…" })).toBeTruthy();
  content.arrive();
  expect(await screen.findByText("Chats of alpha")).toBeTruthy();
  expect(screen.queryByRole("status")).toBeNull();
});

it("test_a_failure_shows_a_message_with_retry_that_tries_the_chats_again", async () => {
  content.broken = true;
  render(<RoomContentChunk feature="alpha" />);
  content.arrive();
  expect(await screen.findByText("Chats did not load")).toBeTruthy();
  expect(screen.queryByText("Chats of alpha")).toBeNull();
  content.broken = false;
  fireEvent.click(screen.getByRole("button", { name: "Retry" }));
  expect(await screen.findByText("Chats of alpha")).toBeTruthy();
  expect(screen.queryByText("Chats did not load")).toBeNull();
});
