import { Bot, FolderTree } from 'lucide-react';
import type { MouseEvent } from 'react';
import type { Tree } from '../../api/trees';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useTools } from '../../logic/tools';
import { useFamily } from '../../logic/trees';
import './trees.css';

/** The list of projects is there to switch quickly, not to show everything. */
const MOST = 5;

interface Props {
  project: Project;
  onSelect: (id: string) => void;
  onMenu: (event: MouseEvent, tree: Tree) => void;
}

/**
 * The further folders of a project, below it in the sidebar. Only where one of
 * them or the project is open, so that the list stays short.
 */
export function TreeRows({ project, onSelect, onMenu }: Props) {
  const { t } = useI18n();
  const { of, home, open } = useFamily();
  const tools = useTools();
  if (!open || home(open).id !== project.id) return null;
  // First the one that is open, then those of the user, then those of tasks.
  const order = (tree: Tree) => (tree.project.id === open.id ? 0 : tree.task ? 2 : 1);
  const all = of(project);
  const shown = [...all].sort((a, b) => order(a) - order(b)).slice(0, MOST);
  if (!all.length) return null;
  const rest = all.length - shown.length;
  return (
    <li className="trees-rows">
      <ul aria-label={t('trees.of_project', { project: project.name })}>
        {all
          .filter((tree) => shown.includes(tree))
          .map((tree) => {
            const Icon = tree.task ? Bot : FolderTree;
            return (
              <li key={tree.project.id} onContextMenu={(event) => onMenu(event, tree)}>
                <button
                  type="button"
                  className="trees-row"
                  aria-current={tree.project.id === open.id || undefined}
                  title={tree.project.path}
                  onClick={() => onSelect(tree.project.id)}
                >
                  <Icon size={14} aria-hidden />
                  <span>{tree.branch ?? tree.project.name}</span>
                </button>
              </li>
            );
          })}
        {rest > 0 && (
          <li>
            <button type="button" className="trees-row" data-more onClick={() => tools.open({ kind: 'trees', project })}>
              <span>{t('trees.more_rows', { count: rest })}</span>
            </button>
          </li>
        )}
      </ul>
    </li>
  );
}
