import { FileDiff, FolderGit2, GitBranch, History, MousePointer2, SquareKanban, TriangleAlert, type LucideIcon } from 'lucide-react';
import { Component, createRef, useLayoutEffect, useRef, type ReactNode } from 'react';
import type { HistoryPicture } from '../../../api/taskTypes';
import { useI18n } from '../../../i18n';
import type { Step } from '../../../lib/film';
import { places, play, type Places } from '../../../lib/flip';
import type { BoardPart } from '../../../logic/boardParts';
import type { Tab } from '../../../logic/project';
import { useShell } from '../../../logic/shell';
import { useKit } from '../../../parts/kit';
import { PartSwitch } from '../../board/BoardTools';
import '../../rehearsal/rehearsal.css';
import { PROJECT } from './sample';

export interface SceneProps {
  /** Both count from 0. */
  step: number;
  beat: number;
  /** Nothing moves: show what was and what is. */
  still: boolean;
}

type Dot = HistoryPicture['dots'][number];
export const dot = (id: string, subject: string, ...parents: string[]): Dot => ({ id, subject, parents, from: null });

/** `{ main: 'a2', 'origin/main': 'a1' }` as Git would write it. */
export function picture(branch: string, dots: Dot[], names: Record<string, string>): HistoryPicture {
  return {
    dots,
    branch,
    head: names[branch] ?? null,
    pointers: Object.entries(names).map(([name, commit]) => ({
      name: `refs/${name.startsWith('origin/') ? 'remotes' : 'heads'}/${name}`,
      commit,
    })),
    staged: [],
    unstaged: [],
    staged_total: 0,
    unstaged_total: 0,
  };
}

interface MovingProps {
  moment: string;
  className?: string;
  children: ReactNode;
}

/**
 * Everything with a `data-key` moves from where it was to where it is, whenever
 * `moment` changes. It is the movement of the rehearsals, `lib/flip.ts`. A
 * class, because only those see the page just before it changes.
 */
export class Moving extends Component<MovingProps> {
  box = createRef<HTMLDivElement>();
  stop = () => {};

  override getSnapshotBeforeUpdate(last: MovingProps): Places | null {
    if (last.moment === this.props.moment) return null;
    this.stop();
    return places(this.box.current!);
  }

  override componentDidUpdate(_: MovingProps, __: unknown, before: Places | null) {
    if (before) this.stop = play(this.box.current!, before);
  }

  override componentWillUnmount() {
    this.stop();
  }

  override render() {
    return (
      <div ref={this.box} className={`film-moving ${this.props.className ?? ''}`}>
        {this.props.children}
      </div>
    );
  }
}

const VIEWS: readonly Tab[] = ['changes', 'history', 'branches'];
const ICONS: Partial<Record<Tab, LucideIcon>> = {
  changes: FileDiff,
  history: History,
  branches: GitBranch,
  conflicts: TriangleAlert,
  board: SquareKanban,
};

/** A small window of the program with an invented project. */
export function Frame({ view, branch = 'main', tools, children, boardPart }: {
  view: Tab; branch?: string; tools?: ReactNode; children: ReactNode; boardPart?: BoardPart;
}) {
  const { t } = useI18n();
  const { Views, names } = useKit();
  const { settings } = useShell();
  const glass = settings.interface === 'glass';
  // Conflicts come first, as in the program. The rest would only take room.
  const views = VIEWS.includes(view) ? VIEWS : view === 'conflicts' ? [view, ...VIEWS] : [...VIEWS, view];
  const nav = (
    <div className="film-window__views">
      <Views
        label={t('common.views')}
        value={view}
        options={views.map((id) => {
          // In the glass interface the views have no pictures, as long as they are at the top.
          const Icon = glass ? undefined : ICONS[id];
          return {
            id,
            label: <>{Icon && <Icon size={16} aria-hidden />}<span>{t(`tab.${id}`)}</span></>,
          };
        })}
        onChange={() => {}}
      />
    </div>
  );
  return (
    <div className="film-window">
      <header>
        <FolderGit2 size={20} aria-hidden />
        <div className="film-window__name">
          <strong>{PROJECT}</strong>
          <span className={names.muted}>
            <GitBranch size={13} aria-hidden /> {branch}
          </span>
        </div>
        {glass && nav}
        <div className="film-window__tools">{tools}</div>
      </header>
      {!glass && nav}
      {boardPart && <div className="film-window__parts"><PartSwitch value={boardPart} onChange={() => {}} /></div>}
      <div className="film-window__body">{children}</div>
    </div>
  );
}

/** A message at the edge, as after every action. */
export function Told({ icon: Icon, children }: { icon: LucideIcon; children: ReactNode }) {
  return (
    <p className="film-told">
      <Icon size={16} aria-hidden /> <span>{children}</span>
    </p>
  );
}

interface AskedProps {
  title: string;
  line?: string;
  /** The word on the button. It has to be the one that the program uses. */
  confirm: string;
  children?: ReactNode;
}

/** The program asks before it does something, and so does the guide. */
export function Asked({ title, line, confirm, children }: AskedProps) {
  const { t } = useI18n();
  const { Button, names } = useKit();
  return (
    <div className="film-question film-in">
      <h3>{title}</h3>
      {line && <p className={names.muted}>{line}</p>}
      {children}
      <div className="film-question__foot">
        <Button>{t('common.cancel')}</Button>
        <span data-at="agree">
          <Button kind="primary">{confirm}</Button>
        </span>
      </div>
    </div>
  );
}

/**
 * Shows where to click. It is a picture: what it presses is `inert`. Every step
 * has a pointer of its own (`key`), so none is left over from the one before.
 */
export function Pointer({ beats, beat }: { beats: Step; beat: number }) {
  const arrow = useRef<HTMLSpanElement>(null);
  const at = useRef<{ x: number; y: number } | null>(null);
  const point = beats[beat]?.point;
  const isWanted = beats.some(({ point }) => point);
  useLayoutEffect(() => {
    const element = arrow.current;
    const box = element?.parentElement;
    if (!element || !box) return;
    const target = point ? box.querySelector<HTMLElement>(`[data-at="${point}"], [data-key="${point}"]`) : null;
    // In a narrow window some of it is left out.
    if (!target?.checkVisibility()) return;
    const frame = box.getBoundingClientRect();
    const { left, top, width, height } = target.getBoundingClientRect();
    const to = { x: left - frame.left + Math.min(width * 0.6, 90), y: top - frame.top + height * 0.6 };
    const from = at.current ?? { x: to.x + 90, y: to.y + 70 };
    const put = ({ x, y }: { x: number; y: number }) => `translate(${x}px, ${y}px)`;
    const time = beats[beat]!.ms;
    element.animate(
      [
        { transform: put(from), opacity: at.current ? 1 : 0, easing: 'cubic-bezier(.3, 0, .1, 1)' },
        { transform: put(to), opacity: 1, offset: 0.65 },
        { transform: `${put(to)} scale(.82)`, opacity: 1, offset: 0.82 },
        { transform: put(to), opacity: 1 },
      ],
      { duration: time, fill: 'forwards' },
    );
    const pressed = { filter: 'brightness(.86)', offset: 0.86 };
    target.animate([{ filter: 'none' }, { filter: 'none', offset: 0.78 }, pressed, { filter: 'none' }], { duration: time });
    at.current = to;
  }, [point, beat]);
  useLayoutEffect(() => {
    // It leaves when there is nothing more to click in this step.
    const element = arrow.current;
    if (!element || !at.current || beats.slice(beat).some(({ point }) => point)) return;
    const transform = `translate(${at.current.x}px, ${at.current.y}px)`;
    element.animate([{ opacity: 1, transform }, { opacity: 0, transform }], { duration: 400, delay: 500, fill: 'both' });
  }, [beat]);
  if (!isWanted) return null;
  return (
    <span ref={arrow} className="film-pointer" aria-hidden>
      <MousePointer2 size={26} />
    </span>
  );
}
