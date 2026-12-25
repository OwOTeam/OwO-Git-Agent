import { Maximize, Minus, Plus } from 'lucide-react';
import { useState, type CSSProperties } from 'react';
import type { Project, WorkActor, WorkBond } from '../../api/types';
import { useI18n } from '../../i18n';
import { treeOf, type ActorId, type Tree } from '../../lib/actors';
import { keyOf } from '../../lib/bonds';
import { AGENT_NAMES } from '../../logic/agents';
import type { BoardState } from '../../logic/board';
import { talkName } from '../../logic/cardWords';
import { useActorLine, type Conversations } from '../../logic/conversations';
import { useSheet } from '../../logic/sheet';
import { useKit } from '../../parts/kit';
import { BesideLine } from './Background';
import { BondWindow, ClashLines } from './Bonds';
import { MapLines } from './MapLines';
import { Presence } from './Presence';
import './map.css';

interface Props {
  project: Project;
  state: BoardState;
  talks: Conversations;
}

/** Between two columns. With lines, there is room for three of them beside each other. */
const GAP = 40;
const WIDE_GAP = 96;

/**
 * Who sent out whom, from the project on the left to the last helper on the
 * right. It is a list in lists, so the browser places it, and the keyboard and
 * a screen reader go through it like through any other.
 */
export default function TalkMap({ project, state, talks }: Props) {
  const { t, percent } = useI18n();
  const { Button, IconButton, names } = useKit();
  const { open } = state.parts;
  const { area, sheet, scale, smaller, larger, fit, handlers } = useSheet();
  const agents = talks.groups.map(({ agent }) => ({ agent, trees: treeOf(talks.actors, agent) }));
  /** Helpers are folded up, because there can be dozens of them. */
  const [unfolded, setUnfolded] = useState<string[]>([]);
  const [bond, setBond] = useState<WorkBond | null>(null);
  const context: Context = {
    talks,
    unfolded,
    fold: (id) => setUnfolded((now) => (now.includes(id) ? now.filter((one) => one !== id) : [...now, id])),
    onOpen: open,
  };
  const grow = (trees: Tree[]) => trees.map((tree) => <Node key={tree.actor.id} tree={tree} context={context} />);
  /** One window after the other, and not one on top of the other. */
  const see = (id: ActorId) => {
    setBond(null);
    open(id);
  };
  const nameOf = (id: ActorId) => talkName(talks.named(id)!, t);
  const lines = talks.drawn.map((one) => ({
    between: [keyOf(one.between[0]), keyOf(one.between[1])] as [string, string],
    clash: one.clash,
    label: t(one.clash ? 'talks.line_clash' : 'talks.line', { one: nameOf(one.between[0]), other: nameOf(one.between[1]) }),
    onOpen: () => setBond(one),
  }));
  const gap = lines.length ? WIDE_GAP : GAP;
  return (
    <div className="talk-map">
      <div className="talk-map__bar">
        <div className="talk-map__zoom" role="group" aria-label={t('preview.zoom')}>
          <IconButton icon={Minus} label={t('preview.smaller')} disabled={!smaller} onClick={() => smaller?.()} />
          <span className="talk-map__scale">{percent(scale, 1)}</span>
          <IconButton icon={Plus} label={t('preview.larger')} disabled={!larger} onClick={() => larger?.()} />
        </div>
        <Button kind="quiet" icon={Maximize} onClick={fit}>
          {t('talks.map_fit')}
        </Button>
      </div>
      <div className="talk-map__area" ref={area} role="region" aria-label={t('talks.way_map')} tabIndex={0} {...handlers}>
        <div className="talk-map__sheet" ref={sheet} style={{ zoom: scale, '--map-gap': `${gap}px` } as CSSProperties}>
          <div className="talk-node talk-node--root">
            <strong>{project.name}</strong>
          </div>
          <ul className="talk-branch">
            {agents.length === 1
              ? grow(agents[0]!.trees)
              : agents.map(({ agent, trees }) => (
                  <li key={agent}>
                    <div className="talk-node talk-node--root">
                      <strong>{AGENT_NAMES[agent]}</strong>
                    </div>
                    <ul className="talk-branch">{grow(trees)}</ul>
                  </li>
                ))}
          </ul>
          <MapLines sheet={sheet} scale={scale} gap={gap} lines={lines} />
        </div>
      </div>
      <p className={names.muted}>{t(lines.length ? 'talks.map_lines' : 'talks.map_solid')}</p>
      {bond && <BondWindow bond={bond} state={state} talks={talks} onClose={() => setBond(null)} onOpen={see} />}
    </div>
  );
}

interface Context {
  talks: Conversations;
  /** Whose helpers are shown. */
  unfolded: string[];
  fold: (id: string) => void;
  onOpen: (actor: WorkActor) => void;
}

function Node({ tree: { actor, helpers, talks }, context }: { tree: Tree; context: Context }) {
  const { t } = useI18n();
  const { names } = useKit();
  const line = useActorLine();
  const open = context.unfolded.includes(actor.id);
  const below = [...talks, ...(open ? helpers : [])];
  return (
    <li>
      <div className="talk-node" data-box={keyOf(actor)} data-going={actor.going || undefined}>
        <button type="button" className="actor__name" onClick={() => context.onOpen(actor)}>
          {talkName(actor, t)}
        </button>
        <Presence actor={actor} />
        <ClashLines actor={actor} talks={context.talks} />
        <BesideLine actor={actor} />
        <span className={names.muted}>{line(actor)}</span>
        {helpers.length > 0 && (
          <button type="button" className="talk-node__more" aria-expanded={open} onClick={() => context.fold(actor.id)}>
            {t(open ? 'talks.map_fold' : 'talks.helpers', { count: helpers.length })}
          </button>
        )}
      </div>
      {below.length > 0 && (
        <ul className="talk-branch">
          {below.map((child) => (
            <Node key={child.actor.id} tree={child} context={context} />
          ))}
        </ul>
      )}
    </li>
  );
}
