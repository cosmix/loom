import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { ConfigClient, ConfigWrite, WriteResult } from "@/api/config";
import { applyWrite, entry, fakeClient, renderAt, row, snapshot } from "@/test/settings-kit";

afterEach(cleanup);

const NAME = "guard.sensitive_files_extra";
const LABEL = "sensitive_files_extra at user scope";

function withList(value = "") {
  const data = snapshot();
  data.entries.push(
    entry({
      name: NAME,
      kind: { type: "list" },
      default: "",
      user: { value, set: value !== "" },
      effective: { value, source: value === "" ? "default" : "user" },
    }),
  );
  return data;
}

async function open(client: ConfigClient) {
  renderAt("?settings=1", client);
  return screen.findByRole("textbox", { name: `add to ${LABEL}` });
}

const items = () =>
  within(screen.queryByRole("list", { name: LABEL }) ?? document.createElement("ul"))
    .queryAllByRole("listitem")
    .map((item) => item.textContent);

const type = (field: HTMLElement, text: string) => {
  fireEvent.change(field, { target: { value: text } });
  fireEvent.keyDown(field, { key: "Enter" });
};

const paste = (field: HTMLElement, text: string) =>
  fireEvent.paste(field, { clipboardData: { getData: () => text } });

const removeButton = (name: string) =>
  screen.getByRole("button", { name: `remove ${name} from ${LABEL}` });

describe("list control", () => {
  it("says what empty means and that the built-in names are covered", async () => {
    await open(fakeClient(withList()).client);

    expect(screen.getByText(/nothing added; built-in names/)).toBeTruthy();
    expect(screen.getByText(/are covered without any entry/)).toBeTruthy();
    expect(screen.getByText("sensitive files")).toBeTruthy();
    expect(within(row("sensitive_files_extra")).getByText("User-only keys")).toBeTruthy();
  });

  it("adds an entry on Enter and keeps the field focused and empty", async () => {
    const { client, writes } = fakeClient(withList("secrets/"));
    const field = await open(client);
    field.focus();

    type(field, "  *.sql.gz ");

    expect(writes).toEqual([{ scope: "user", name: NAME, value: "secrets/, *.sql.gz" }]);
    await waitFor(() => expect(screen.getByText("saved")).toBeTruthy());
    expect(items()).toEqual(["secrets/", "*.sql.gz"]);
    expect(field).toHaveProperty("value", "");
    expect(document.activeElement).toBe(field);
  });

  it("adds several from a comma or newline paste, dropping blanks and duplicates", async () => {
    const { client, writes } = fakeClient(withList("a"));
    const field = await open(client);

    paste(field, "b,\n\na\r\n c , b,");

    expect(writes).toEqual([{ scope: "user", name: NAME, value: "a, b, c" }]);
    await waitFor(() => expect(items()).toEqual(["a", "b", "c"]));
  });

  it("writes nothing for a blank or a duplicate entry", async () => {
    const { client, writes } = fakeClient(withList("a"));
    const field = await open(client);

    type(field, "   ");
    type(field, "a");

    expect(writes).toEqual([]);
    expect(field).toHaveProperty("value", "");
  });

  it("removes one entry and moves focus to its neighbour, then the field", async () => {
    const { client, writes } = fakeClient(withList("a, b"));
    const field = await open(client);

    fireEvent.click(removeButton("a"));
    expect(document.activeElement).toBe(removeButton("b"));
    await waitFor(() => expect(screen.getByText("saved")).toBeTruthy());

    fireEvent.click(removeButton("b"));

    expect(writes.map((write) => write.value)).toEqual(["b", null]);
    expect(document.activeElement).toBe(field);
    await waitFor(() => expect(screen.getByText("cleared")).toBeTruthy());
  });

  it("offers no one-click clear of the whole list", async () => {
    await open(fakeClient(withList("a, b")).client);

    expect(
      screen.queryByRole("button", { name: `clear sensitive_files_extra at user scope` }),
    ).toBeNull();
  });

  it("keeps the typed text and the saved entries when the server refuses", async () => {
    const message = `${NAME}: braces are not supported`;
    const field = await open(fakeClient(withList("a"), message).client);
    field.focus();

    type(field, "{x}");

    expect((await screen.findByRole("alert")).textContent).toBe(message);
    expect(items()).toEqual(["a"]);
    expect(field).toHaveProperty("value", "{x}");
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(field.getAttribute("aria-describedby")).toBe(screen.getByRole("alert").id);
  });

  it.each([
    ["", "*.{pem,key},id.{pem,key}"],
    ["test", "{dev,test,prod}.env"],
  ])("puts refused text back exactly (saved: %j, typed: %s)", async (saved, text) => {
    const field = await open(fakeClient(withList(saved), "no braces").client);

    type(field, text);

    await screen.findByRole("alert");
    expect(field).toHaveProperty("value", text);
  });

  it("does not resend refused text when the field is left", async () => {
    const { client, writes } = fakeClient(withList(), "no");
    const field = await open(client);
    type(field, "{x}");
    await screen.findByRole("alert");

    fireEvent.focus(field);
    fireEvent.blur(field);

    expect(writes).toHaveLength(1);
  });

  it("commits typed text on leaving the field, and drops it on Escape", async () => {
    const { client, writes } = fakeClient(withList());
    const field = await open(client);

    fireEvent.change(field, { target: { value: "dropped" } });
    fireEvent.keyDown(field, { key: "Escape" });
    expect(field).toHaveProperty("value", "");
    expect(screen.getByRole("dialog")).toBeTruthy();

    fireEvent.change(field, { target: { value: "kept" } });
    fireEvent.blur(field);

    expect(writes.map((write) => write.value)).toEqual(["kept"]);
  });

  it("sends quick successive edits in order, each built on the last", async () => {
    const data = withList("a");
    const sent: { request: ConfigWrite; resolve: (result: WriteResult) => void }[] = [];
    const field = await open({
      load: async () => structuredClone(data),
      write: (_csrf, request) => new Promise((resolve) => sent.push({ request, resolve })),
    });
    const answer = (index: number) =>
      act(async () =>
        sent[index].resolve({ ok: true, entry: applyWrite(data, sent[index].request) }),
      );

    type(field, "b");
    type(field, "c");
    fireEvent.click(removeButton("a"));
    expect(items()).toEqual(["b", "c"]);
    expect(sent).toHaveLength(1);

    await answer(0);
    await answer(1);
    await answer(2);

    expect(sent.map((s) => s.request.value)).toEqual(["a, b", "a, b, c", "b, c"]);
    expect(items()).toEqual(["b", "c"]);
    expect(screen.getByText("saved")).toBeTruthy();
  });
});
