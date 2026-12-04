import { useAtomValue } from "jotai/react";
import { TriangleAlertIcon } from "lucide-react";
import type { ReactNode } from "react";

import { Untrusted } from "@/plan/chat/visible-controls";
import { serverInfoAtom, stoppingAtom } from "@/plan/state/atoms";

const HOSTED_READ_ONLY_MESSAGE =
  "Claude is not available on this planner. Contact your administrator.";

function Banner({ children }: { children: ReactNode }) {
  return (
    // One line at desktop, wrapping on a phone: the glyph carries the tone, the words stay in
    // --foreground (ui/DESIGN.md, Do not).
    <div
      role="status"
      className="flex items-start gap-2 border-t border-hairline px-(--page-gutter) py-2 text-[13px] leading-[1.35] font-medium text-foreground"
    >
      <TriangleAlertIcon
        className="mt-px size-3.5 shrink-0 text-(--tone-warning)"
        aria-hidden="true"
      />
      <p className="m-0 min-w-0 [overflow-wrap:anywhere]">{children}</p>
    </div>
  );
}

/** Server messages are not uniform: some end in a full stop, and the banner adds its own. */
function withoutTrailingStop(message: string): string {
  return message.replace(/[.!?\s]+$/, "");
}

/**
 * The shell draws banners under the page so the server's hello frame doesn't shift the page
 * after it has painted. Hosted read-only snapshots carry one message about Claude availability.
 */
export function Banners() {
  const server = useAtomValue(serverInfoAtom);
  const hosted = server?.hosted;
  const stopping = useAtomValue(stoppingAtom) || server?.stopping === true;
  return (
    <>
      {hosted?.open && (
        <Banner>Open planner: anyone with this address can join under any name.</Banner>
      )}
      {server?.remote && !hosted && (
        <Banner>
          This server is plain HTTP. Anyone who can see the traffic can read the link and every
          document.
        </Banner>
      )}
      {server &&
        server.read_only.length > 0 &&
        (hosted ? (
          <Banner>{HOSTED_READ_ONLY_MESSAGE}</Banner>
        ) : (
          <Banner>
            loom plan is read-only.{" "}
            {server.read_only.map((problem) => (
              <span key={problem.what}>
                <Untrusted
                  text={`${withoutTrailingStop(problem.message)}. ${withoutTrailingStop(problem.fix)}.`}
                />{" "}
              </span>
            ))}
          </Banner>
        ))}
      {stopping && (
        <Banner>{hosted ? "The planner is restarting" : "loom plan is stopping."}</Banner>
      )}
    </>
  );
}
