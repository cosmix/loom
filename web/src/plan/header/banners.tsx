import { useAtomValue } from "jotai/react";
import type { ReactNode } from "react";

import { HazardHeader } from "@/aurora-ui/feedback/HazardPanel";
import { Untrusted } from "@/plan/chat/visible-controls";
import { serverInfoAtom, stoppingAtom } from "@/plan/state/atoms";

const HOSTED_READ_ONLY_MESSAGE =
  "Claude is not available on this planner. Contact your administrator.";

const PLAIN_HTTP_MESSAGE =
  "This server is plain HTTP. Anyone who can see the traffic can read the link and every document.";

/**
 * One warning bar: the aurora-ui warning header, with optional detail below it in --foreground.
 * The header carries the tone, so the detail never repeats it.
 */
function Warning({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div role="status" className="shrink-0">
      <HazardHeader tone="warning" title={title} />
      {children && (
        <p className="px-4 py-2 sm:px-5 text-[13px] font-medium text-foreground [overflow-wrap:anywhere]">
          {children}
        </p>
      )}
    </div>
  );
}

/** Server messages are not uniform: some end in a full stop, and the banner adds its own. */
function withoutTrailingStop(message: string): string {
  return message.replace(/[.!?\s]+$/, "");
}

/**
 * Every warning bar on the planner, drawn directly under the app header in this order: open
 * planner, plain HTTP, read-only, stopping. Each bar is an aurora-ui warning header and has no
 * dismiss control. A hosted read-only snapshot carries one message about Claude availability, so
 * its bar uses the fixed hosted copy.
 */
export function Banners() {
  const server = useAtomValue(serverInfoAtom);
  const hosted = server?.hosted;
  const stopping = useAtomValue(stoppingAtom) || server?.stopping === true;
  return (
    <>
      {hosted?.open && (
        <Warning title="Open planner: anyone with this address can join under any name." />
      )}
      {server?.remote && !hosted && <Warning title={PLAIN_HTTP_MESSAGE} />}
      {server &&
        server.read_only.length > 0 &&
        (hosted ? (
          <Warning title={HOSTED_READ_ONLY_MESSAGE} />
        ) : (
          <Warning title="loom plan is read-only.">
            {server.read_only.map((problem) => (
              <span key={problem.what}>
                <Untrusted
                  text={`${withoutTrailingStop(problem.message)}. ${withoutTrailingStop(problem.fix)}.`}
                />{" "}
              </span>
            ))}
          </Warning>
        ))}
      {stopping && (
        <Warning title={hosted ? "The planner is restarting" : "loom plan is stopping."} />
      )}
    </>
  );
}
