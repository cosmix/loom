import { describe, expect, it } from "vitest";

import { configResponseSchema, type ConfigEntry } from "@/api/config";
import fixtureJson from "@/api/fixtures/config.json";
import {
  effectiveLane,
  displayValue,
  fieldOf,
  filterSections,
  formatValue,
  laneState,
  rowEntries,
  rowLabel,
  sectionRows,
  statusFor,
  type PairRow,
  type WriteStatus,
} from "@/components/settings-model";

const fixture = configResponseSchema.parse(fixtureJson);

describe("sectionRows", () => {
  const sections = sectionRows(fixture.entries);

  it("groups the fixture into eight sections in registry order", () => {
    expect(sections.map((s) => s.section)).toEqual([
      "update",
      "context",
      "pressure",
      "models",
      "plan",
      "docs",
      "native",
      "ceilings",
    ]);
  });

  it("keeps update and context as single rows, sized as expected", () => {
    expect(sections[0]?.rows).toHaveLength(2);
    expect(sections[0]?.rows.every((row) => row.kind === "single")).toBe(true);
    expect(sections[1]?.rows).toHaveLength(1);
  });

  it("pairs pressure into four rows labelled claude, codex, agy, address with their captions, then the rounds and step-timeout keys", () => {
    const pressure = sections[2];
    expect(pressure?.rows).toHaveLength(6);
    for (const index of [4, 5]) {
      expect(pressure?.rows[index]?.kind).toBe("single");
    }
    const pairs = (pressure?.rows ?? []).slice(0, 4) as PairRow[];
    expect(pairs.map((row) => row.label)).toEqual(["claude", "codex", "agy", "address"]);
    expect(pairs.map((row) => row.caption)).toEqual([
      "/pressure, Claude",
      "$pressure, Codex",
      "agy review",
      "/address reconciliation",
    ]);
    expect(pressure?.caption).toBe("who runs each step of loom pressure");
  });

  it("pairs models into nine rows plus a single follow-up model row and a single standard reviewer row", () => {
    const models = sections[3];
    expect(models?.rows).toHaveLength(11);
    expect(models?.rows.map((row) => rowLabel(row))).toEqual([
      "standard",
      "knowledge",
      "knowledge_distill",
      "integration_verify",
      "code_reviewer",
      "code_reviewer_followup_model",
      "contract_writer",
      "adjudication",
      "adjudication_edit",
      "merge",
      "standard_code_reviewer_model",
    ]);
    expect(models?.rows[5]?.kind).toBe("single");
    expect(models?.rows[10]?.kind).toBe("single");
    expect(models?.caption).toBe("model and effort for each kind of session a stage runs");
  });

  it("pairs plan into eight rows", () => {
    const plan = sections[4];
    expect(plan?.rows).toHaveLength(8);
    expect(plan?.rows.map((row) => rowLabel(row))).toEqual([
      "document_summary",
      "overview",
      "summary_backend",
      "summary_codex",
      "spec_authoring",
      "plan_authoring",
      "sandbox",
      "findings_sort",
    ]);
  });

  it("projectAllowed matches whether any entry in the section scopes to project", () => {
    const want = sections.map((section) => ({
      section: section.section,
      projectAllowed: fixture.entries.some(
        (entry) => entry.name.startsWith(`${section.section}.`) && entry.scopes.includes("project"),
      ),
    }));
    expect(sections.map((s) => ({ section: s.section, projectAllowed: s.projectAllowed }))).toEqual(
      want,
    );
    expect(sections.find((s) => s.section === "update")?.projectAllowed).toBe(false);
    expect(sections.find((s) => s.section === "native")?.projectAllowed).toBe(false);
  });

  it("a lone half of a pair stays a single row", () => {
    const lonely: ConfigEntry = {
      name: "made_up.foo_model",
      help: "",
      kind: { type: "enum", variants: ["a"] },
      scopes: ["user"],
      default: "a",
      user: { value: "a", set: false },
      project: null,
      effective: { value: "a", source: "default" },
    };
    const rows = sectionRows([lonely]);
    expect(rows).toHaveLength(1);
    expect(rows[0]?.rows).toEqual([{ kind: "single", entry: lonely }]);
  });

  it("titles a section from SECTION_TITLES, else from its prefix", () => {
    expect(sections.find((s) => s.section === "models")?.title).toBe("stage sessions");
    expect(sections.find((s) => s.section === "context")?.title).toBe("context");
  });

  it("shows each run ceiling as a separate project setting", () => {
    const ceilings = sections.find((s) => s.section === "ceilings");
    expect(ceilings?.title).toBe("run ceilings");
    expect(ceilings?.caption).toBe(
      "limits on what runs at once, and how long jobs waited for a slot",
    );
    expect(ceilings?.projectAllowed).toBe(true);
    expect(ceilings?.rows).toHaveLength(6);
    expect(ceilings?.rows.every((row) => row.kind === "single")).toBe(true);
    expect(ceilings?.rows.flatMap(rowEntries).map((e) => e.name)).toEqual([
      "ceilings.max_parallel",
      "ceilings.claude_workers",
      "ceilings.codex_workers",
      "ceilings.agy_workers",
      "ceilings.shift_percent",
      "ceilings.check_commands",
    ]);
  });

  it("shows two user-only subagent settings", () => {
    const native = sections.find((s) => s.section === "native");
    expect(native?.rows).toHaveLength(2);
    expect(native?.rows.flatMap(rowEntries).map((e) => e.name)).toEqual([
      "native.codex_subagents",
      "native.agy_subagents",
    ]);
  });
});

describe("laneState / effectiveLane", () => {
  const entry = fixture.entries.find((e) => e.name === "context.ceiling_tokens");
  if (!entry) throw new Error("fixture missing context.ceiling_tokens");

  it("builtin is readonly and not effective", () => {
    const state = laneState(entry, "builtin");
    expect(state).toEqual({
      lane: "builtin",
      value: entry.default,
      provenance: "readonly",
      effective: false,
    });
  });

  it("user is inherited (not set) and not effective", () => {
    const state = laneState(entry, "user");
    expect(state.provenance).toBe("inherited");
    expect(state.effective).toBe(false);
    expect(state.value).toBe(entry.user.value);
  });

  it("project is set and effective, matching the fixture's project value", () => {
    const state = laneState(entry, "project");
    expect(state.provenance).toBe("set");
    expect(state.effective).toBe(true);
    expect(state.value).toBe(entry.project?.value ?? null);
    expect(entry.project?.value).toBe(900000);
  });

  it("effectiveLane agrees with the project lane's effective flag", () => {
    expect(effectiveLane(entry)).toBe("project");
  });
});

describe("filterSections", () => {
  const sections = sectionRows(fixture.entries);

  it("empty query returns the same array reference", () => {
    expect(filterSections(sections, "")).toBe(sections);
  });

  it("keeps the models section for its title and for its prefix", () => {
    for (const query of ["stage sessions", "models"]) {
      expect(filterSections(sections, query).map((s) => s.section)).toContain("models");
    }
  });

  it("a nonsense query returns no sections", () => {
    expect(filterSections(sections, "zzzznomatch")).toEqual([]);
  });

  it("'sonnet' keeps exactly the rows whose entries mention sonnet", () => {
    // Independently derived from the fixture, over the haystack fields the
    // spec names (name/help/default/user/project/effective values), not by
    // re-deriving `rowHaystack` itself.
    const wantLabels = sections
      .flatMap((section) => section.rows)
      .filter((row) =>
        rowEntries(row).some(
          (e) =>
            e.name.includes("sonnet") ||
            e.help.toLowerCase().includes("sonnet") ||
            e.default === "sonnet" ||
            e.user.value === "sonnet" ||
            e.project?.value === "sonnet" ||
            e.effective.value === "sonnet",
        ),
      )
      .map((row) => rowLabel(row));

    const filtered = filterSections(sections, "sonnet");
    const gotLabels = filtered.flatMap((section) => section.rows.map((row) => rowLabel(row)));
    expect(gotLabels).toEqual(wantLabels);
    expect(gotLabels.length).toBeGreaterThan(0);
  });

  it("matching is case-insensitive", () => {
    expect(filterSections(sections, "SONNET")).toEqual(filterSections(sections, "sonnet"));
  });

  it("'on' matches update.check through displayValue ('on'/'off')", () => {
    const filtered = filterSections(sections, "on");
    const labels = filtered.flatMap((section) => section.rows.map((row) => rowLabel(row)));
    expect(labels).toContain(fieldOf("update.check"));
  });

  it("matches numeric config values", () => {
    const filtered = filterSections(sections, "800000");
    const names = filtered.flatMap((section) =>
      section.rows.flatMap((row) => rowEntries(row).map((entry) => entry.name)),
    );
    expect(names).toContain("context.ceiling_tokens");
  });
});

describe("statusFor", () => {
  const statuses: Record<string, WriteStatus> = {
    "user:models.standard_effort": { phase: "error", message: "bad value" },
  };

  it("returns the stored status for a matching scope and name", () => {
    expect(statusFor(statuses, "user", "models.standard_effort")).toEqual({
      phase: "error",
      message: "bad value",
    });
  });

  it("returns idle for a name with no recorded status", () => {
    expect(statusFor(statuses, "user", "models.standard_model")).toEqual({ phase: "idle" });
  });

  it("returns idle for the same name at the other scope", () => {
    expect(statusFor(statuses, "project", "models.standard_effort")).toEqual({ phase: "idle" });
  });
});

describe("formatValue", () => {
  it("groups a number with commas", () => {
    expect(formatValue({ type: "number" }, 800000)).toBe("800,000");
  });

  it("leaves a mismatched non-number unchanged", () => {
    expect(formatValue({ type: "number" }, "abc")).toBe("abc");
  });

  it("maps bool to on/off", () => {
    expect(formatValue({ type: "bool" }, true)).toBe("on");
    expect(formatValue({ type: "bool" }, false)).toBe("off");
  });

  it("leaves an enum variant unchanged", () => {
    expect(formatValue({ type: "enum", variants: ["sonnet"] }, "sonnet")).toBe("sonnet");
  });

  it("leaves a free-text string entry unchanged", () => {
    const entry: ConfigEntry = {
      name: "made_up.note",
      help: "",
      kind: { type: "string" },
      scopes: ["user"],
      default: "plain text",
      user: { value: "plain text", set: false },
      project: null,
      effective: { value: "plain text", source: "default" },
    };
    expect(formatValue(entry.kind, entry.effective.value)).toBe("plain text");
  });
});

describe("displayValue", () => {
  it("maps a real bool to on/off", () => {
    expect(displayValue({ type: "bool" }, true)).toBe("on");
    expect(displayValue({ type: "bool" }, false)).toBe("off");
  });
});
