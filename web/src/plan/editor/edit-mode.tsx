import { useAtomValue } from "jotai/react";
import type { JSX } from "react";

import type { DocView } from "@/plan/api/schema-files";
import { serverInfoAtom } from "@/plan/state/atoms";

import { EditBody } from "./edit-body";
import { useGone } from "./edit-flow";
import { GonePanel } from "./edit-panels";
import { useEditSession, useHostedDone } from "./edit-session";

export function EditMode({ doc }: { doc: DocView }): JSX.Element {
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  return hosted ? <LiveEditDocument key={doc.path} doc={doc} /> : <EditDocument doc={doc} />;
}

function LiveEditDocument({ doc }: { doc: DocView }): JSX.Element {
  const done = useHostedDone(doc.path);
  return <EditBody doc={doc} onDone={done} />;
}

function EditDocument({ doc }: { doc: DocView }): JSX.Element {
  const gone = useGone(doc);
  const session = useEditSession(doc);
  if (gone) {
    return (
      <GonePanel what={gone} text={session.flow.state.text} onDiscard={session.discardToFiles} />
    );
  }
  return <EditBody doc={doc} session={session} onDone={session.done} />;
}
