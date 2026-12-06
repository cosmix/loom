import type { OfferView } from "@/plan/api/schema";
import { runOffer } from "@/plan/offers/actions";
import { useOfferGate } from "@/plan/offers/offer-button";
import { DisabledReason, type ButtonLook } from "@/plan/ui/disabled-reason";

const VERIFY_LABEL = "Verify with Claude";
const VERIFY_UNAVAILABLE =
  "Verify with Claude is offered once a plan of this feature has started running.";

/**
 * The To verify lane's action: the checklist's `review_feature` offer (a review session that checks
 * each finding's quote against the documents) under the name of what it does here, or the reason
 * there is no offer. It is always a button; `OfferButton` draws an offer whose handler is not
 * registered yet (the chat panel registers them) as text, which hides the lane's one action.
 */
export function VerifyControl(props: {
  offer: OfferView | undefined;
  look: ButtonLook;
  /** Whether the To verify lane holds a card; with none, there is nothing to say a missing offer blocks. */
  waiting: boolean;
}) {
  const { offer, look, waiting } = props;
  const { hidden, reason } = useOfferGate(offer);
  if (!offer) {
    return waiting ? <p className="plan-fine findings-lane__why">{VERIFY_UNAVAILABLE}</p> : null;
  }
  if (hidden) return null;
  return (
    <DisabledReason reason={reason} look={look} onClick={() => runOffer(offer)}>
      {VERIFY_LABEL}
    </DisabledReason>
  );
}
