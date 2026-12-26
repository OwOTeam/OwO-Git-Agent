import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { pageTop } from '../../lib/windows';
import { openTab } from '../../logic/openTab';
import type { Tab } from '../../logic/project';
import { useKit } from '../../parts/kit';

interface Stop {
  /** Texts are `tour.<id>` and `tour.<id>_text`. */
  id: string;
  /** Value of `data-tour`. The first one that is visible is lit up. */
  target: string;
  /** A place inside of the view. Until something is there, `target` is lit up. */
  inside?: string;
  /** View that has to be open. */
  view?: string;
}

const STOPS: Stop[] = [
  { id: 'projects', target: 'projects' },
  { id: 'find', target: 'find' },
  { id: 'changes', target: 'view-changes', view: 'changes' },
  { id: 'history', target: 'view-history', view: 'history' },
  { id: 'branches', target: 'view-branches', view: 'branches' },
  { id: 'board', target: 'view-board', view: 'board' },
  { id: 'lanes', target: 'view-board', inside: 'board-lanes', view: 'board' },
  { id: 'marks', target: 'view-board', inside: 'board-help', view: 'board' },
  { id: 'talks', target: 'view-board', inside: 'board-parts', view: 'board' },
  { id: 'github', target: 'view-github', view: 'github' },
  { id: 'files', target: 'files' },
  { id: 'sync', target: 'sync' },
  { id: 'menus', target: 'project' },
  { id: 'terminal', target: 'terminal' },
  { id: 'ask', target: 'ask' },
  { id: 'settings', target: 'settings' },
];

const visible = (name: string) =>
  [...document.querySelectorAll<HTMLElement>(`[data-tour~="${name}"]`)].find(
    (element) => element.checkVisibility({ visibilityProperty: true }) && element.getBoundingClientRect().width > 0,
  );

/** The view that is open. On a phone it can be one of those behind "More". */
const openView = () =>
  (document.querySelector<HTMLElement>('[data-tour*="view-"][aria-selected=true]')?.dataset.tour?.replace('view-', '') ??
    document.querySelector<HTMLElement>('.more-views > [data-current]')?.dataset.current ??
    null) as Tab | null;

const GAP = 12;
const ROOM = 6;

/**
 * Leads through the real window: a light on the place, and a card beside it.
 * It covers everything, so nothing below can be clicked and nothing changes.
 */
export function Tour({ projects, onLeave }: { projects: Project[]; onLeave: () => void }) {
  const { t } = useI18n();
  const { Button, names } = useKit();
  // What is not on the screen, such as the sidebar on a phone, is left out.
  const [stops] = useState(() => STOPS.filter((stop) => visible(stop.target)));
  const [at, setAt] = useState(0);
  const [before] = useState(() => openView() ?? 'changes');
  const [light, setLight] = useState<DOMRect | null>(null);
  const [place, setPlace] = useState({ left: GAP, top: GAP });
  const dialog = useRef<HTMLDialogElement>(null);
  const card = useRef<HTMLDivElement>(null);
  const next = useRef<HTMLDivElement>(null);
  const stop = stops[at];
  const last = at === stops.length - 1;
  /** Whoever was shown around finds what was open before, and not the last view that was lit up. */
  const leave = () => {
    onLeave();
    if (before === openView()) return;
    const tab = visible(`view-${before}`);
    if (tab?.getAttribute('role') === 'tab') return tab.click();
    // Behind "More" there is nothing to click. Only the project that is open listens.
    for (const project of projects) openTab(project, before);
  };

  useEffect(() => {
    dialog.current!.showModal();
    return () => dialog.current?.close();
  }, []);
  useEffect(() => {
    if (!stop) {
      leave();
      return;
    }
    if (stop.view) {
      const tab = visible(`view-${stop.view}`);
      if (tab?.getAttribute('aria-selected') === 'false') tab.click();
    }
    const place = () => (stop.inside && visible(stop.inside)) || visible(stop.target);
    const measure = () => setLight(place()?.getBoundingClientRect() ?? null);
    measure();
    next.current?.querySelector<HTMLElement>('button:last-child')?.focus();
    // The view that was opened may move things.
    const timer = setInterval(measure, 200);
    addEventListener('resize', measure);
    return () => {
      clearInterval(timer);
      removeEventListener('resize', measure);
    };
  }, [stop]);
  useLayoutEffect(() => {
    if (!light || !card.current) return;
    const { offsetWidth: width, offsetHeight: height } = card.current;
    const inside = (value: number, size: number, all: number) => Math.max(GAP, Math.min(value, all - size - GAP));
    const below = light.bottom + ROOM + GAP;
    const above = light.top - ROOM - GAP - height;
    if (below + height <= innerHeight - GAP) setPlace({ left: inside(light.left, width, innerWidth), top: below });
    else if (above >= pageTop() + GAP) setPlace({ left: inside(light.left, width, innerWidth), top: above });
    else {
      // A tall place, such as the list of projects: beside it.
      const right = light.right + ROOM + GAP;
      const left = right + width <= innerWidth - GAP ? right : light.left - ROOM - GAP - width;
      setPlace({ left: inside(left, width, innerWidth), top: Math.max(pageTop() + GAP, inside(light.top, height, innerHeight)) });
    }
  }, [light?.left, light?.top, light?.width, light?.height, at]);

  if (!stop) return null;
  return (
    <dialog
      ref={dialog}
      className="tour"
      aria-label={t('guide.tour')}
      onCancel={(event) => {
        event.preventDefault();
        leave();
      }}
      onKeyDown={(event) => {
        if (event.key === 'ArrowRight' && !last) setAt(at + 1);
        if (event.key === 'ArrowLeft' && at > 0) setAt(at - 1);
      }}
    >
      {light && (
        <div
          className="tour__light"
          style={{
            left: light.left - ROOM,
            top: light.top - ROOM,
            width: light.width + 2 * ROOM,
            height: light.height + 2 * ROOM,
          }}
        />
      )}
      <div ref={card} className="tour__card" style={place} aria-live="polite">
        <h2>{t(`tour.${stop.id}`)}</h2>
        <p>{t(`tour.${stop.id}_text`)}</p>
        <div ref={next} className="tour__foot">
          <span className={names.muted}>{t('guide.place', { at: at + 1, of: stops.length })}</span>
          <Button kind="quiet" onClick={leave}>
            {t('guide.skip_tour')}
          </Button>
          {at > 0 && <Button onClick={() => setAt(at - 1)}>{t('common.back')}</Button>}
          <Button kind="primary" onClick={() => (last ? leave() : setAt(at + 1))}>
            {t(last ? 'guide.finish_tour' : 'common.next')}
          </Button>
        </div>
      </div>
    </dialog>
  );
}
