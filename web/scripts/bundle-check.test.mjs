import { existsSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { checkRules, initialClosure, runBundleCheck, staleGlobs } from "./bundle-check.mjs";

const scriptDir = dirname(fileURLToPath(import.meta.url));
const webDir = resolve(scriptDir, "..");
const rules = JSON.parse(readFileSync(resolve(scriptDir, "bundle-rules.json"), "utf8"));
const XTERM = "node_modules/@xterm/xterm/lib/xterm.mjs";
const PLAN_SHELL = "src/plan/shell.tsx";
const CM_VIEW = "node_modules/@codemirror/view/dist/index.js";
const LEZER_COMMON = "node_modules/@lezer/common/dist/index.js";

// The static shared chunk has no `src`. Terminal and editor chunks load dynamically.
const manifest = {
  "_shared.js": { file: "assets/shared.js", name: "shared", dynamicImports: [XTERM] },
  "index.html": {
    file: "assets/index.js",
    name: "index",
    src: "index.html",
    isEntry: true,
    imports: ["_shared.js"],
  },
  "plan.html": {
    file: "assets/plan.js",
    name: "plan",
    src: "plan.html",
    isEntry: true,
    imports: ["_shared.js"],
    dynamicImports: ["src/plan/editor/edit-mode.tsx"],
  },
  [XTERM]: { file: "assets/xterm.js", name: "xterm", src: XTERM, isDynamicEntry: true },
  "src/plan/editor/edit-mode.tsx": {
    file: "assets/edit-mode.js",
    src: "src/plan/editor/edit-mode.tsx",
    isDynamicEntry: true,
  },
};

const clean = {
  "assets/shared.js": ["node_modules/react/index.js"],
  "assets/index.js": [
    "src/main.tsx",
    "src/components/statistics/plans-table.tsx",
    "src/components/plan-overview/plan-math.ts",
  ],
  "assets/plan.js": [PLAN_SHELL],
  "assets/xterm.js": [
    XTERM,
    "src/components/terminal/terminal-view.tsx",
    "src/components/terminal/history-labels.ts",
  ],
  "assets/edit-mode.js": [
    CM_VIEW,
    LEZER_COMMON,
    "src/plan/editor/codemirror.ts",
    "src/plan/editor/edit-mode.tsx",
    "src/plan/editor/edit-panels.tsx",
    "src/plan/editor/edit-body.tsx",
    "src/plan/run/handoff-dialogs.tsx",
    "src/plan/run/run-dialog.tsx",
    "src/plan/run/abandon-dialog.tsx",
    "src/plan/chat/pressure/pressure-dialog.tsx",
    "src/plan/trace/coverage-page.tsx",
    "src/plan/trace/findings-page.tsx",
  ],
  // The hosted-only chunks: each loads behind its hosted gate, so no entry reaches them statically.
  "assets/hosted.js": [
    "src/plan/comments/hosted-margin.tsx",
    "src/plan/comments/margin-parts.tsx",
    "src/plan/chat/room-content.tsx",
    "src/plan/chat/room-composer.tsx",
    "src/plan/chat/room-transcript.tsx",
    "src/plan/chat/room-controls.tsx",
    "src/plan/reviews/review-summary.tsx",
    "src/plan/reviews/review-panel.tsx",
    "src/plan/reviews/request-picker.tsx",
    "src/plan/reviews/answer-dialog.tsx",
    "src/plan/reviews/commit-changes-dialog.tsx",
    "src/plan/inbox/inbox-place.tsx",
    "src/plan/inbox/document-place.tsx",
    "src/plan/inbox/room-place.tsx",
  ],
};

describe("initial closure", () => {
  it("follows static imports, survives cycles, and skips dynamic imports", () => {
    const files = (key) => initialClosure(manifest, key).map((chunk) => chunk.file);
    expect(files("index.html")).toEqual(["assets/index.js", "assets/shared.js"]);
    expect(files("plan.html")).toEqual(["assets/plan.js", "assets/shared.js"]);
    const shared = { ...manifest["_shared.js"], imports: ["index.html"] };
    expect(initialClosure({ ...manifest, "_shared.js": shared }, "index.html")).toHaveLength(2);
    const plan = { file: "assets/plan.js", dynamicImports: ["_shared.js"] };
    expect(initialClosure({ ...manifest, "plan.html": plan }, "plan.html")).toHaveLength(1);
  });
});

describe("rule checks over a manifest shaped like Vite's", () => {
  it("passes a clean bundle and counts every closure chunk", () => {
    expect(runBundleCheck(manifest, clean, rules)).toEqual({
      violations: [],
      entries: 2,
      chunks: 4,
    });
  });

  it("reports each forbidden module in a shared chunk for every affected entry", () => {
    const modules = { ...clean, "assets/shared.js": [PLAN_SHELL, CM_VIEW, LEZER_COMMON] };
    expect(runBundleCheck(manifest, modules, rules).violations).toEqual([
      `index.html: assets/shared.js contains ${PLAN_SHELL} (matches src/plan/**)`,
      `index.html: assets/shared.js contains ${CM_VIEW} (matches node_modules/@codemirror/**)`,
      `index.html: assets/shared.js contains ${LEZER_COMMON} (matches node_modules/@lezer/**)`,
      `plan.html: assets/shared.js contains ${CM_VIEW} (matches node_modules/@codemirror/**)`,
      `plan.html: assets/shared.js contains ${LEZER_COMMON} (matches node_modules/@lezer/**)`,
    ]);
  });

  it.each(
    Object.entries(rules).flatMap(([entry, { forbidModules }]) =>
      forbidModules.map((glob) => [entry, glob]),
    ),
  )("%s fails when a module matching %s is merged into its entry chunk", (entry, glob) => {
    const { file } = manifest[entry];
    const id = glob.replace("**", "pkg/index.js");
    const modules = { ...clean, [file]: [...clean[file], id] };
    expect(runBundleCheck(manifest, modules, rules).violations).toEqual([
      `${entry}: ${file} contains ${id} (matches ${glob})`,
    ]);
  });

  it("flags a forbidden chunk glob on a statically imported dynamic entry", () => {
    const plan = { ...manifest["plan.html"], imports: ["_shared.js", XTERM] };
    const chunks = initialClosure({ ...manifest, "plan.html": plan }, "plan.html");
    const modules = { ...clean, "assets/xterm.js": [] };
    expect(checkRules("plan.html", chunks, rules["plan.html"], modules)).toEqual([
      "plan.html: assets/xterm.js matches node_modules/@xterm/**",
    ]);
  });

  it.each([
    ["index.html", "assets/cm-view.js"],
    ["index.html", "assets/cm-lang.js"],
    ["plan.html", "assets/cm-view.js"],
    ["plan.html", "assets/cm-lang.js"],
  ])("%s fails when its initial closure holds the editor chunk %s", (entry, file) => {
    const imports = [...manifest[entry].imports, "_editor.js"];
    const withEditor = {
      ...manifest,
      "_editor.js": { file, name: "editor" },
      [entry]: { ...manifest[entry], imports },
    };
    const modules = { ...clean, [file]: [] };
    expect(runBundleCheck(withEditor, modules, rules).violations).toEqual([
      `${entry}: ${file} matches ${file}`,
    ]);
  });

  it("requires module manifest records only for JavaScript chunks", () => {
    const chunks = [{ file: "assets/index.js" }, { file: "assets/style.css" }];
    expect(checkRules("index.html", chunks, rules["index.html"], clean)).toEqual([]);
  });

  it("flags every entry whose closure reaches an unrecorded JavaScript chunk", () => {
    const { "assets/shared.js": _shared, ...modules } = clean;
    expect(runBundleCheck(manifest, modules, rules).violations).toEqual([
      "index.html: modules.json has no entry for assets/shared.js",
      "plan.html: modules.json has no entry for assets/shared.js",
    ]);
  });
});

describe("the check cannot pass vacuously", () => {
  it("fails when an entry is missing from the manifest", () => {
    const { "plan.html": _plan, ...withoutPlan } = manifest;
    expect(() => runBundleCheck(withoutPlan, clean, rules)).toThrow(/missing chunk: plan.html/);
  });

  it("fails when the rules list no entries", () => {
    expect(() => runBundleCheck(manifest, clean, {})).toThrow(/no entries/);
  });

  it.each([{ forbidChunks: ["src/plan/**"] }, { forbidModules: [] }])(
    "fails when an entry has no module globs (%j)",
    (entryRules) => {
      expect(() => runBundleCheck(manifest, clean, { "index.html": entryRules })).toThrow(
        /needs a forbidModules glob/,
      );
    },
  );

  it("fails when an entry's closure holds no JavaScript chunk", () => {
    const styleOnly = { ...manifest, "index.html": { file: "assets/index.css" } };
    expect(() => runBundleCheck(styleOnly, clean, rules)).toThrow(/no JavaScript chunk/);
  });

  it("reports a module glob that matches no module in any chunk", () => {
    const glob = "src/plan/trace/findings-page.tsx";
    const modules = {
      ...clean,
      "assets/edit-mode.js": clean["assets/edit-mode.js"].filter((id) => id !== glob),
    };
    expect(staleGlobs(modules, rules)).toEqual([`plan.html: glob ${glob} matches no module`]);
    expect(runBundleCheck(manifest, modules, rules).violations).toHaveLength(1);
  });
});

describe("bundle-check CLI", () => {
  function writeDist(modules, chunks = manifest) {
    const dist = mkdtempSync(resolve(tmpdir(), "bundle-check-"));
    mkdirSync(resolve(dist, ".vite"));
    writeFileSync(resolve(dist, ".vite/manifest.json"), JSON.stringify(chunks));
    if (modules) writeFileSync(resolve(dist, ".vite/modules.json"), JSON.stringify(modules));
    return dist;
  }
  const run = (dist, cwd) =>
    spawnSync(process.execPath, [resolve(scriptDir, "bundle-check.mjs")], {
      cwd,
      env: { ...process.env, LOOM_BUNDLE_CHECK_DIST: dist },
      encoding: "utf8",
    });
  const outcome = ({ status, stdout, stderr }) => ({ status, stdout, stderr });

  it.skipIf(!existsSync(resolve(webDir, "dist/.vite/manifest.json")))(
    "passes against the committed dist",
    () => {
      const { LOOM_BUNDLE_CHECK_DIST: _override, ...env } = process.env;
      const result = spawnSync(process.execPath, [resolve(scriptDir, "bundle-check.mjs")], {
        cwd: webDir,
        encoding: "utf8",
        env,
      });
      expect(result.stderr).toBe("");
      expect(result.status).toBe(0);
    },
  );

  it("runs identically from the web directory and repository root", () => {
    const dist = writeDist(clean);
    try {
      const web = run(dist, webDir);
      expect(web.status).toBe(0);
      expect(web.stdout).toBe("bundle-check: 2 entries, 4 chunks, ok\n");
      expect(outcome(run(dist, resolve(webDir, "..")))).toEqual(outcome(web));
    } finally {
      rmSync(dist, { recursive: true, force: true });
    }
  });

  it("exits 1 and names the chunk when plan code leaks into the shared chunk", () => {
    const dist = writeDist({ ...clean, "assets/shared.js": [PLAN_SHELL] });
    try {
      const result = run(dist, webDir);
      expect(result.status).toBe(1);
      expect(result.stdout).toBe("");
      expect(result.stderr).toBe(
        `index.html: assets/shared.js contains ${PLAN_SHELL} (matches src/plan/**)\n`,
      );
    } finally {
      rmSync(dist, { recursive: true, force: true });
    }
  });

  it("exits 1 when an entry is missing from the manifest", () => {
    const dist = writeDist(clean, {});
    try {
      const result = run(dist, webDir);
      expect(result.status).toBe(1);
      expect(result.stderr).toContain("manifest is missing chunk: index.html");
    } finally {
      rmSync(dist, { recursive: true, force: true });
    }
  });

  it("exits 1 when modules.json is missing", () => {
    const dist = writeDist(null);
    try {
      const result = run(dist, webDir);
      expect(result.status).toBe(1);
      expect(result.stderr).toContain(resolve(dist, ".vite/modules.json"));
    } finally {
      rmSync(dist, { recursive: true, force: true });
    }
  });
});
