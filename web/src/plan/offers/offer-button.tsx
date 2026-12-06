import { useAtomValue } from "jotai/react";

import type { OfferView } from "@/plan/api/schema";
import { Untrusted } from "@/plan/chat/visible-controls";
import { canEditRole, roleFeatureAtom, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { offerAction, runOffer } from "@/plan/offers/actions";
import {
  authorBlockReasonAtom,
  hostedStoppingReasonAtom,
  serverInfoAtom,
} from "@/plan/state/atoms";
import { type ButtonLook, DisabledReason } from "@/plan/ui/disabled-reason";

/**
 * Whether the reader may use an offer, and what blocks it: the role gate and the reason an offer's
 * button is disabled (the offer's own, else the hosted stop or read-only reason, else the
 * authoring block). `offer` is undefined where the surface draws a button for a missing offer.
 */
export function useOfferGate(offer: OfferView | undefined): {
  hidden: boolean;
  reason: string | null;
} {
  const authorReason = useAtomValue(authorBlockReasonAtom);
  const server = useAtomValue(serverInfoAtom);
  const stoppingReason = useAtomValue(hostedStoppingReasonAtom);
  const routeFeature = useAtomValue(roleFeatureAtom);
  const roleForFeature = useAtomValue(roleForFeatureAtom);
  const blocked = server?.hosted ? (stoppingReason ?? server.read_only[0]?.message) : authorReason;
  return {
    hidden: !canEditRole(roleForFeature(offer?.feature ?? routeFeature)),
    reason: offer?.blocked_reason ?? blocked ?? null,
  };
}

/**
 * A registered action makes the offer a button that respects the authoring
 * block; with none registered (every offer until plan 9) it reads as text.
 *
 * An offer is secondary unless its owner says otherwise: only the surface that draws
 * `checklist.primary` passes `look="primary"`, so a screen holds one primary at most. `size="sm"`
 * is the row variant for an offer inside a list row.
 */
export function OfferButton({
  offer,
  look = "secondary",
  size,
}: {
  offer: OfferView;
  look?: ButtonLook;
  size?: "sm";
}) {
  const { hidden, reason } = useOfferGate(offer);
  if (hidden) return null;
  if (!offerAction(offer.kind)) return <Untrusted text={offer.label} />;
  return (
    <DisabledReason reason={reason} look={look} size={size} onClick={() => runOffer(offer)}>
      <Untrusted text={offer.label} />
    </DisabledReason>
  );
}
