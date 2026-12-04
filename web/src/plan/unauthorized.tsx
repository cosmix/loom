import { useAtomValue } from "jotai/react";
import { useEffect, useRef } from "react";

import { SignedOut } from "@/plan/hosted/signed-out";
import { connectionAtom, serverInfoAtom } from "@/plan/state/atoms";

export function Unauthorized() {
  const hosted = useAtomValue(serverInfoAtom)?.hosted;
  return hosted ? <SignedOut /> : <SoloUnauthorized />;
}

/** The solo 401 screen of section 12. */
function SoloUnauthorized() {
  const { everOpen } = useAtomValue(connectionAtom);
  const heading = useRef<HTMLHeadingElement>(null);
  // A 401 replaces the app mid-session and focus falls to <body>; focus the notice so it is announced.
  useEffect(() => {
    heading.current?.focus();
  }, []);
  return (
    <main className="flex h-dvh flex-col items-center justify-center gap-3 px-6 text-center">
      <h1 ref={heading} tabIndex={-1} className="font-display text-xl outline-none">
        Sign in required
      </h1>
      {everOpen && (
        <p className="max-w-md text-sm">
          loom plan restarted. Open the URL it printed in the terminal.
        </p>
      )}
      <p className="max-w-md text-sm text-muted-foreground">
        Open the link <code>loom plan</code> printed. Running <code>loom plan</code> again in this
        project prints it.
      </p>
    </main>
  );
}
