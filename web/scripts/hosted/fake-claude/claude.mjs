import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { createInterface, emitKeypressEvents } from "node:readline";
import { setTimeout as delay } from "node:timers/promises";
import { pathToFileURL } from "node:url";

const INTERRUPTED = Symbol("Escape");
const DEFAULT_REPLY = "The fixture turn is complete.";

function option(args, name) {
  const index = args.indexOf(name);
  return index < 0 ? undefined : args[index + 1];
}

function hookCommands(settings, event) {
  const commands = (settings.hooks?.[event] ?? [])
    .flatMap((entry) => entry.hooks)
    .filter((hook) => hook.type === "command")
    .map((hook) => hook.command);
  if (commands.length === 0) throw new Error(`The fixture needs a ${event} hook`);
  return commands;
}

async function callHook(command, payload, signal) {
  signal?.throwIfAborted();
  // The settings already contain a shell-quoted command. exec makes the hook the child we reap.
  const child = spawn("sh", ["-c", `exec ${command}`], {
    stdio: ["pipe", "ignore", "inherit"],
  });
  const kill = () => child.kill("SIGKILL");
  signal?.addEventListener("abort", kill, { once: true });
  child.stdin.on("error", (error) => {
    if (error.code !== "EPIPE") kill();
  });
  try {
    const exited = once(child, "close");
    child.stdin.end(JSON.stringify(payload));
    const [status] = await exited;
    signal?.throwIfAborted();
    if (status !== 0) throw new Error(`${payload.hook_event_name} hook exited with ${status}`);
  } finally {
    signal?.removeEventListener("abort", kill);
    if (child.exitCode === null && child.signalCode === null) kill();
  }
}

// Each planner has its own directory. Claim in order even when two panes submit together,
// and keep the claims when the harness restarts that planner.
function turnScript() {
  const script = JSON.parse(process.env.LOOM_FAKE_CLAUDE_SCRIPT ?? "[]");
  if (!Array.isArray(script)) throw new Error("LOOM_FAKE_CLAUDE_SCRIPT must be a JSON array");
  const turns = process.env.LOOM_FAKE_CLAUDE_TURNS;
  let index = 0;
  return (record) => {
    if (turns) {
      for (;;) {
        try {
          writeFileSync(join(turns, `${index}.json`), JSON.stringify(record), { flag: "wx" });
          break;
        } catch (error) {
          if (error.code !== "EEXIST") throw error;
          index += 1;
        }
      }
    }
    return script[index++] ?? {};
  };
}

function session(args, settingsPath) {
  const id = option(args, "--session-id");
  if (!id || !/^[\w-]+$/.test(id)) throw new Error("Expected a Claude session id");
  const settings = JSON.parse(readFileSync(settingsPath, "utf8"));
  const transcript = join(dirname(resolve(settingsPath)), `${id}.jsonl`);
  const base = { cwd: process.cwd(), session_id: id, transcript_path: transcript };
  writeFileSync(transcript, "", { flag: "a", mode: 0o600 });
  let parentUuid = null;
  return {
    id,
    async hook(event, fields, signal) {
      const payload = { ...base, hook_event_name: event, ...fields };
      for (const command of hookCommands(settings, event)) await callHook(command, payload, signal);
    },
    append(type, content, fields = {}) {
      const uuid = randomUUID();
      const record = {
        type,
        uuid,
        parentUuid,
        isSidechain: false,
        timestamp: new Date().toISOString(),
        sessionId: id,
        message: { role: type, content },
        ...fields,
      };
      appendFileSync(transcript, JSON.stringify(record) + "\n");
      parentUuid = uuid;
    },
  };
}

async function answer(claude, nextTurn, prompt, signal) {
  const {
    reply = DEFAULT_REPLY,
    delayMs = 0,
    permission,
  } = nextTurn({
    session: claude.id,
    prompt,
  });
  const prompt_id = randomUUID();
  await claude.hook("UserPromptSubmit", { prompt, prompt_id, permission_mode: "auto" }, signal);
  claude.append("user", prompt, { promptId: prompt_id, origin: { kind: "human" } });
  if (permission) {
    // The real hook waits for a decision. The fixture never executes the requested tool.
    await claude.hook(
      "PermissionRequest",
      {
        prompt_id,
        permission_mode: "auto",
        tool_name: permission.tool,
        tool_input: permission.input,
      },
      signal,
    );
  }
  await delay(delayMs, undefined, { signal });
  claude.append("assistant", [{ type: "text", text: reply }]);
  await claude.hook(
    "Stop",
    {
      prompt_id,
      permission_mode: "auto",
      stop_hook_active: false,
      background_tasks: [],
      last_assistant_message: reply,
    },
    signal,
  );
}

function terminalInput(input, submit, interrupt) {
  let prompt = "";
  let pasting = false;
  emitKeypressEvents(input);
  return (_text, key) => {
    if (key.name === "paste-start") pasting = true;
    else if (key.name === "paste-end") pasting = false;
    else if (pasting) prompt += key.sequence.replaceAll("\r", "\n");
    else if (key.name === "return" || key.name === "enter") {
      if (prompt.trim()) submit(prompt);
      prompt = "";
    } else if (key.name === "escape") {
      prompt = "";
      interrupt();
    }
  };
}

async function interactive(args, settingsPath) {
  const input = process.stdin;
  if (!input.isTTY) throw new Error("The fake Claude session requires a terminal");
  const claude = session(args, settingsPath);
  const nextTurn = turnScript();
  const lifetime = new AbortController();
  let turn;
  const end = () => lifetime.abort();
  const done = once(lifetime.signal, "abort");
  const submit = (prompt) => {
    if (turn) return;
    const controller = new AbortController();
    const finished = runTurn(claude, nextTurn, prompt, controller.signal, lifetime.signal)
      .catch((error) => {
        if (lifetime.signal.aborted) return;
        console.error(error);
        process.exitCode = 1;
        end();
      })
      .finally(() => {
        turn = undefined;
      });
    turn = { controller, finished };
  };
  const keypress = terminalInput(input, submit, () => turn?.controller.abort(INTERRUPTED));
  for (const signal of ["SIGHUP", "SIGTERM", "SIGINT"]) process.once(signal, end);
  input.once("end", end);
  input.once("error", end);
  input.setRawMode(true);
  process.stdout.write("\x1b[?2004h");
  try {
    await claude.hook(
      "SessionStart",
      { source: "startup", model: option(args, "--model"), session_title: option(args, "--name") },
      lifetime.signal,
    );
    input.on("keypress", keypress);
    await done;
  } finally {
    end();
    await turn?.finished;
    input.removeListener("keypress", keypress);
    input.pause();
    if (!input.destroyed) input.setRawMode(false);
    for (const signal of ["SIGHUP", "SIGTERM", "SIGINT"]) process.removeListener(signal, end);
  }
}

async function runTurn(claude, nextTurn, prompt, interrupt, lifetime) {
  const signal = AbortSignal.any([interrupt, lifetime]);
  try {
    await answer(claude, nextTurn, prompt, signal);
  } catch (error) {
    if (lifetime.aborted) return;
    if (signal.reason !== INTERRUPTED) throw error;
    claude.append("user", "[Request interrupted by user]");
    await claude.hook("Notification", { notification_type: "idle_prompt" }, lifetime);
  }
}

async function commandCatalogue() {
  const lines = createInterface({ input: process.stdin });
  try {
    for await (const line of lines) {
      const { request_id, request } = JSON.parse(line);
      if (request?.subtype !== "initialize") continue;
      console.log(
        JSON.stringify({
          type: "control_response",
          response: { subtype: "success", request_id, response: { commands: [] } },
        }),
      );
    }
  } finally {
    lines.close();
  }
}

async function main() {
  const args = process.argv.slice(2);
  if (args[0] === "auth" && args[1] === "status") {
    console.log(JSON.stringify({ loggedIn: true, authMethod: "claude.ai" }));
  } else if (args.includes("--version")) {
    console.log("9.9.9 (Claude Code)");
  } else if (args.includes("--session-id")) {
    await interactive(args, option(args, "--settings"));
  } else if (args.includes("-p")) {
    await commandCatalogue();
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
