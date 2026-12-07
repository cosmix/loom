import { useAtomValue } from "jotai/react";
import { ArrowLeftIcon, LightbulbIcon } from "lucide-react";
import { useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";

import { Dialog, DialogContent, DialogDescription } from "@/components/ui/dialog";
import { useMediaQuery } from "@/lib/use-media-query";
import { useDocsRoot } from "@/plan/files/docs-root";
import { TopicFooter } from "@/plan/help/help-dialog-footer";
import { focusTabStop, TopicNavigation } from "@/plan/help/help-dialog-nav";
import { useHelpSearch, type HelpSearch } from "@/plan/help/help-search";
import { PinnedScene } from "@/plan/help/pinned-scene";
import { PLANNER_HELP_TOPICS, type PlannerHelpTopic } from "@/plan/help/topics";
import { readingFaceAtom, readingSizeAtom } from "@/plan/settings/preferences";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import "./help-dialog.css";
import "./help-dialog-topic.css";

/**
 * Under 880px the dialog is one column: the topic list, and a topic opened over it. The rail and
 * the pane stand side by side only where the pane holds a scene's 544px canvas (pinned-scene.css)
 * beside a 240px rail. The stylesheets read the layout from `data-layout`, so this is the one
 * breakpoint.
 */
export const NARROW_HELP = "(max-width: 879px)";

export function PlannerHelpDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const face = useAtomValue(readingFaceAtom);
  const size = useAtomValue(readingSizeAtom);
  const narrow = useMediaQuery(NARROW_HELP);
  // Keyboard and header openers share this dialog, which has no Radix trigger.
  const returnFocus = useRef<HTMLElement | null>(null);
  const search = useHelpSearch(open);
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        data-loom-plan
        data-reading-face={face}
        data-reading-size={String(size)}
        data-layout={narrow ? "narrow" : "wide"}
        className="planner-help"
        onEscapeKeyDown={search.onEscape}
        onOpenAutoFocus={(event) => {
          returnFocus.current =
            document.activeElement instanceof HTMLElement ? document.activeElement : null;
          search.setQuery("");
          // Focus starts on the topic rows, where the arrow keys work, not in the search field,
          // which would raise a phone's keyboard over the list.
          const dialog = event.currentTarget instanceof HTMLElement ? event.currentTarget : null;
          if (focusTabStop(dialog)) event.preventDefault();
        }}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          returnFocus.current?.focus();
        }}
      >
        <DialogDescription className="sr-only">
          A guide to planning, reading, and running your work in Loom.
        </DialogDescription>
        <HelpBrowser search={search} narrow={narrow} />
      </DialogContent>
    </Dialog>
  );
}

function matchingTopics(query: string): PlannerHelpTopic[] {
  const needle = query.trim().toLowerCase();
  return PLANNER_HELP_TOPICS.filter((item) =>
    [item.label, item.description, item.intro].some((text) => text.toLowerCase().includes(needle)),
  );
}

/** A narrow dialog's Back: the list returns with focus on the row of the topic just left. */
function useBackToList(reading: boolean, setReading: (reading: boolean) => void) {
  const rail = useRef<HTMLElement>(null);
  const returning = useRef(false);
  useLayoutEffect(() => {
    if (!returning.current) return;
    returning.current = false;
    focusTabStop(rail.current);
  }, [reading]);
  const back = () => {
    returning.current = true;
    setReading(false);
  };
  return { rail, back };
}

function HelpBrowser({ search, narrow }: { search: HelpSearch; narrow: boolean }) {
  const [selected, setSelected] = useState<PlannerHelpTopic | null>(null);
  // A narrow dialog shows the list until a topic is opened, and the list again after Back.
  const [reading, setReading] = useState(false);
  const { rail, back } = useBackToList(reading, setReading);
  const topics = matchingTopics(search.query);
  const topic = topics.find((item) => item.id === selected?.id) ?? topics[0];
  const listAlone = narrow && !reading;
  const open = (next: PlannerHelpTopic) => {
    setSelected(next);
    setReading(true);
  };
  const clear = <EmptySearch onClear={() => search.setQuery("")} />;
  return (
    <div className="planner-help-browser">
      {(!narrow || listAlone) && (
        <TopicNavigation
          rail={rail}
          search={search}
          topics={topics}
          stop={topic?.id}
          current={listAlone ? undefined : topic?.id}
          alone={listAlone}
          onOpen={open}
          onMove={listAlone ? undefined : setSelected}
          empty={listAlone ? clear : undefined}
        />
      )}
      {!listAlone && (
        <TopicPane
          topic={topic}
          empty={clear}
          onSelect={(next) => {
            search.setQuery("");
            open(next);
          }}
          onBack={narrow ? back : undefined}
        />
      )}
    </div>
  );
}

interface TopicPaneProps {
  topic: PlannerHelpTopic | undefined;
  empty: ReactNode;
  onSelect: (topic: PlannerHelpTopic) => void;
  /** Set while the pane stands alone: it draws the bar that leads back to the list. */
  onBack: (() => void) | undefined;
}

function TopicPane({ topic, empty, onSelect, onBack }: TopicPaneProps) {
  const article = useRef<HTMLElement>(null);
  const titleId = useId();
  const alone = onBack !== undefined;
  // A topic opened over the list takes focus, so its title is announced and the keys scroll it.
  useLayoutEffect(() => {
    const node = article.current;
    if (!node) return;
    node.scrollTop = 0;
    if (alone) node.focus({ preventScroll: true });
  }, [topic?.id, alone]);
  return (
    <div className="planner-help-pane">
      {onBack && (
        <div className="planner-help-bar">
          <DisabledReason reason={null} look="quiet" onClick={onBack}>
            <ArrowLeftIcon aria-hidden="true" />
            All topics
          </DisabledReason>
        </div>
      )}
      {topic ? (
        <article
          ref={article}
          tabIndex={0}
          aria-labelledby={titleId}
          className="planner-help-article"
        >
          <TopicContent key={topic.id} topic={topic} titleId={titleId} />
          <TopicFooter topic={topic} onSelect={onSelect} />
        </article>
      ) : (
        empty
      )}
    </div>
  );
}

function TopicContent({ topic, titleId }: { topic: PlannerHelpTopic; titleId: string }) {
  return (
    <div className="planner-help-content">
      <header className="planner-help-lead">
        <h2 id={titleId} className="plan-page-title">
          {topic.label}
        </h2>
        <p className="planner-help-intro">{topic.intro}</p>
      </header>
      {topic.scenes.map((scene) => (
        <PinnedScene
          key={scene.title}
          title={scene.title}
          notes={scene.notes}
          scale={scene.scale}
          panel={scene.panel}
          fit={scene.fit}
        >
          <scene.Scene />
        </PinnedScene>
      ))}
      {topic.Body && <topic.Body />}
      {topic.tips && topic.tips.length > 0 && <TopicTips tips={topic.tips} />}
    </div>
  );
}

/** `{docs}` in a tip stands for the project's docs root, which a module-level string cannot know. */
function TopicTips({ tips }: { tips: readonly string[] }) {
  const root = useDocsRoot();
  return (
    <aside className="planner-help-tips">
      <LightbulbIcon aria-hidden="true" />
      <div>
        <h3>Good to know</h3>
        <ul>
          {tips.map((tip) => (
            <li key={tip}>{tip.replaceAll("{docs}", root)}</li>
          ))}
        </ul>
      </div>
    </aside>
  );
}

function EmptySearch({ onClear }: { onClear: () => void }) {
  return (
    <div className="planner-help-empty">
      <p role="status">No topics match your search.</p>
      <DisabledReason reason={null} onClick={onClear}>
        Clear search
      </DisabledReason>
    </div>
  );
}
