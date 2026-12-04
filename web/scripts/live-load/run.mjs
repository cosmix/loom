// Other plans add runs under web/scripts/live-load/ using client.mjs and stats.mjs's
// verdict, plus one step in the nightly workflow's live-load job.
import { runHosted } from "./hosted-run.mjs";

process.exitCode = await runHosted(
  async (run) => {
    const { runLoad } = await import("./load.mjs");
    await runLoad(run);
  },
  {
    hosted: { config: { superowners: "load-owner" } },
    usage: "[--people N] [--editors N] [--seconds N]",
  },
);
