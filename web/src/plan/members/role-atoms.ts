import { atom } from "jotai/vanilla";

import type { z } from "@/api/zod";
import type { roleSchema } from "@/plan/api/schema";
import { serverInfoAtom } from "@/plan/state/atoms";

export type FeatureRole = z.infer<typeof roleSchema>;

export const featureRolesAtom = atom<ReadonlyMap<string, FeatureRole>>(new Map());
export const roleFeatureAtom = atom<string | null>(null);

export const roleForFeatureAtom = atom((get): ((feature: string | null) => FeatureRole | null) => {
  const hosted = get(serverInfoAtom)?.hosted;
  if (!hosted || hosted.open) return () => "owner";

  const roles = get(featureRolesAtom);
  const standalone = hosted.level == null ? "viewer" : "editor";
  return (feature) => (feature === null ? standalone : (roles.get(feature) ?? null));
});

export const roleAtom = atom((get) => get(roleForFeatureAtom)(get(roleFeatureAtom)));

export function canEditRole(role: FeatureRole | null): boolean {
  return role === "editor" || role === "owner";
}

export const canEditRoleAtom = atom((get) => canEditRole(get(roleAtom)));
