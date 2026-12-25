import type { Project } from '../../api/types';
import { treeOf, type Tree } from '../../lib/actors';
import { useI18n } from '../../i18n';
import { AGENT_NAMES } from '../../logic/agents';
import type { MapState } from '../../logic/talkMap';
import { TalkBox } from './TalkBox';

/**
 * Who sent out whom, from the project on the left to the last helper on the
 * right. It is a list in lists, so the browser places it, and the keyboard and
 * a screen reader go through it like through any other.
 */
export function TreeMap({ project, map }: { project: Project; map: MapState }) {
  const agents = map.talks.groups.map(({ agent }) => ({ agent, trees: treeOf(map.talks.actors, agent) }));
  const grow = (trees: Tree[]) => trees.map((tree) => <Node key={tree.actor.id} tree={tree} map={map} />);
  return (
    <>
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
    </>
  );
}

/** Helpers are folded up, because there can be dozens of them. */
function Node({ tree: { actor, helpers, talks }, map }: { tree: Tree; map: MapState }) {
  const { t } = useI18n();
  const isOpen = map.unfolded.includes(actor.id);
  const below = [...talks, ...(isOpen ? helpers : [])];
  return (
    <li>
      <TalkBox actor={actor} map={map}>
        {helpers.length > 0 && (
          <button type="button" className="talk-node__more" aria-expanded={isOpen} onClick={() => map.fold(actor.id)}>
            {t(isOpen ? 'talks.map_fold' : 'talks.helpers', { count: helpers.length })}
          </button>
        )}
      </TalkBox>
      {below.length > 0 && (
        <ul className="talk-branch">
          {below.map((child) => (
            <Node key={child.actor.id} tree={child} map={map} />
          ))}
        </ul>
      )}
    </li>
  );
}
