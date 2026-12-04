import { useAtomValue, useStore } from "jotai/react";
import { useEffect } from "react";

import { apiGet } from "@/plan/api/client";
import { featuresViewSchema, serverInfoSchema } from "@/plan/api/schema";
import { featureRolesAtom, type FeatureRole } from "@/plan/members/role-atoms";
import { connectionAtom, planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

async function loadRoles(store: Store, signal: AbortSignal): Promise<void> {
  const result = await apiGet("/api/features", featuresViewSchema, signal);
  if (!result.ok || signal.aborted) return;

  const roles = new Map<string, FeatureRole>();
  for (const { name, role } of result.value.features) {
    if (role != null) roles.set(name, role);
  }
  store.set(featureRolesAtom, roles);
}

export function useMembershipEvents(): void {
  const socket = useAtomValue(planSocketAtom);
  const store = useStore();

  useEffect(() => {
    if (!socket) return;
    let rolesRequest: AbortController | undefined;
    let serverRequest: AbortController | undefined;

    const refreshRoles = () => {
      rolesRequest?.abort();
      if (!store.get(serverInfoAtom)?.hosted) return;
      rolesRequest = new AbortController();
      void loadRoles(store, rolesRequest.signal);
    };

    const refreshServer = async () => {
      serverRequest?.abort();
      serverRequest = new AbortController();
      const { signal } = serverRequest;
      const result = await apiGet("/api/server", serverInfoSchema, signal);
      if (result.ok && !signal.aborted) store.set(serverInfoAtom, result.value);
    };

    const unsubscribes = [
      socket.subscribe("hello", () => {
        serverRequest?.abort();
        refreshRoles();
      }),
      socket.subscribe("checklist", refreshRoles),
      socket.subscribe("membership_changed", refreshRoles),
      socket.subscribe("members_changed", refreshRoles),
      socket.subscribe("level_changed", () => {
        if (!store.get(serverInfoAtom)?.hosted) return;
        refreshRoles();
        void refreshServer();
      }),
    ];
    // The socket can receive hello before the header mounts.
    if (store.get(connectionAtom).phase === "open") refreshRoles();
    return () => {
      for (const unsubscribe of unsubscribes) unsubscribe();
      rolesRequest?.abort();
      serverRequest?.abort();
    };
  }, [socket, store]);
}
