import { render } from "@testing-library/react";
import { expect, it } from "vitest";

import { RoomPeople } from "./room-people";

const people = ["Ada", "Bo", "Cass", "Dana", "Eli"].map((name) => ({
  id: name.toLowerCase(),
  display_name: name,
}));

it("names every person once in the head's group", () => {
  const view = render(<RoomPeople people={people} feature="demo" />);
  const group = view.getByRole("group");
  expect(group.getAttribute("aria-label")).toBe("People in this chat, Ada, Bo, Cass, Dana, Eli");
  expect(group.querySelectorAll(".people-avatar")).toHaveLength(5);
});

it("ends a decorative stack in a count when a row would hold too many", () => {
  const view = render(<RoomPeople people={people} feature="demo" decorative />);
  expect(view.container.querySelectorAll(".people-avatar")).toHaveLength(3);
  expect(view.container.querySelector(".chat-room-people-more")?.textContent).toBe("+2");
  expect(view.container.querySelector(".chat-room-people")?.getAttribute("aria-hidden")).toBe(
    "true",
  );
});

it("shows a small decorative stack whole", () => {
  const view = render(<RoomPeople people={people.slice(0, 4)} feature="demo" decorative />);
  expect(view.container.querySelectorAll(".people-avatar")).toHaveLength(4);
  expect(view.container.querySelector(".chat-room-people-more")).toBeNull();
});
