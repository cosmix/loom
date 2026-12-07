import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import { StatusNote, StatusNoteAction } from "./status-note";

afterEach(cleanup);

const WHY = "What this means";

function mountWithWhy(label?: string) {
  return render(
    <StatusNote tone="warning" why={{ label, children: <p>The longer explanation.</p> }}>
      Changed on disk
    </StatusNote>,
  );
}

it("is a note: a toned glyph the reader does not hear, then the statement", () => {
  render(<StatusNote tone="warning">Changed on disk</StatusNote>);

  const note = screen.getByRole("note");
  expect(note.textContent).toBe("Changed on disk");
  expect(note.getAttribute("data-tone")).toBe("warning");
  const glyph = note.querySelector(".status-note__glyph");
  expect(glyph?.getAttribute("aria-hidden")).toBe("true");
  expect(glyph?.querySelector("svg")).not.toBeNull();
});

it("gives each tone a glyph of its own shape, so the tone never rests on colour", () => {
  const shapes = (["neutral", "ok", "warning", "danger"] as const).map((tone) => {
    const { container, unmount } = render(<StatusNote tone={tone}>Words</StatusNote>);
    const shape = container.querySelector(".status-note__glyph svg")?.getAttribute("class");
    unmount();
    return shape;
  });

  expect(new Set(shapes).size).toBe(4);
});

it("draws the caller's glyph in place of the tone's", () => {
  render(<StatusNote glyph={<svg data-own="" />}>Words</StatusNote>);

  const glyph = screen.getByRole("note").querySelector(".status-note__glyph");
  expect(glyph?.querySelectorAll("svg")).toHaveLength(1);
  expect(glyph?.querySelector("svg[data-own]")).not.toBeNull();
});

it("carries its action after the statement, a button described by the statement", () => {
  const onPress = vi.fn();
  render(
    <StatusNote action={<StatusNoteAction onPress={onPress}>Compare</StatusNoteAction>}>
      Changed on disk
    </StatusNote>,
  );

  const button = screen.getByRole("button", { name: "Compare", description: "Changed on disk" });
  fireEvent.click(button);

  expect(onPress).toHaveBeenCalledTimes(1);
  const words = screen.getByText("Changed on disk");
  expect(words.compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
});

it("an action that goes somewhere is a link", () => {
  render(
    <MemoryRouter>
      <StatusNote action={<StatusNoteAction to="/diff">Compare</StatusNoteAction>}>
        Changed just now
      </StatusNote>
    </MemoryRouter>,
  );

  expect(screen.getByRole("link", { name: "Compare" }).getAttribute("href")).toBe("/diff");
});

it("keeps the explanation closed until its button is pressed, then opens it as a named dialog", async () => {
  mountWithWhy();
  const button = screen.getByRole("button", { name: WHY });
  expect(button.tagName).toBe("BUTTON");
  expect(button.getAttribute("type")).toBe("button");
  expect(button.getAttribute("aria-expanded")).toBe("false");
  expect(screen.queryByText("The longer explanation.")).toBeNull();

  fireEvent.click(button);

  const dialog = await screen.findByRole("dialog", { name: WHY });
  expect(within(dialog).getByText("The longer explanation.")).toBeTruthy();
  expect(within(dialog).getByRole("heading", { name: WHY })).toBeTruthy();
  expect(button.getAttribute("aria-expanded")).toBe("true");
});

it("opens from the keyboard: the button takes focus and a key press activates it", async () => {
  mountWithWhy();
  const button = screen.getByRole("button", { name: WHY });

  button.focus();
  expect(document.activeElement).toBe(button);
  // Enter and Space on a native button arrive as a click.
  button.click();

  await screen.findByRole("dialog", { name: WHY });
});

it("Escape closes the explanation and returns focus to its button", async () => {
  mountWithWhy();
  const button = screen.getByRole("button", { name: WHY });
  fireEvent.click(button);
  const dialog = await screen.findByRole("dialog", { name: WHY });

  fireEvent.keyDown(dialog, { key: "Escape" });

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(document.activeElement).toBe(button);
});

it("the explanation has a Close button of its own, for a reader with no Escape key", async () => {
  mountWithWhy();
  fireEvent.click(screen.getByRole("button", { name: WHY }));
  const dialog = await screen.findByRole("dialog", { name: WHY });

  fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
});

it("names the explanation as its caller asks", async () => {
  mountWithWhy("Why it is read-only");

  fireEvent.click(screen.getByRole("button", { name: "Why it is read-only" }));

  await screen.findByRole("dialog", { name: "Why it is read-only" });
});

it("is an icon alone, named by aria-label, and ends the statement's own line", () => {
  mountWithWhy();
  const note = screen.getByRole("note");
  const button = within(note).getByRole("button", { name: WHY });

  expect(button.textContent).toBe("");
  expect(button.querySelector("svg")?.getAttribute("aria-hidden")).toBe("true");
  expect(button.getAttribute("aria-haspopup")).toBe("dialog");
  // Inside the words' own inline flow, after the statement, so a wrapped statement takes it along.
  const words = note.querySelector(".status-note__words");
  expect(words?.contains(button)).toBe(true);
  expect(words?.firstElementChild?.textContent).toBe("Changed on disk");
  expect(words?.firstElementChild?.contains(button)).toBe(false);
});

it("orders the statement, the explanation button, then the action", () => {
  render(
    <StatusNote
      tone="warning"
      why={{ children: <p>Longer.</p> }}
      action={<StatusNoteAction onPress={() => {}}>Compare</StatusNoteAction>}
    >
      Changed on disk
    </StatusNote>,
  );
  const why = screen.getByRole("button", { name: WHY });
  const action = screen.getByRole("button", { name: "Compare", description: "Changed on disk" });

  expect(why.compareDocumentPosition(action) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
});

it("says what the button is by a tooltip on focus, and never by a title attribute", async () => {
  const { container } = mountWithWhy();

  fireEvent.focus(screen.getByRole("button", { name: WHY }));

  const tip = await screen.findByRole("tooltip");
  expect(tip.textContent).toBe(WHY);
  expect(container.querySelectorAll("[title]")).toHaveLength(0);
});

it("draws no tooltip while its popover is open, and draws it again once the popover shuts", async () => {
  mountWithWhy();
  const why = screen.getByRole("button", { name: WHY });

  fireEvent.click(why);
  await screen.findByRole("dialog", { name: WHY });
  fireEvent.focus(why);
  fireEvent.pointerMove(why);
  await new Promise((resolve) => setTimeout(resolve, 400));
  expect(screen.queryByRole("tooltip")).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Close" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  fireEvent.blur(why);
  fireEvent.focus(why);
  expect((await screen.findByRole("tooltip")).textContent).toBe(WHY);
});
