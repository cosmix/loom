import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const scriptDir = dirname(fileURLToPath(import.meta.url));

export function initialClosure(manifest, entry) {
  const seen = new Set();
  const visit = (key) => {
    if (seen.has(key)) return;
    const chunk = manifest[key];
    if (!chunk) throw new Error(`manifest is missing chunk: ${key}`);
    seen.add(key);
    for (const imported of chunk.imports ?? []) visit(imported);
  };
  visit(entry);
  return [...seen].map((key) => manifest[key]);
}

function globRegex(glob) {
  let pattern = "^";
  for (let i = 0; i < glob.length; i++) {
    const char = glob[i];
    if (char === "*" && glob[i + 1] === "*") {
      if (glob[i + 2] === "/") {
        pattern += "(?:.*/)?";
        i += 2;
      } else {
        pattern += ".*";
        i++;
      }
    } else if (char === "*") pattern += "[^/]*";
    else if (char === "?") pattern += "[^/]";
    else pattern += char.replace(/[\\^$.*+?()[\]{}|]/g, "\\$&");
  }
  return new RegExp(`${pattern}$`);
}

const SCRIPT = /\.m?js$/;

// Vite writes `src` only for entry and dynamic-entry chunks. Module globs
// also guard code that gets merged into shared chunks.
export function checkRules(entry, chunks, rules, modules) {
  if ((rules.forbidModules ?? []).length === 0) {
    throw new Error(`${entry}: needs a forbidModules glob`);
  }
  const scripts = chunks.filter((chunk) => SCRIPT.test(chunk.file));
  if (scripts.length === 0) throw new Error(`${entry}: no JavaScript chunk in its closure`);
  const violations = [];
  for (const chunk of chunks) {
    for (const rule of rules.forbidChunks ?? []) {
      const pattern = globRegex(rule);
      if (pattern.test(chunk.file) || (chunk.src && pattern.test(chunk.src))) {
        violations.push(`${entry}: ${chunk.file} matches ${rule}`);
      }
    }
  }
  for (const chunk of scripts) {
    const ids = modules[chunk.file];
    if (!ids) {
      violations.push(`${entry}: modules.json has no entry for ${chunk.file}`);
      continue;
    }
    for (const glob of rules.forbidModules) {
      const pattern = globRegex(glob);
      for (const id of ids) {
        if (pattern.test(id)) {
          violations.push(`${entry}: ${chunk.file} contains ${id} (matches ${glob})`);
        }
      }
    }
  }
  return violations;
}

export function staleGlobs(modules, rules) {
  const ids = Object.values(modules).flat();
  const stale = [];
  for (const [entry, entryRules] of Object.entries(rules)) {
    for (const glob of entryRules.forbidModules) {
      const pattern = globRegex(glob);
      if (!ids.some((id) => pattern.test(id))) {
        stale.push(`${entry}: glob ${glob} matches no module`);
      }
    }
  }
  return stale;
}

export function runBundleCheck(manifest, modules, rules) {
  const entries = Object.entries(rules);
  if (entries.length === 0) throw new Error("bundle-rules.json lists no entries");
  const violations = [];
  let chunkCount = 0;
  for (const [entry, entryRules] of entries) {
    const chunks = initialClosure(manifest, entry);
    chunkCount += chunks.length;
    violations.push(...checkRules(entry, chunks, entryRules, modules));
  }
  violations.push(...staleGlobs(modules, rules));
  return { violations, entries: entries.length, chunks: chunkCount };
}

function main() {
  const dist = process.env.LOOM_BUNDLE_CHECK_DIST
    ? resolve(process.env.LOOM_BUNDLE_CHECK_DIST)
    : resolve(scriptDir, "../dist");
  const manifest = JSON.parse(readFileSync(resolve(dist, ".vite/manifest.json"), "utf8"));
  const modulesPath = resolve(dist, ".vite/modules.json");
  let modules;
  try {
    modules = JSON.parse(readFileSync(modulesPath, "utf8"));
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    throw new Error(`${modulesPath} is missing; run bun run build`);
  }
  const rules = JSON.parse(readFileSync(resolve(scriptDir, "bundle-rules.json"), "utf8"));
  const { violations, entries, chunks } = runBundleCheck(manifest, modules, rules);
  if (violations.length) {
    for (const violation of violations) console.error(violation);
    process.exitCode = 1;
  } else console.log(`bundle-check: ${entries} entries, ${chunks} chunks, ok`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  try {
    main();
  } catch (error) {
    console.error(`bundle-check: ${error.message}`);
    process.exitCode = 1;
  }
}
