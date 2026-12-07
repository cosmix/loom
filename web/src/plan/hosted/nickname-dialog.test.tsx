import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, expect, it, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import nicknameCheck from "@/plan/api/fixtures/nickname-check.json";
import colours from "@/plan/api/fixtures/presence-colours.json";
import hostedInfo from "@/plan/api/fixtures/server-info-hosted.json";
import { nicknameCheckSchema, serverInfoSchema } from "@/plan/api/schema";
import { nicknameDialogOpenAtom, PersonMenu } from "@/plan/header/person-menu";
import { NICKNAME_CHECK_DELAY_MS } from "@/plan/hosted/nickname-check";
import { NicknameDialog } from "@/plan/hosted/nickname-dialog";
import { assignColour } from "@/plan/live/colour-assign";
import darkTokens from "@/aurora-ui/shared/styles/tokens-dark.css?raw";
import lightTokens from "@/aurora-ui/shared/styles/tokens-light.css?raw";
import { contrast, parseOklch } from "@/aurora-ui/shared/styles/oklch-contrast";
import { hueColour, hueInk } from "@/plan/live/hue";
import { presenceByFeatureAtom, presenceRouteFeatureAtom } from "@/plan/live/presence-atoms";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

function mount(needsNickname: boolean, open = true, withMenu = false) {
  const store = createStore();
  initClient(store);
  store.set(
    serverInfoAtom,
    serverInfoSchema.parse({
      ...hostedInfo,
      hosted: { ...hostedInfo.hosted, open, needs_nickname: needsNickname },
    }),
  );
  render(
    <Provider store={store}>
      {withMenu && <PersonMenu />}
      <NicknameDialog />
    </Provider>,
  );
  return store;
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_requires_a_nickname_and_saves_trimmed_input", async () => {
  const you = {
    ...hostedInfo.you,
    name: "River",
    person: { id: "nick:river", display_name: "River" },
  };
  const fetchMock = vi.fn().mockResolvedValue(Response.json(you));
  vi.stubGlobal("fetch", fetchMock);
  const store = mount(true);

  const dialog = screen.getByRole("dialog", { name: "Choose a nickname" });
  const input = within(dialog).getByRole<HTMLInputElement>("textbox", { name: "Nickname" });
  const save = within(dialog).getByRole<HTMLButtonElement>("button", { name: "Save" });
  expect(input.maxLength).toBe(-1);
  expect(save.getAttribute("aria-disabled")).toBe("true");
  expect(within(dialog).queryByRole("button", { name: "Close" })).toBeNull();
  fireEvent.keyDown(input, { key: "Escape" });
  expect(dialog.isConnected).toBe(true);

  fireEvent.change(input, { target: { value: "  River  " } });
  fireEvent.click(save);

  expect(fetchMock).toHaveBeenCalledWith(
    "/api/nickname",
    expect.objectContaining({ method: "POST", body: '{"nickname":"River"}' }),
  );
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(store.get(youAtom)).toEqual(you);
  expect(store.get(serverInfoAtom)?.hosted?.needs_nickname).toBe(false);
});

it("test_shows_a_bad_nickname_message_and_clears_the_request_after_retry", async () => {
  const message = "Choose another nickname.";
  const you = {
    ...hostedInfo.you,
    name: "River",
    person: { ...hostedInfo.you.person, display_name: "River" },
  };
  const saves = vi
    .fn()
    .mockResolvedValueOnce(Response.json({ error: "bad_nickname", message }, { status: 400 }))
    .mockResolvedValueOnce(Response.json(you));
  // The name check the field makes while typing is answered apart from the saves.
  const fetchMock = vi.fn((_path: string, init?: RequestInit) =>
    init?.method === "POST" ? saves() : Promise.resolve(Response.json({ name: "River" })),
  );
  vi.stubGlobal("fetch", fetchMock);
  const store = mount(false);
  act(() => store.set(nicknameDialogOpenAtom, true));

  const input = screen.getByRole<HTMLInputElement>("textbox", { name: "Nickname" });
  expect(input.value).toBe(hostedInfo.you.person.display_name);
  fireEvent.change(input, { target: { value: "River" } });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));

  expect((await screen.findByRole("alert")).textContent).toBe(message);
  expect(input.value).toBe("River");
  expect(store.get(nicknameDialogOpenAtom)).toBe(true);
  expect(store.get(youAtom)).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(store.get(nicknameDialogOpenAtom)).toBe(false);
  expect(store.get(youAtom)).toEqual(you);
});

it("test_resets_the_menu_request_on_dismissal", () => {
  const store = mount(false);
  act(() => store.set(nicknameDialogOpenAtom, true));
  fireEvent.click(screen.getByRole("button", { name: "Close" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(store.get(nicknameDialogOpenAtom)).toBe(false);
});

it("test_ignores_nickname_requests_when_a_provider_is_configured", () => {
  const store = mount(false, false);
  act(() => store.set(nicknameDialogOpenAtom, true));
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("test_preview_follows_the_field_and_save_waits_for_a_valid_nickname", () => {
  mount(true);
  const dialog = within(screen.getByRole("dialog", { name: "Choose a nickname" }));
  const input = dialog.getByRole<HTMLInputElement>("textbox", { name: "Nickname" });
  const save = dialog.getByRole<HTMLButtonElement>("button", { name: "Save" });
  expect(input.getAttribute("aria-describedby")).toBeTruthy();
  expect(document.getElementById(input.getAttribute("aria-describedby")!)?.textContent).toContain(
    "1 to 32 characters.",
  );
  expect(dialog.getByText("Your nickname")).toBeTruthy();

  fireEvent.change(input, { target: { value: "   " } });
  expect(save.getAttribute("aria-disabled")).toBe("true");

  fireEvent.change(input, { target: { value: "  River Reader " } });
  expect(save.getAttribute("aria-disabled")).toBeNull();
  expect(dialog.getByText("River Reader")).toBeTruthy();
  expect(dialog.getByText("12/32")).toBeTruthy();

  fireEvent.change(input, { target: { value: "x".repeat(33) } });
  expect(save.getAttribute("aria-disabled")).toBe("true");
});

it("test_a_blocked_save_stays_focusable_is_described_by_the_rule_and_posts_nothing", () => {
  const fetchMock = vi.fn();
  vi.stubGlobal("fetch", fetchMock);
  mount(true);
  const dialog = within(screen.getByRole("dialog", { name: "Choose a nickname" }));
  const save = dialog.getByRole<HTMLButtonElement>("button", { name: "Save" });

  expect(save.hasAttribute("disabled")).toBe(false);
  expect(document.getElementById(save.getAttribute("aria-describedby")!)?.textContent).toContain(
    "1 to 32 characters.",
  );
  fireEvent.click(save);
  fireEvent.submit(save.closest("form")!);
  expect(fetchMock).not.toHaveBeenCalled();
});

it("test_required_prompt_offers_one_field_and_one_button", () => {
  mount(true);
  const dialog = within(screen.getByRole("dialog", { name: /nickname/i }));
  // The open-planner journey fills the only textbox and presses the only button.
  expect(dialog.getAllByRole("textbox")).toHaveLength(1);
  expect(dialog.getAllByRole("button")).toHaveLength(1);
});

it("test_counts_characters_of_the_trimmed_name_not_utf16_units", () => {
  mount(true);
  const dialog = within(screen.getByRole("dialog", { name: "Choose a nickname" }));
  const input = dialog.getByRole<HTMLInputElement>("textbox", { name: "Nickname" });
  const save = dialog.getByRole<HTMLButtonElement>("button", { name: "Save" });

  // 32 emoji are 64 UTF-16 units and the surrounding spaces do not count: still a valid name.
  fireEvent.change(input, { target: { value: ` ${"\u{1F600}".repeat(32)} ` } });
  expect(input.value.length).toBe(66);
  expect(save.getAttribute("aria-disabled")).toBeNull();
  expect(dialog.getByText("32/32")).toBeTruthy();

  fireEvent.change(input, { target: { value: "\u{1F600}".repeat(33) } });
  expect(save.getAttribute("aria-disabled")).toBe("true");
  expect(dialog.getByText("33/32").getAttribute("data-over")).toBe("true");
  const rule = document.getElementById(save.getAttribute("aria-describedby")!);
  expect(rule?.textContent).toContain("1 to 32 characters.");
});

async function openFromAccountMenu() {
  const store = mount(false, true, true);
  const trigger = screen.getByRole("button", { name: /, Account menu$/ });
  act(() => trigger.focus());
  fireEvent.click(trigger);
  const account = await screen.findByRole("dialog", { name: "Account" });
  fireEvent.click(within(account).getByRole("button", { name: "Change nickname" }));
  const dialog = await screen.findByRole("dialog", { name: "Change nickname" });
  return { store, trigger, dialog };
}

it("test_escape_returns_focus_to_the_account_menu_trigger", async () => {
  const { trigger, dialog } = await openFromAccountMenu();
  fireEvent.keyDown(within(dialog).getByRole("textbox"), { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(trigger));
});

it("test_save_returns_focus_to_the_account_menu_trigger", async () => {
  const you = {
    ...hostedInfo.you,
    person: { ...hostedInfo.you.person, display_name: "River" },
  };
  vi.stubGlobal("fetch", vi.fn().mockResolvedValue(Response.json(you)));
  const { trigger, dialog } = await openFromAccountMenu();
  fireEvent.change(within(dialog).getByRole("textbox"), { target: { value: "River" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(trigger));
});

const OWN = "visitor-1";

function rosterEntry(person: string, colour: { hue: number; l?: number; c?: number }, name = "") {
  return {
    person,
    colour,
    location: { kind: "page" as const, label: "Plan" },
    away: false,
    name,
    role: "editor" as const,
    slot: 1,
    sharing: true,
    claude: false,
  };
}

/** A tab in feature `f` with the given colours held by others, and the visitor not yet named. */
function mountInFeature(others: readonly { hue: number; l: number; c: number }[]) {
  const store = mount(true);
  act(() => {
    store.set(youAtom, { ...hostedInfo.you, person: { id: OWN, display_name: "" } });
    store.set(presenceRouteFeatureAtom, "f");
    store.set(
      presenceByFeatureAtom,
      new Map([["f", others.map((colour, at) => rosterEntry(`other-${at}`, colour))]]),
    );
  });
  const dialog = within(screen.getByRole("dialog", { name: "Choose a nickname" }));
  return {
    store,
    dialog,
    input: dialog.getByRole<HTMLInputElement>("textbox", { name: "Nickname" }),
  };
}

function ring(root: HTMLElement) {
  const avatar = root.querySelector<HTMLElement>(".nickname-preview .live-presence-avatar")!;
  return {
    colour: avatar.style.getPropertyValue("--presence-avatar-colour"),
    ink: avatar.style.getPropertyValue("--presence-avatar-ink"),
    filled: avatar.hasAttribute("data-filled"),
    initials: avatar.textContent,
    hidden: avatar.getAttribute("aria-hidden"),
  };
}

it("test_the_preview_ring_takes_the_colour_of_the_typed_name_and_neutral_when_empty", () => {
  const { input } = mountInFeature([]);
  const dialog = screen.getByRole("dialog");
  expect(ring(dialog)).toEqual({
    colour: "var(--muted-foreground)",
    ink: "",
    filled: false,
    initials: "?",
    hidden: "true",
  });

  fireEvent.change(input, { target: { value: "Ada" } });
  expect(ring(dialog)).toMatchObject({ colour: hueColour({ hue: 163 }), initials: "A" });
  fireEvent.change(input, { target: { value: "  ADA " } });
  expect(ring(dialog).colour).toBe(hueColour({ hue: 163 }));
  fireEvent.change(input, { target: { value: "Bo Lee" } });
  expect(ring(dialog)).toMatchObject({ colour: hueColour({ hue: 288 }), initials: "BL" });
  fireEvent.change(input, { target: { value: "   " } });
  expect(ring(dialog)).toMatchObject({ colour: "var(--muted-foreground)", initials: "?" });
});

it("test_the_preview_face_is_filled_with_the_typed_names_colour_and_ink", () => {
  const { input } = mountInFeature([]);
  const dialog = screen.getByRole("dialog");
  fireEvent.change(input, { target: { value: "Ada" } });
  expect(ring(dialog)).toMatchObject({
    filled: true,
    colour: hueColour({ hue: 163 }),
    ink: hueInk({ hue: 163 }),
  });
  fireEvent.change(input, { target: { value: "Bo Lee" } });
  expect(ring(dialog)).toMatchObject({
    filled: true,
    colour: hueColour({ hue: 288 }),
    ink: hueInk({ hue: 288 }),
  });
  fireEvent.change(input, { target: { value: "" } });
  expect(ring(dialog)).toMatchObject({ filled: false, ink: "" });
});

/** `var(--name)` in a colour string, resolved from a token file (the shared rule is declared first). */
function resolve(colour: string, tokens: string): string {
  return colour.replace(/var\(--([\w-]+)\)/g, (_, name: string) => {
    const value = tokens.match(new RegExp(`--${name}:\\s*([\\d.]+);`))?.[1];
    if (!value) throw new Error(`--${name} is not declared`);
    return value;
  });
}

it.each([
  ["light", lightTokens],
  ["dark", darkTokens],
])(
  "test_the_preview_ink_reads_on_every_colour_the_assigner_can_give_in_%s_themes",
  (name, tokens) => {
    let worst = { ratio: Infinity, at: "" };
    for (let hue = 0; hue < 360; hue += 1) {
      for (const l of [0, 1, 2]) {
        for (const c of [0, 1]) {
          const colour = { hue, l, c };
          const ratio = contrast(
            parseOklch(resolve(hueInk(colour), tokens)),
            parseOklch(resolve(hueColour(colour), tokens)),
          );
          if (ratio < worst.ratio) worst = { ratio, at: `hue ${hue} l ${l} c ${c}` };
        }
      }
    }
    expect(worst.ratio, `${name} themes, worst at ${worst.at}`).toBeGreaterThanOrEqual(4.5);
  },
);

it("test_the_preview_colour_is_the_roster_colour_the_server_assigns_in_the_fixture", () => {
  for (const { name, present, colour } of colours.cases.filter((c) => c.present.length > 0)) {
    const { input } = mountInFeature(present);
    fireEvent.change(input, { target: { value: name } });
    expect(ring(screen.getByRole("dialog")).colour, name).toBe(hueColour(colour));
    cleanup();
  }
});

it("test_the_preview_is_the_roster_colour_after_saving", async () => {
  const present = [
    { hue: 233, l: 1, c: 1 },
    { hue: 240, l: 1, c: 1 },
  ];
  const saved = { ...hostedInfo.you, person: { id: OWN, display_name: "River" } };
  vi.stubGlobal("fetch", vi.fn().mockResolvedValue(Response.json(saved)));
  const { store, input } = mountInFeature(present);
  fireEvent.change(input, { target: { value: " River " } });
  const previewed = ring(screen.getByRole("dialog")).colour;
  expect(previewed).toBe(hueColour(assignColour(present, "River")));
  // River hashes next to both others, so the roster moves it off its hashed hue.
  expect(previewed).not.toBe(hueColour({ hue: 233 }));

  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  // The server answers the saved name with the colour assigned among the others.
  const roster = [
    ...present.map((c, at) => rosterEntry(`other-${at}`, c)),
    rosterEntry(OWN, assignColour(present, "River"), "River"),
  ];
  act(() => store.set(presenceByFeatureAtom, new Map([["f", roster]])));
  expect(hueColour(roster[2]!.colour)).toBe(previewed);
});

it("test_renaming_to_the_same_name_in_other_case_keeps_the_colour_the_roster_holds", () => {
  const store = mount(false);
  const held = { hue: 12, l: 2, c: 0 };
  act(() => {
    store.set(youAtom, { ...hostedInfo.you, person: { id: OWN, display_name: "River" } });
    store.set(presenceRouteFeatureAtom, "f");
    store.set(presenceByFeatureAtom, new Map([["f", [rosterEntry(OWN, held, "River")]]]));
    store.set(nicknameDialogOpenAtom, true);
  });
  const dialog = screen.getByRole("dialog", { name: "Change nickname" });
  const input = within(dialog).getByRole<HTMLInputElement>("textbox", { name: "Nickname" });
  expect(ring(dialog).colour).toBe(hueColour(held));
  fireEvent.change(input, { target: { value: " river" } });
  expect(ring(dialog).colour).toBe(hueColour(held));
  fireEvent.change(input, { target: { value: "Rivers" } });
  expect(ring(dialog).colour).toBe(hueColour(assignColour([], "Rivers")));
});

it("test_the_preview_announces_nothing_while_typing", () => {
  const { input } = mountInFeature([]);
  const dialog = screen.getByRole("dialog");
  fireEvent.change(input, { target: { value: "Ada" } });
  expect(dialog.querySelectorAll("[aria-live], [role=status], [role=alert]")).toHaveLength(0);
  expect(
    dialog.querySelector(".nickname-preview .live-presence-avatar")?.getAttribute("aria-hidden"),
  ).toBe("true");
});

/** A server where `held` names belong to others: the check and the save number a held name. */
function serverHolding(held: readonly string[]) {
  const stored = (name: string) => {
    const keys = new Set(held.map((n) => n.toLowerCase()));
    if (!keys.has(name.toLowerCase())) return name;
    let number = 2;
    while (keys.has(`${name} ${number}`.toLowerCase())) number += 1;
    return `${name} ${number}`;
  };
  const fetchMock = vi.fn((path: string, init?: RequestInit) => {
    if (init?.method === "POST") {
      const { nickname } = JSON.parse(String(init.body)) as { nickname: string };
      const name = stored(nickname);
      return Promise.resolve(
        Response.json({ ...hostedInfo.you, name, person: { id: OWN, display_name: name } }),
      );
    }
    const asked = new URL(path, "http://planner.test").searchParams.get("name") ?? "";
    return Promise.resolve(Response.json({ name: stored(asked) }));
  });
  vi.stubGlobal("fetch", fetchMock);
  return fetchMock;
}

it("test_a_held_name_shows_the_numbered_name_you_will_appear_as_in_its_colour", async () => {
  const fetchMock = serverHolding(["Ada", "Bo", "Cy"]);
  const { store, input } = mountInFeature([]);
  const dialog = screen.getByRole("dialog");
  fireEvent.change(input, { target: { value: " Ada " } });

  const note = await screen.findByText("Ada is taken here. You will appear as Ada 2.");
  expect(fetchMock).toHaveBeenCalledWith(
    "/api/nickname?name=Ada",
    expect.objectContaining({ method: "GET" }),
  );
  expect(input.getAttribute("aria-describedby")?.split(" ")).toContain(note.id);
  expect(within(dialog).getByText("Ada 2")).toBeTruthy();
  // The colour previewed is the numbered name's, which hashes apart from the bare name's.
  const numbered = hueColour(assignColour([], "Ada 2"));
  expect(numbered).not.toBe(hueColour({ hue: 163 }));
  expect(ring(dialog).colour).toBe(numbered);

  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(fetchMock).toHaveBeenCalledWith(
    "/api/nickname",
    expect.objectContaining({ body: '{"nickname":"Ada"}' }),
  );
  expect(store.get(youAtom)?.person?.display_name).toBe("Ada 2");
});

it("test_a_free_name_shows_no_taken_line_and_the_preview_follows_the_newest_answer", async () => {
  serverHolding(["Ada"]);
  const { input } = mountInFeature([]);
  const dialog = screen.getByRole("dialog");
  fireEvent.change(input, { target: { value: "Ada" } });
  await screen.findByText("Ada is taken here. You will appear as Ada 2.");
  fireEvent.change(input, { target: { value: "Ana" } });
  expect(within(dialog).queryByText(/is taken here/)).toBeNull();
  expect(within(dialog).getByText("Ana")).toBeTruthy();
  await new Promise((resolve) => setTimeout(resolve, NICKNAME_CHECK_DELAY_MS + 50));
  expect(within(dialog).queryByText(/is taken here/)).toBeNull();
  expect(ring(dialog).colour).toBe(hueColour(assignColour([], "Ana")));
});

it("test_an_older_answer_that_arrives_after_newer_typing_is_never_shown", async () => {
  const answers = new Map<string, (response: Response) => void>();
  vi.stubGlobal(
    "fetch",
    vi.fn((path: string) => {
      const asked = new URL(path, "http://planner.test").searchParams.get("name") ?? "";
      return new Promise<Response>((resolve) => answers.set(asked, resolve));
    }),
  );
  const { input } = mountInFeature([]);
  const dialog = screen.getByRole("dialog");
  fireEvent.change(input, { target: { value: "Ada" } });
  await waitFor(() => expect(answers.has("Ada")).toBe(true));
  fireEvent.change(input, { target: { value: "Ana" } });
  await waitFor(() => expect(answers.has("Ana")).toBe(true));

  // The check for "Ada" answers last, after the field already holds "Ana".
  answers.get("Ana")!(Response.json({ name: "Ana" }));
  answers.get("Ada")!(Response.json({ name: "Ada 2" }));
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(within(dialog).queryByText(/is taken here/)).toBeNull();
  expect(within(dialog).queryByText("Ada 2")).toBeNull();
  expect(within(dialog).getByText("Ana")).toBeTruthy();
  expect(ring(dialog).colour).toBe(hueColour(assignColour([], "Ana")));
});

it("test_your_own_name_is_never_checked_and_never_numbered", async () => {
  const fetchMock = serverHolding(["River"]);
  const store = mount(false);
  act(() => {
    store.set(youAtom, { ...hostedInfo.you, person: { id: OWN, display_name: "River" } });
    store.set(nicknameDialogOpenAtom, true);
  });
  const dialog = screen.getByRole("dialog", { name: "Change nickname" });
  fireEvent.change(within(dialog).getByRole("textbox"), { target: { value: " river " } });
  await new Promise((resolve) => setTimeout(resolve, NICKNAME_CHECK_DELAY_MS + 50));
  expect(fetchMock).not.toHaveBeenCalled();
  expect(within(dialog).queryByText(/is taken here/)).toBeNull();
});

it("test_the_check_fixture_the_server_answers_parses", () => {
  // The server's test answers this fixture for a held name (server_info/tests.rs).
  expect(nicknameCheckSchema.parse(nicknameCheck)).toEqual({ name: "Ada 2" });
});
