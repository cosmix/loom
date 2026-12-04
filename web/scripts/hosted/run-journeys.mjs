import { readdirSync } from "node:fs";
import { parseArgs } from "node:util";
import { startHosted, stopHostedRuns } from "./harness.mjs";

function selectJourneys(args) {
  // Discovery includes the live collaboration journeys (journey-live-*.mjs).
  const pattern = /^journey-(.+)\.mjs$/;
  const known = readdirSync(import.meta.dir, { withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => pattern.exec(entry.name)?.[1])
    .filter(Boolean)
    .sort();
  const { values } = parseArgs({
    args,
    options: { only: { type: "string", multiple: true } },
  });
  const selected = values.only ?? known;
  const available = known.join(", ") || "(none)";
  const unknown = selected.filter((name) => !known.includes(name));
  if (unknown.length) {
    throw new Error(`Unknown hosted journey: ${unknown.join(", ")}. Known journeys: ${available}`);
  }
  if (!selected.length) throw new Error("No hosted journeys found");
  return [...new Set(selected)];
}

function failureMessage(error) {
  return String(error instanceof Error ? error.message : error).split(/\r?\n/, 1)[0];
}

async function runJourney(name) {
  const { log, error } = console;
  let failure;
  const report =
    (write) =>
    (...args) => {
      const [line] = args;
      if (typeof line !== "string") return write(...args);
      if (line === `PASS ${name}`) return;
      if (/^FAIL\s/.test(line)) {
        failure ??= args.join(" ").replace(/^FAIL\s+\S+\s*/, "") || "Journey reported a failure";
        return;
      }
      write(...args);
    };
  console.log = report(log);
  console.error = report(error);
  try {
    const journey = await import(new URL(`./journey-${name}.mjs`, import.meta.url));
    // A module can pass startHosted options as a named export.
    await journey.default(await startHosted(journey.options));
  } catch (reason) {
    failure ??= failureMessage(reason);
  } finally {
    console.log = log;
    console.error = error;
    try {
      await stopHostedRuns();
    } catch (reason) {
      failure ??= failureMessage(reason);
    }
  }

  if (failure !== undefined) {
    console.log(`FAIL ${name} ${failure}`);
    process.exitCode = 1;
  } else {
    console.log(`PASS ${name}`);
  }
}

function handleSignals() {
  let stopping = false;
  for (const [signal, status] of [
    ["SIGINT", 130],
    ["SIGTERM", 143],
    ["SIGHUP", 129],
  ]) {
    process.on(signal, async () => {
      if (stopping) return;
      stopping = true;
      try {
        await stopHostedRuns();
      } catch (error) {
        console.error(error);
      } finally {
        process.exit(status);
      }
    });
  }
}

try {
  handleSignals();
  for (const name of selectJourneys(process.argv.slice(2))) await runJourney(name);
} catch (error) {
  console.error(failureMessage(error));
  process.exitCode = 1;
}
