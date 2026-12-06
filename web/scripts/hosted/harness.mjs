import {
  appendFileSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from "node:fs";
import { basename, delimiter, dirname, join, resolve } from "node:path";
import {
  makeRepository,
  plannerConfig,
  sentinel,
  validateConfig,
  writeConfig,
} from "./fixture.mjs";
import { personCookie, startIdentityProxy } from "./identity-proxy.mjs";

const START_TIMEOUT_MS = 30_000;
const STOP_TIMEOUT_MS = 35_000;
const activeRuns = new Set();

const FAKE_CLAUDE = `#!/bin/sh
case "$*" in
  *--session-id*) exec sleep 98765 ;;
  *auth*status*) printf '{"loggedIn":true,"authMethod":"claude.ai"}\\n' ;;
  *--version*) printf '9.9.9 (Claude Code)\\n' ;;
  *) exit 0 ;;
esac
`;

function requiredEnv(name) {
  const value = process.env[name];
  if (!value) throw new Error(`${name} is unset. Run scripts/hosted-journeys.sh.`);
  return value;
}

function installScriptedClaude(bin, script) {
  if (!Array.isArray(script)) throw new Error("The fake Claude script must be an array of turns");
  const launcher = readFileSync(new URL("./fake-claude/claude", import.meta.url));
  writeFileSync(join(bin, "claude"), launcher, { mode: 0o755 });
  copyFileSync(new URL("./fake-claude/claude.mjs", import.meta.url), join(bin, "claude.mjs"));
  writeFileSync(join(bin, "script.json"), JSON.stringify(script), { mode: 0o600 });
  mkdirSync(join(bin, "turns"));
}

function fakeClaudePrompts(planner) {
  const turns = join(dirname(planner.repo), "bin", "turns");
  if (!existsSync(turns)) return [];
  return readdirSync(turns)
    .sort((a, b) => Number.parseInt(a, 10) - Number.parseInt(b, 10))
    .flatMap((file) => {
      const line = readFileSync(join(turns, file), "utf8");
      // Another pane can have claimed the file and still be writing the prompt.
      try {
        return [JSON.parse(line)];
      } catch (error) {
        if (error instanceof SyntaxError) return [];
        throw error;
      }
    });
}

function isolatedEnv(scratch, repo, claude, script) {
  const home = join(scratch, "home");
  const bin = join(scratch, "bin");
  for (const dir of [home, bin]) mkdirSync(dir);
  const env = {
    ...process.env,
    HOME: home,
    LOOM_HOME: join(scratch, "loomhome"),
    XDG_CONFIG_HOME: join(home, ".config"),
    XDG_CACHE_HOME: join(home, ".cache"),
    XDG_DATA_HOME: join(home, ".local/share"),
    CLAUDE_CONFIG_DIR: join(home, ".claude"),
    HOSTED_REPO: repo,
  };
  mkdirSync(env.LOOM_HOME);
  for (const key of Object.keys(env)) {
    if (key.startsWith("GIT_") || key === "TMUX" || key === "TMUX_PANE") delete env[key];
  }
  env.GIT_CONFIG_GLOBAL = "/dev/null";
  env.GIT_CONFIG_NOSYSTEM = "1";
  if (claude === "fake") {
    if (script === undefined) writeFileSync(join(bin, "claude"), FAKE_CLAUDE, { mode: 0o755 });
    else installScriptedClaude(bin, script);
    env.PATH = bin + delimiter + env.PATH;
  } else {
    env.PATH = (env.PATH ?? "")
      .split(delimiter)
      .filter((dir) => dir && !existsSync(join(dir, "claude")))
      .map((dir) => resolve(dir))
      .join(delimiter);
    if (!env.PATH) env.PATH = bin;
  }
  return env;
}

function listenUrl(line) {
  let event;
  try {
    event = JSON.parse(line);
  } catch {
    return null;
  }
  if (event?.event !== "start" || typeof event.listen !== "string") return null;
  const url = new URL(`http://${event.listen}`);
  return url.origin;
}

async function readLog(stream, append, onLine) {
  let remaining = "";
  for await (const chunk of stream.pipeThrough(new TextDecoderStream())) {
    append(chunk);
    if (!onLine) continue;
    const lines = (remaining + chunk).split("\n");
    remaining = lines.pop();
    for (const line of lines) onLine(line);
  }
  if (remaining) onLine(remaining);
}

async function withTimeout(promise, ms, message) {
  let timer;
  try {
    const timeout = new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error(message)), ms);
    });
    return await Promise.race([promise, timeout]);
  } finally {
    clearTimeout(timer);
  }
}

class Planner {
  child;
  exited;
  url;
  closed = false;
  stdout = "";
  stderr = "";

  constructor(binary, repo, env, logPath) {
    this.binary = binary;
    this.repo = repo;
    this.env = env;
    this.logPath = logPath;
  }

  async start(port) {
    if (this.closed) throw new Error("Hosted run is stopped");
    const child = Bun.spawn(
      [this.binary, "plan", "--hosted", "--host", "127.0.0.1", "--port", port],
      { cwd: this.repo, env: this.env, stdout: "pipe", stderr: "pipe" },
    );
    this.child = child;
    const started = Promise.withResolvers();
    const stdout = readLog(
      child.stdout,
      (chunk) => {
        this.stdout += chunk;
        appendFileSync(`${this.logPath}.log`, chunk);
      },
      (line) => {
        const url = listenUrl(line);
        if (url) started.resolve(url);
      },
    );
    const stderr = readLog(child.stderr, (chunk) => {
      this.stderr += chunk;
      appendFileSync(`${this.logPath}.stderr.log`, chunk);
    });
    this.exited = Promise.all([child.exited, stdout, stderr]).then(([status]) => status);
    try {
      const ended = this.exited.then((status) => {
        throw new Error(`Planner exited ${status} before logging its listen address`);
      });
      this.url = await withTimeout(
        Promise.race([started.promise, ended]),
        START_TIMEOUT_MS,
        "Planner startup timed out",
      );
    } catch (error) {
      this.forceKill();
      await this.exited.catch(() => {});
      throw new Error(
        `${error.message}. Planner logs: ${this.logPath}*.log\n${this.stdout}${this.stderr}`,
        { cause: error },
      );
    }
  }

  forceKill() {
    this.child?.kill("SIGKILL");
  }

  async kill(signal) {
    if (!this.child) return;
    this.child.kill(signal);
    try {
      return await withTimeout(
        this.exited,
        STOP_TIMEOUT_MS,
        `Planner did not exit after ${signal}`,
      );
    } catch (error) {
      this.forceKill();
      await this.exited.catch(() => {});
      throw error;
    }
  }
}

async function restartPlanner(planner, proxy, configPath, settings) {
  await planner.kill("SIGTERM");
  const port = new URL(planner.url).port || "80";
  if (settings.port === 0) writeConfig(configPath, { ...settings, port: Number(port) });
  await planner.start(port);
  proxy?.setUpstream(planner.url);
}

function cookieFor(personId, profile) {
  const { name, value } = personCookie(personId, profile);
  return `${name}=${value}`;
}

function fetchAs(origin, personId, path, init) {
  const url = new URL(path, origin);
  if (url.origin !== origin) throw new Error("fetchAs requires a path on the hosted planner");
  const headers = new Headers(init?.headers);
  if (personId != null) {
    const existing = headers.get("cookie");
    headers.set("cookie", [cookieFor(personId), existing].filter(Boolean).join("; "));
  }
  if ((init?.method ?? "GET").toUpperCase() !== "GET") headers.set("origin", origin);
  return fetch(url, { ...init, headers });
}

function launchBrowser(env) {
  return import("playwright-core").then(({ chromium }) =>
    chromium.launch({
      executablePath: process.env.CHROME_PATH ?? "/usr/bin/google-chrome",
      args: ["--no-sandbox"],
      env: { ...env, PATH: process.env.PATH },
    }),
  );
}

function createHarness(planner, proxy, repo, configPath, settings) {
  let browser;
  let restarting;
  let stopping;
  const h = {
    repo,
    get url() {
      return this.origin;
    },
    get origin() {
      return proxy?.origin ?? planner.url;
    },
    get plannerUrl() {
      return planner.url;
    },
    sentinel,
    cookieFor,
    fakeClaudePrompts: () => fakeClaudePrompts(planner),
    fetchAs: (personId, path, init) => fetchAs(h.origin, personId, path, init),
    async grant(feature, personId, role) {
      const superowner = settings.superowners
        ?.split(",")
        .map((entry) => entry.trim())
        .find(Boolean);
      if (!superowner) throw new Error("grant requires config.superowners");
      const response = await h.fetchAs(superowner, "/api/roles/set", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ feature, who: personId, role }),
      });
      if (response.status !== 200) {
        throw new Error(
          `Grant ${role} on ${feature} to ${personId} failed (${response.status}): ${await response.text()}`,
        );
      }
    },
    async as(personId, profile) {
      if (stopping) throw new Error("Hosted run is stopped");
      browser ??= launchBrowser(planner.env);
      const context = await (await browser).newContext({ baseURL: h.origin });
      if (proxy && personId != null) {
        await context.addCookies([{ ...personCookie(personId, profile), url: h.origin }]);
      }
      return context;
    },
    kill: (signal = "SIGKILL") => planner.kill(signal),
    restart() {
      if (stopping) throw new Error("Hosted run is stopped");
      restarting ??= restartPlanner(planner, proxy, configPath, settings).finally(() => {
        restarting = undefined;
      });
      return restarting;
    },
    stop() {
      stopping ??= stopRun(planner, proxy, browser).finally(() => activeRuns.delete(run));
      return stopping;
    },
    log: () => planner.stdout,
    useUntrustedAssertionKey() {
      if (!proxy) throw new Error("Untrusted assertion key requires assertion mode");
      proxy.useUntrustedAssertionKey();
    },
  };
  const run = { stop: h.stop, forceKill: () => planner.forceKill() };
  activeRuns.add(run);
  return h;
}

async function stopRun(planner, proxy, browser) {
  planner.closed = true;
  try {
    return await planner.kill("SIGTERM");
  } finally {
    await Promise.all([
      proxy?.stop(),
      browser?.then(
        (chrome) => chrome.close(),
        () => {},
      ),
    ]);
  }
}

export async function stopHostedRuns() {
  const results = await Promise.allSettled([...activeRuns].map((run) => run.stop()));
  const failure = results.find((result) => result.status === "rejected");
  if (failure) throw failure.reason;
}

process.on("exit", () => {
  for (const run of activeRuns) run.forceKill();
});

/**
 * Scripted fake turns use { reply?, delayMs?, permission?: { tool, input } } in submission order
 * across this planner's panes and restarts. An empty script uses the fake's default reply.
 */
export async function startHosted({
  identity = "headers",
  claude = "none",
  config = {},
  script,
} = {}) {
  if (!["headers", "assertion", "open"].includes(identity)) {
    throw new Error(`Unknown hosted identity mode: ${identity}`);
  }
  if (!["fake", "none"].includes(claude)) throw new Error(`Unknown Claude fixture: ${claude}`);
  if (script !== undefined && claude !== "fake") throw new Error("script requires claude: fake");
  // Hosted authoring with write grants requires the sandbox settings, even with a fake CLI.
  if (claude === "fake") config = { sandbox: true, ...config };

  const binary = requiredEnv("HOSTED_BINARY");
  const logDir = requiredEnv("HOSTED_OUT");
  requiredEnv("TMUX_TMPDIR");
  const scratch = mkdtempSync(join(requiredEnv("HOSTED_SCRATCH"), "planner-"));
  const repo = join(scratch, "repo");
  const env = isolatedEnv(scratch, repo, claude, script);
  makeRepository(repo, env);
  validateConfig(config, binary, repo, env);

  const proxy = identity === "open" ? null : await startIdentityProxy(identity);
  const planner = new Planner(binary, repo, env, join(logDir, basename(scratch)));
  const configPath = join(env.LOOM_HOME, "config.toml");
  const settings = { ...config };
  const h = createHarness(planner, proxy, repo, configPath, settings);
  try {
    Object.assign(settings, await plannerConfig(config, identity, proxy, claude, scratch));
    writeConfig(configPath, settings);
    await planner.start("0");
    proxy?.setUpstream(planner.url);
    return h;
  } catch (error) {
    await h.stop().catch(() => {});
    throw error;
  }
}
