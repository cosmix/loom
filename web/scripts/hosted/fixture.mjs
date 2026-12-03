import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

function runCommand(args, cwd, env) {
  const result = Bun.spawnSync(args, { cwd, env, stdout: "pipe", stderr: "pipe" });
  if (!result.success) {
    throw new Error(`${args.join(" ")} exited ${result.exitCode}\n${result.stderr.toString()}`);
  }
  return result.stdout.toString();
}

export function sentinel(feature) {
  return `Sentinel ${feature} 7f3a.`;
}

export function makeRepository(repo, env) {
  const put = (path, text) => {
    const file = join(repo, path);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
  };
  for (const feature of ["alpha", "beta"]) {
    const dir = `doc/product/${feature}`;
    put(
      `${dir}/index.md`,
      `# ${feature}

${sentinel(feature)}

## Specification sections

| Number | Section |
| --- | --- |
| 01 | Scope |
`,
    );
    put(`${dir}/section_01.md`, `# Scope\n\nThe ${feature} specification.\n`);
  }
  put("doc/plans/PLAN-shelf.md", "# Shelf\n\nA standalone plan.\n");
  put("doc/loom/knowledge/INDEX.md", "# Knowledge\n\nA project-wide document.\n");
  runCommand(["git", "init", "--quiet", "--initial-branch=main", "--template="], repo, env);
  runCommand(["git", "add", "--", "doc"], repo, env);
  runCommand(
    [
      "git",
      "-c",
      "user.name=Hosted Journeys",
      "-c",
      "user.email=journeys@example.test",
      "-c",
      "commit.gpgsign=false",
      "commit",
      "--quiet",
      "-m",
      "Create planner fixture",
    ],
    repo,
    env,
  );
}

function tomlValue(value, key) {
  if (typeof value === "string") return JSON.stringify(value).replaceAll("\x7f", "\\u007f");
  if (typeof value === "boolean" || Number.isSafeInteger(value)) return String(value);
  throw new Error(`plan.${key} requires a string, boolean or safe integer`);
}

export function validateConfig(config, binary, repo, env) {
  const rows = runCommand([binary, "config", "--list"], repo, env).split("\n");
  const known = new Set(rows.map((line) => line.trim().split(/\s+/)[0]));
  for (const [key, value] of Object.entries(config)) {
    if (!known.has(`plan.${key}`)) throw new Error(`Unknown planner configuration key: ${key}`);
    tomlValue(value, key);
  }
}

export async function plannerConfig(config, identity, proxy, claude, scratch) {
  // The fake CLI does no work that needs the Claude sandbox or its host prerequisites.
  const settings = { ...(claude === "fake" ? { sandbox: false } : {}), ...config };
  if (identity === "headers") {
    Object.assign(settings, { provider: "oauth2-proxy", trusted_proxies: "127.0.0.1" });
  }
  if (identity === "assertion") {
    const jwks = join(scratch, "jwks.json");
    await Bun.write(jwks, Bun.file(new URL("./fixtures/jwks.json", import.meta.url)));
    Object.assign(settings, { provider: "pomerium", key_source: `file:${jwks}` });
  }
  if (proxy) settings.public_url = proxy.origin;
  return settings;
}

export function writeConfig(path, settings) {
  const rows = Object.entries(settings).map(([key, value]) => `${key} = ${tomlValue(value, key)}`);
  writeFileSync(path, ["[plan]", ...rows, ""].join("\n"));
}
