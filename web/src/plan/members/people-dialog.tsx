import { useAtomValue } from "jotai/react";
import { useEffect, useReducer, useState } from "react";

import { z } from "@/api/zod";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { apiGet, apiPost } from "@/plan/api/client";
import { levelsViewSchema } from "@/plan/api/schema";
import { ChangeLog } from "@/plan/members/change-menu";
import { LevelRow, type SaveLevel } from "@/plan/members/level-row";
import { planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { LoadState } from "@/plan/ui/load-state";

import "./roles.css";

type LevelsView = z.infer<typeof levelsViewSchema>;
type LogEntry = LevelsView["log"][number];

function useLevels() {
  const socket = useAtomValue(planSocketAtom);
  const [revision, refresh] = useReducer((current: number) => current + 1, 0);
  const [state, setState] = useState<{ view?: LevelsView; error?: string }>({});

  useEffect(() => {
    const controller = new AbortController();
    void apiGet("/api/levels", levelsViewSchema, controller.signal).then((reply) => {
      if (controller.signal.aborted) return;
      if (reply.ok) setState({ view: reply.value });
      else setState((current) => ({ ...current, error: reply.message }));
    });
    return () => controller.abort();
  }, [revision, socket]);

  useEffect(() => {
    if (!socket) return;
    const onLevel = socket.subscribe("level_changed", refresh);
    const onHello = socket.subscribe("hello", refresh);
    return () => {
      onLevel();
      onHello();
    };
  }, [socket, refresh]);

  return { ...state, refresh };
}

function describeChange({ actor, subject, subject_person, level }: LogEntry): string {
  const name = subject_person?.display_name ?? subject;
  if (level !== "superowner" && actor?.id === (subject_person?.id ?? subject)) {
    return level === "owner" ? `${name} stepped down to owner` : `${name} stepped down`;
  }
  if (!level) {
    return actor
      ? `${actor.display_name} removed the planner level for ${name}`
      : `${name} no longer has a planner level`;
  }
  const title = level === "owner" ? "an owner" : "a superowner";
  return actor ? `${actor.display_name} made ${name} ${title}` : `${name} became ${title}`;
}

function PeopleBody({ view, save }: { view: LevelsView; save: SaveLevel }) {
  const server = useAtomValue(serverInfoAtom);
  const viewer = useAtomValue(youAtom) ?? server?.you;
  return (
    <>
      <ul className="roles-list" aria-label="People and planner levels">
        {view.people.map((entry) => (
          <LevelRow
            key={entry.person.id}
            entry={entry}
            own={entry.person.id === viewer?.person?.id}
            mayManage={view.may_manage}
            save={save}
          />
        ))}
      </ul>
      <ChangeLog title="Level changes" entries={view.log} describe={describeChange} />
    </>
  );
}

export function PeopleDialog({
  onClose,
  restoreFocus,
}: {
  onClose: () => void;
  restoreFocus: () => void;
}) {
  const { view, error, refresh } = useLevels();
  const save: SaveLevel = async (person, level) => {
    const reply = await apiPost("/api/levels/set", { person, level }, z.unknown(), {
      contentType: "json",
    });
    if (!reply.ok) return reply.message;
    refresh();
    return null;
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent
        data-loom-plan
        aria-describedby={undefined}
        className="roles-dialog max-h-[85dvh] overflow-y-auto sm:max-w-xl"
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          restoreFocus();
        }}
      >
        <DialogTitle>People</DialogTitle>
        {error !== undefined ? (
          <LoadState
            state="error"
            size="compact"
            title="Could not load people"
            message={error}
            action={{ label: "Retry", onClick: refresh }}
          />
        ) : (
          !view && <LoadState state="loading" size="compact" title="Loading people" />
        )}
        {view && <PeopleBody view={view} save={save} />}
      </DialogContent>
    </Dialog>
  );
}
