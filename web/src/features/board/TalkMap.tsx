import { Maximize, Minus, Plus } from 'lucide-react';
import { useState } from 'react';
import type { Project, WorkActor } from '../../api/types';
import { useI18n } from '../../i18n';
import { treeOf, type Tree } from '../../lib/actors';
import { AGENT_NAMES } from '../../logic/agents';
import { talkName } from '../../logic/cardWords';
import { useActorLine, type Conversations } from '../../logic/conversations';
import { useSheet } from '../../logic/sheet';
import { useKit } from '../../parts/kit';
import { BesideLine } from './Background';
import { Presence } from './Presence';
import './map.css';

interface Props {
  project: Project;
  talks: Conversations;
  onOpen: (actor: WorkActor) => void;
}

/**
 * Who sent out whom, from the project on the left to the last helper on the
 * right. It is a list in lists, so the browser places it, and the keyboard and
 * a screen reader go through it like through any other.
 */
export default function TalkMap({ project, talks, onOpen }: Props) {
  const { t, percent } = useI18n();
  const { Button, IconButton } = useKit();
  const { area, sheet, scale, smaller, larger, fit, handlers } = useSheet();
  const agents = talks.groups.map(({ agent }) => ({ agent, trees: treeOf(talks.actors, agent) }));
  const grow = (trees: Tree[]) => trees.map((tree) => <Node key={tree.actor.id} tree={tree} onOpen={onOpen} />);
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
        <div className="talk-map__sheet" ref={sheet} style={{ zoom: scale }}>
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
        </div>
      </div>
    </div>
  );
}

/** Helpers are folded up, because there can be dozens of them. */
function Node({ tree: { actor, helpers, talks }, onOpen }: { tree: Tree; onOpen: (actor: WorkActor) => void }) {
  const { t } = useI18n();
  const { names } = useKit();
  const line = useActorLine();
  const [open, setOpen] = useState(false);
  const below = [...talks, ...(open ? helpers : [])];
  return (
    <li>
      <div className="talk-node" data-going={actor.going || undefined}>
        <button type="button" className="actor__name" onClick={() => onOpen(actor)}>
          {talkName(actor, t)}
        </button>
        <Presence actor={actor} />
        <BesideLine actor={actor} />
        <span className={names.muted}>{line(actor)}</span>
        {helpers.length > 0 && (
          <button type="button" className="talk-node__more" aria-expanded={open} onClick={() => setOpen(!open)}>
            {t(open ? 'talks.map_fold' : 'talks.helpers', { count: helpers.length })}
          </button>
        )}
      </div>
      {below.length > 0 && (
        <ul className="talk-branch">
          {below.map((child) => (
            <Node key={child.actor.id} tree={child} onOpen={onOpen} />
          ))}
        </ul>
      )}
    </li>
  );
}
