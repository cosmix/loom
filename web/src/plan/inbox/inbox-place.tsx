import { useAtomValue } from "jotai/react";
import { useLocation, useNavigate } from "react-router";

import { screenOfPath } from "@/plan/chat/session-home";
import { featureOfDocPath } from "@/plan/feature/source-href";
import { decode, repoRel } from "@/plan/files/address";
import { PeopleDialog } from "@/plan/members/people-dialog";
import { serverInfoAtom } from "@/plan/state/atoms";

import { InboxReviewPlace, InboxThreadPlace } from "./document-place";
import { InboxRoomPlace } from "./room-place";

function restoreFocus() {
  const trigger = document.querySelector<HTMLButtonElement>(
    'header button[aria-label^="Inbox"], header button[aria-label="More"]',
  );
  trigger?.focus();
}

function sourcePath(pathname: string): string | null {
  const rel = /^(?:\/f\/[^/]+\/source\/|\/files\/)(.+)$/.exec(pathname)?.[1];
  const decoded = rel && decode(rel);
  if (!decoded || decoded.split("/").some((part) => !part || part === "." || part === ".."))
    return null;
  return repoRel(decoded);
}

export function InboxPlace() {
  const hosted = useAtomValue(serverInfoAtom)?.hosted;
  const { key, pathname, search, hash } = useLocation();
  const navigate = useNavigate();
  if (!hosted || !search) return null;
  const params = new URLSearchParams(search);
  const close = (...names: string[]) => {
    const next = new URLSearchParams(search);
    for (const name of names) next.delete(name);
    navigate({ pathname, search: next.toString(), hash }, { replace: true });
  };
  if (pathname === "/" && params.get("people") === "1" && !hosted.open)
    return <PeopleDialog key={key} onClose={() => close("people")} restoreFocus={restoreFocus} />;

  const { feature } = screenOfPath(pathname);
  const room = params.get("room");
  if (feature && room)
    return (
      <InboxRoomPlace
        key={key}
        feature={feature}
        chat={room}
        message={params.get("message")}
        prompt={params.get("prompt")}
      />
    );

  const path = sourcePath(pathname);
  if (path === null || (pathname.startsWith("/f/") && featureOfDocPath(path) !== feature))
    return null;
  const thread = params.get("thread");
  if (thread)
    return (
      <InboxThreadPlace
        key={key}
        feature={featureOfDocPath(path) ?? ""}
        path={path}
        thread={thread}
        onClose={() => {
          close("thread");
          restoreFocus();
        }}
      />
    );
  if (feature && params.get("reviews") === "1")
    return (
      <InboxReviewPlace
        key={key}
        feature={feature}
        path={path}
        onClose={() => close("reviews")}
        restoreFocus={restoreFocus}
      />
    );
  return null;
}
