import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type Dispatch,
  type RefObject,
  type SetStateAction,
} from "react";

/*
 * What the threads in one comments panel share: which one composer (a reply or an edit) is open,
 * so the sheet holds a single primary button, and where the announcement and focus go when a
 * resolved thread leaves the list. Threads outside a panel (the summary view) keep their own.
 */
type PanelState = {
  composer: string | null;
  setComposer: Dispatch<SetStateAction<string | null>>;
  resolved: (thread: string, message: string) => void;
};

const PanelContext = createContext<PanelState | null>(null);
export const PanelProvider = PanelContext.Provider;

/** The open composer's id: opening one closes the panel's other, whose draft is dropped. */
export function useComposerOpen(id: string): [boolean, (open: boolean) => void] {
  const panel = useContext(PanelContext);
  const [local, setLocal] = useState(false);
  const setComposer = panel?.setComposer;
  const set = useCallback(
    (open: boolean) => {
      if (!setComposer) setLocal(open);
      else setComposer((current) => (open ? id : current === id ? null : current));
    },
    [id, setComposer],
  );
  return [panel ? panel.composer === id : local, set];
}

/** Tells the panel a thread was resolved or reopened; undefined outside a panel. */
export function usePanelResolved() {
  return useContext(PanelContext)?.resolved;
}

const threadElements = (root: HTMLElement) => [
  ...root.querySelectorAll<HTMLElement>("[data-thread-id]"),
];

type Departure = { id: string; next: string | null };

/**
 * The panel's shared state. When a thread is resolved or reopened and the filter takes it out of
 * the list, its own status and focused button go with it: the panel announces the change and puts
 * focus on the next thread (the previous one at the end, else the panel).
 */
export function usePanelState(list: RefObject<HTMLElement | null>, shown: unknown) {
  const [composer, setComposer] = useState<string | null>(null);
  const [announcement, setAnnouncement] = useState("");
  const [departure, setDeparture] = useState<Departure | null>(null);
  const resolved = useCallback(
    (thread: string, message: string) => {
      const ids = list.current ? threadElements(list.current).map((el) => el.dataset.threadId) : [];
      const at = ids.indexOf(thread);
      setAnnouncement(message);
      setDeparture({ id: thread, next: ids[at + 1] ?? ids[at - 1] ?? null });
    },
    [list],
  );
  useEffect(() => {
    const root = list.current;
    if (!departure || !root) return;
    const elements = threadElements(root);
    const find = (id: string | null) => elements.find((element) => element.dataset.threadId === id);
    if (!find(departure.id)) (find(departure.next) ?? root).focus();
    setDeparture(null);
  }, [departure, shown, list]);
  const value = useMemo(() => ({ composer, setComposer, resolved }), [composer, resolved]);
  return { value, announcement };
}
