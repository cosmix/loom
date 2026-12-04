import { useAtomValue } from "jotai/react";
import { useEffect, useReducer, useState } from "react";

import { z } from "@/api/zod";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { apiGet, apiPost } from "@/plan/api/client";
import { rolesViewSchema } from "@/plan/api/schema";
import { GrantField } from "@/plan/members/grant-field";
import { presentPeopleAtom } from "@/plan/members/presence";
import { RoleLog } from "@/plan/members/role-log";
import { RoleRow, type RoleEntry, type SaveRole } from "@/plan/members/role-row";
import { planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { LoadState } from "@/plan/ui/load-state";

import "./roles.css";

type RolesView = z.infer<typeof rolesViewSchema>;

function useRoles(feature: string) {
  const socket = useAtomValue(planSocketAtom);
  const [revision, refresh] = useReducer((current: number) => current + 1, 0);
  const [state, setState] = useState<{ view?: RolesView; error?: string }>({});

  useEffect(() => {
    const controller = new AbortController();
    void apiGet(
      `/api/roles?${new URLSearchParams({ feature })}`,
      rolesViewSchema,
      controller.signal,
    ).then((reply) => {
      if (controller.signal.aborted) return;
      if (reply.ok) setState({ view: reply.value });
      else setState((current) => ({ ...current, error: reply.message }));
    });
    return () => controller.abort();
  }, [feature, revision, socket]);

  useEffect(() => {
    if (!socket) return;
    const unsubscribe = [
      socket.subscribe("members_changed", (frame) => {
        if (frame.feature === feature) refresh();
      }),
      socket.subscribe("level_changed", refresh),
      socket.subscribe("hello", refresh),
    ];
    return () => unsubscribe.forEach((remove) => remove());
  }, [socket, feature, refresh]);

  return { ...state, refresh };
}

function roleEntries(view: RolesView): RoleEntry[] {
  return [
    ...view.owners.map(({ person }) => ({ person, role: "owner" as const })),
    ...view.grants.filter(({ role }) => role === "editor"),
    ...view.grants.filter(({ role }) => role === "commenter"),
    ...view.groups,
    ...view.pending,
  ];
}

function entryKey(entry: RoleEntry): string {
  if ("person" in entry) return `person:${entry.person.id}`;
  if ("group" in entry) return `group:${entry.group}`;
  return `pending:${entry.invitee}`;
}

function RolesBody({ view, save }: { view: RolesView; save: SaveRole }) {
  const server = useAtomValue(serverInfoAtom);
  const viewer = useAtomValue(youAtom) ?? server?.you;
  const presentPeople = useAtomValue(presentPeopleAtom);
  const entries = roleEntries(view);

  return (
    <>
      {entries.length > 0 && (
        <ul className="roles-list" aria-label="Feature roles">
          {entries.map((entry) => {
            const id = "person" in entry ? entry.person.id : undefined;
            return (
              <RoleRow
                key={entryKey(entry)}
                entry={entry}
                here={id !== undefined && presentPeople.has(id)}
                own={id !== undefined && id === viewer?.person?.id}
                mayManage={view.may_manage}
                save={save}
              />
            );
          })}
        </ul>
      )}
      <p className="roles-note">Everyone else who signs in can view this feature.</p>
      {view.may_manage && (
        <div className="roles-grants">
          <GrantField emailIdentifies={server?.hosted?.email_identifies} save={save} />
          {view.groups_known && <GrantField group save={save} />}
        </div>
      )}
      <RoleLog entries={view.log} />
    </>
  );
}

type RolesDialogProps = {
  feature: string;
  onClose: () => void;
  restoreFocus: () => void;
};

export function RolesDialog({ feature, onClose, restoreFocus }: RolesDialogProps) {
  const { view, error, refresh } = useRoles(feature);

  const save: SaveRole = async (target, role) => {
    const reply = await apiPost("/api/roles/set", { feature, ...target, role }, z.unknown(), {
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
        <DialogTitle>Roles</DialogTitle>
        {error !== undefined ? (
          <LoadState
            state="error"
            size="compact"
            title="Could not load roles"
            message={error}
            action={{ label: "Retry", onClick: refresh }}
          />
        ) : (
          !view && <LoadState state="loading" size="compact" title="Loading roles" />
        )}
        {view && <RolesBody view={view} save={save} />}
      </DialogContent>
    </Dialog>
  );
}
