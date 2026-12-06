import { useAtomValue, useStore } from "jotai";
import { MessageCircle } from "lucide-react";
import { useEffect, useId, useState } from "react";
import { Link, Navigate, useLocation } from "react-router";

import { useFileSocket } from "@/plan/files/api";
import { useDocsRoot } from "@/plan/files/docs-root";
import { DraftsShelf } from "@/plan/home/drafts-shelf";
import { FeatureCards } from "@/plan/home/feature-card";
import { StandaloneShelf } from "@/plan/home/standalone-shelf";
import {
  authorBlockReasonAtom,
  canAuthorAtom,
  featuresAtom,
  projectAtom,
  serverInfoAtom,
  standaloneAtom,
} from "@/plan/state/atoms";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { LoomDoodle } from "@/plan/ui/doodle";
import { LoadState } from "@/plan/ui/load-state";

import "./home.css";

let autoOpened = false;

export function resetHomeAutoOpen() {
  autoOpened = false;
}

function StartConversation() {
  const canAuthor = useAtomValue(canAuthorAtom);
  const blockReason = useAtomValue(authorBlockReasonAtom);

  if (canAuthor) {
    return (
      <Link to="/new" data-look="primary" className="plan-button invitation__cta">
        <MessageCircle aria-hidden="true" />
        Start a conversation
      </Link>
    );
  }

  // The server's reason is the control's one explanation; no second line repeats it.
  return (
    <DisabledReason
      reason={blockReason ?? "Authoring is unavailable"}
      look="primary"
      onClick={() => {}}
    >
      Start a conversation
    </DisabledReason>
  );
}

export function InvitationCard({ empty }: { empty: boolean }) {
  const headingId = useId();

  return (
    <section
      aria-labelledby={headingId}
      data-doodle-host
      data-empty={empty || undefined}
      className="invitation"
    >
      <div className="invitation__art">
        <LoomDoodle />
      </div>
      <div className="invitation__text">
        {empty && <p className="invitation__empty">No features yet.</p>}
        <h2 id={headingId} className="invitation__title">
          Start something new
        </h2>
        <p className="invitation__lead">
          Bring a rough idea. Loom talks it through with you, then shapes it into a feature with its
          own spec, or a single plan.
        </p>
      </div>
      <div className="invitation__act">
        <StartConversation />
        <p className="plan-fine invitation__note">Nothing is written until you say so.</p>
      </div>
    </section>
  );
}

function LoadedHome() {
  useFileSocket(useStore());
  const location = useLocation();
  const features = useAtomValue(featuresAtom);
  const standalone = useAtomValue(standaloneAtom);
  const mayCreate = useAtomValue(serverInfoAtom)?.hosted?.may_create ?? true;
  const root = useDocsRoot();
  const empty = features.length === 0 && standalone.length === 0;
  const [destination] = useState(() => {
    const [feature] = features;
    return location.key === "default" &&
      !autoOpened &&
      standalone.length === 0 &&
      features.length === 1 &&
      feature
      ? `/f/${encodeURIComponent(feature.feature)}`
      : null;
  });

  useEffect(() => {
    // Consume navigation arrivals too, after commit so Strict Mode keeps its destination.
    autoOpened = true;
  }, []);

  if (destination) return <Navigate to={destination} replace />;
  const lead = mayCreate ? <InvitationCard empty={empty} /> : null;

  return (
    <div className="home" data-empty={empty || undefined}>
      {!empty && (
        <div className="home__head">
          <p className="plan-eyebrow">{root}/ in this repository</p>
          <h2 className="plan-page-title">Features</h2>
        </div>
      )}
      <DraftsShelf />
      {features.length > 0 ? (
        <FeatureCards lead={lead} />
      ) : (
        <div className="card-grid">
          <div className="card-grid__lead">
            {lead ?? <p className="plan-empty">No features yet.</p>}
          </div>
        </div>
      )}
      {!empty && <StandaloneShelf />}
    </div>
  );
}

export function HomeRoute() {
  const project = useAtomValue(projectAtom);
  if (project === null) return <LoadState state="loading" title="Loading your project" />;
  return <LoadedHome />;
}
