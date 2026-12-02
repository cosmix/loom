import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai/react";
import { createStore } from "jotai/vanilla";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { NamePrompt, useResendStoredName } from "@/plan/header/name-prompt";
import { planSocketAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

const NAME_KEY = "loom-plan-name";

function fakeSocket() {
  const fake = fakePlanSocket();
  const subscribe = vi.spyOn(fake.socket, "subscribe");
  const store = createStore();
  store.set(planSocketAtom, fake.socket);
  return { store, send: fake.send, subscribe, receive: fake.receive };
}

function Resender() {
  useResendStoredName();
  return null;
}

beforeEach(() => window.localStorage.clear());
afterEach(cleanup);

describe("useResendStoredName", () => {
  it("re-sends the stored name on every hello", () => {
    window.localStorage.setItem(NAME_KEY, "Ada");
    const { store, send, subscribe, receive } = fakeSocket();
    render(
      <Provider store={store}>
        <Resender />
      </Provider>,
    );
    expect(subscribe).toHaveBeenCalledWith("hello", expect.any(Function));
    receive({ type: "hello" });
    receive({ type: "hello" });
    expect(send).toHaveBeenCalledTimes(2);
    expect(send).toHaveBeenCalledWith({ type: "set_name", name: "Ada" });
  });

  it("sends nothing when no name is stored", () => {
    const { store, send, receive } = fakeSocket();
    render(
      <Provider store={store}>
        <Resender />
      </Provider>,
    );
    receive({ type: "hello" });
    expect(send).not.toHaveBeenCalled();
  });
});

describe("NamePrompt", () => {
  it("sends set_name and stores the trimmed name on save", () => {
    const { store, send } = fakeSocket();
    render(
      <Provider store={store}>
        <NamePrompt />
      </Provider>,
    );
    fireEvent.change(screen.getByLabelText("Your name"), { target: { value: "  Grace  " } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(send).toHaveBeenCalledWith({ type: "set_name", name: "Grace" });
    expect(window.localStorage.getItem(NAME_KEY)).toBe("Grace");
    expect(screen.queryByLabelText("Your name")).toBeNull();
  });

  it("caps the field at the 32 characters the server keeps", () => {
    const { store } = fakeSocket();
    render(
      <Provider store={store}>
        <NamePrompt />
      </Provider>,
    );
    expect(screen.getByLabelText("Your name").getAttribute("maxlength")).toBe("32");
  });
});
