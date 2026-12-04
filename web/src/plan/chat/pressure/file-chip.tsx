import { FileText } from "lucide-react";
import type { JSX } from "react";
import { Link } from "react-router";

import { Untrusted, visibleControls } from "../visible-controls";

/**
 * A file the run edited or wrote, drawn as the transcript's changed-file chip: the basename is the
 * link, the whole path is the tooltip, and Diff (when the caller has one) follows the chip as the
 * turn footer's quiet link.
 */
export function FileChip({
  path,
  to,
  diffTo,
}: {
  path: string;
  to: string;
  diffTo: string | null;
}): JSX.Element {
  return (
    <span className="rail-file">
      <span className="chat-file-chip" title={visibleControls(path)}>
        <FileText size={13} aria-hidden="true" className="text-muted-foreground" />
        <Link to={to}>
          <Untrusted text={path.split("/").pop() ?? path} />
        </Link>
      </span>
      {diffTo !== null && (
        <Link
          className="plan-button chat-footer-action"
          data-look="quiet"
          data-size="sm"
          to={diffTo}
        >
          Diff
        </Link>
      )}
    </span>
  );
}
