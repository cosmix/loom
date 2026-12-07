import { useMemo, type JSX, type ReactNode, type RefObject } from "react";

import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { DiffView } from "@/plan/diff/diff-view";
import { BuiltDiff } from "@/plan/review/built-diff";
import { useSelectedDiff } from "@/plan/review/changed-since-data";
import { shortSha } from "@/plan/review/changed-since-parts";
import { returnFocusTo } from "@/plan/review/focus-return";
import { LoadState } from "@/plan/ui/load-state";

import type { Found } from "./settled-lookup";

/** What the dialog compares with the file now: the settled version, or a section as it stood
 *  at the last commit before a plan was built from it. */
export type Comparison =
  | { kind: "settled"; found: Found }
  | { kind: "build"; slug: string; commit: string };

/** The review module's commit comparison: the settled commit's text against the file now. */
function SettledDiff({ path, commit }: { path: string; commit: string }): JSX.Element {
  const selection = useMemo(
    () => ({ path, ref: { commit, name: "the settled version" } }),
    [path, commit],
  );
  const { load, retry } = useSelectedDiff(selection);
  if (!load) return <LoadState state="loading" size="compact" title="Loading the comparison" />;
  if ("error" in load) {
    return (
      <LoadState
        state="error"
        size="compact"
        title="The comparison did not load"
        message={visibleControls(load.error)}
        action={{ label: "Retry", onClick: retry }}
      />
    );
  }
  return <DiffView path={path} before={load.before} after={load.after} />;
}

function SettledContent({ path, found }: { path: string; found: Found }): JSX.Element {
  if (found.kind === "commit") {
    return (
      <>
        <DialogDescription>
          From the settled version (commit <Untrusted text={shortSha(found.commit)} />) to the
          current file.
        </DialogDescription>
        <SettledDiff path={path} commit={found.commit} />
      </>
    );
  }
  return (
    <>
      <DialogDescription>From the settled version to the current file.</DialogDescription>
      <DiffView path={path} {...found.view} allowSourceAttachment={false} />
    </>
  );
}

function titleAndBody(path: string, comparison: Comparison): { title: ReactNode; body: ReactNode } {
  if (comparison.kind === "settled") {
    return {
      title: "Since this document was settled",
      body: <SettledContent path={path} found={comparison.found} />,
    };
  }
  return {
    title: <Untrusted text={`Changed after ${comparison.slug} was built`} />,
    body: (
      <>
        <DialogDescription>
          From the last commit before the build date to the current file. <Untrusted text={path} />
        </DialogDescription>
        <BuiltDiff section={path} commit={comparison.commit} />
      </>
    ),
  };
}

/**
 * One comparison of `path` against the file now, in a dialog over the page. Closing returns focus
 * to `opener`, the control that offered it.
 */
export function ChangesDialog(props: {
  path: string;
  comparison: Comparison;
  opener: RefObject<HTMLElement | null>;
  onClose: () => void;
}): JSX.Element {
  const { path, comparison, opener, onClose } = props;
  const { title, body } = titleAndBody(path, comparison);
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent
        className="flex max-h-[90vh] flex-col overflow-auto sm:max-w-5xl motion-reduce:animate-none"
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          returnFocusTo(opener.current);
        }}
      >
        <DialogTitle>{title}</DialogTitle>
        {body}
      </DialogContent>
    </Dialog>
  );
}
