// Stamps web/dist with a hash of the web build inputs. The Rust test
// loom/tests/web_bundle_fresh.rs recomputes the same hash and fails when
// web/src changed without a rebuild, so a stale bundle cannot ship.
// Keep the input set and hash layout identical to that test.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const webRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");

const EXCLUDED_PREFIXES = ["dist/", "output/", "node_modules/"];

export function isInput(path) {
  if (EXCLUDED_PREFIXES.some((prefix) => path.startsWith(prefix))) return false;
  if (path.includes(".test.")) return false;
  if (path.startsWith("__tests__/") || path.includes("/__tests__/")) return false;
  return !path.endsWith(".md");
}

function isFile(path) {
  try {
    return statSync(path).isFile();
  } catch {
    return false;
  }
}

export function sourceHash(root = webRoot) {
  const listing = execFileSync(
    "git",
    ["ls-files", "--cached", "--others", "--exclude-standard", "-z", "--", "."],
    { cwd: root, maxBuffer: 64 * 1024 * 1024 },
  ).toString("utf8");
  const paths = [...new Set(listing.split("\0").filter(Boolean))]
    .filter((path) => isInput(path) && isFile(resolve(root, path)))
    .map((path) => Buffer.from(path))
    .sort(Buffer.compare);
  const hash = createHash("sha256");
  const separator = Buffer.from([0]);
  for (const path of paths) {
    hash.update(path).update(separator);
    hash.update(readFileSync(resolve(root, path.toString("utf8")))).update(separator);
  }
  return hash.digest("hex");
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const digest = sourceHash();
  writeFileSync(resolve(webRoot, "dist/.source-hash"), `${digest}\n`);
  console.log(`source-hash: ${digest}`);
}
