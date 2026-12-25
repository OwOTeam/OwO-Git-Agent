import { Bot, FolderOpen, FolderTree, FolderX, House, Lock, LockOpen, Plus, Trash2 } from 'lucide-react';
import type { TreeSize, TreeView } from '../../api/trees';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useTools } from '../../logic/tools';
import { useFamily, useTrees } from '../../logic/trees';
import { useKit } from '../../parts/kit';
import { Labels } from '../../parts/Labels';
import { Address } from '../Address';
import './trees.css';

/** All folders of a repository: what is going on there, and what can be done. */
export function Trees({ project }: { project: Project }) {
  const { t } = useI18n();
  const { Button, Loading, Note, Problem, names } = useKit();
  const tools = useTools();
  const state = useTrees(project);
  const { list, trees, gone, busy } = state;
  if (!trees) return list.error ? <Problem error={list.error} onRetry={list.reload} /> : <Loading />;
  const there = trees.filter((tree) => !tree.missing);
  const free = gone.filter((tree) => tree.locked === null && !tree.task);
  return (
    <>
      <div className="trees-head">
        <p className={names.muted}>{t('trees.text')}</p>
        <Button icon={Plus} kind="primary" onClick={() => tools.open({ kind: 'new_tree', project })}>
          {t('trees.new')}
        </Button>
      </div>
      {there.map((tree) => (
        <TreeCard key={tree.id} tree={tree} project={project} size={state.sizes[tree.id]} state={state} />
      ))}
      {gone.length > 0 && (
        <Note>
          <div className="trees-gone">
            <p>{t('trees.gone', { count: gone.length })}</p>
            <ul aria-label={t('trees.gone_label')}>
              {gone.map((tree) => (
                <li key={tree.id}>
                  <FolderX size={16} aria-hidden />
                  <span className={names.mono}>{tree.path}</span>
                  {tree.locked !== null && <span className={names.muted}>{t('trees.gone_locked')}</span>}
                  {tree.loose && <span className={names.muted}>{t('trees.gone_loose')}</span>}
                  {tree.task && <span className={names.muted}>{t('trees.gone_task')}</span>}
                </li>
              ))}
            </ul>
            {free.length > 0 && (
              <Button
                kind="remove"
                icon={Trash2}
                busy={busy === 'forget'}
                onClick={() => void state.forget(state.home, free)}
              >
                {t('trees.forget')}
              </Button>
            )}
          </div>
        </Note>
      )}
    </>
  );
}

interface CardProps {
  tree: TreeView;
  /** The folder that is open. */
  project: Project;
  size: TreeSize | undefined;
  state: ReturnType<typeof useTrees>;
}

function TreeCard({ tree, project, size: counted, state }: CardProps) {
  const { t, size } = useI18n();
  const { Button, Card, Tag, names } = useKit();
  const { close } = useTools();
  const { go } = useFamily();
  const { busy } = state;
  const here = tree.id === project.id;
  // What the task made, the task takes away.
  const free = !tree.main && !tree.task;
  return (
    <Card title={tree.name}>
      <div className="trees-marks">
        {here && <Tag tone="current">{t('trees.here')}</Tag>}
        {tree.main && <Tag icon={House}>{t('trees.main')}</Tag>}
        {tree.task && <Tag icon={Bot}>{t('trees.task')}</Tag>}
        {tree.locked !== null && <Tag icon={Lock}>{t('trees.locked')}</Tag>}
        {tree.operation && <Tag tone="warning">{t(`operation.${tree.operation}`)}</Tag>}
        {tree.branch ? (
          <Labels labels={[{ kind: 'branch', name: tree.branch, current: false }]} />
        ) : (
          tree.head && <Tag>{t('trees.at_commit', { commit: tree.head.slice(0, 8) })}</Tag>
        )}
      </div>
      <Address text={tree.path} label={t('project.copy_path')} />
      <p className={names.muted}>
        {tree.changed === null
          ? t('trees.unknown')
          : tree.changed
            ? t('trees.changed', { count: tree.changed })
            : t('trees.clean')}
        {' · '}
        {counted
          ? t(counted.ignored ? 'trees.size' : 'trees.size_only', { size: size(counted.size), ignored: size(counted.ignored) })
          : t('trees.counting')}
      </p>
      {tree.locked && <p className={names.muted}>{t('trees.locked_because', { reason: tree.locked })}</p>}
      {tree.task && (
        <p className={names.muted}>
          {tree.task.title ? t('trees.task_text', { title: tree.task.title }) : t('trees.task_unreadable')}
        </p>
      )}
      <div className={names.row}>
        <Button
          icon={FolderOpen}
          disabled={here || tree.bare}
          label={t('trees.open_name', { name: tree.name })}
          onClick={() => {
            close();
            void go(tree);
          }}
        >
          {t('trees.open')}
        </Button>
        {free && (
          <Button
            icon={tree.locked === null ? Lock : LockOpen}
            busy={busy === `lock:${tree.id}`}
            label={t(tree.locked === null ? 'trees.lock_name' : 'trees.unlock_name', { name: tree.name })}
            onClick={() => void (tree.locked === null ? state.lock(state.home, tree) : state.unlock(state.home, tree))}
          >
            {t(tree.locked === null ? 'trees.lock' : 'trees.unlock')}
          </Button>
        )}
        {free && tree.locked === null && !tree.listed && (
          <Button
            kind="remove"
            icon={Trash2}
            busy={busy === `remove:${tree.id}`}
            label={t('trees.remove_name', { name: tree.name })}
            onClick={() => void state.remove(state.home, tree)}
          >
            {t('trees.remove')}
          </Button>
        )}
      </div>
      {free && tree.listed && <p className={names.muted}>{t('trees.listed')}</p>}
    </Card>
  );
}

/** Next to the name of a further folder: whose it is, and the way to all of them. */
export function TreeMark({ project }: { project: Project }) {
  const { t } = useI18n();
  const { IconButton } = useKit();
  const { home, isTree } = useFamily();
  const tools = useTools();
  if (!isTree(project)) return null;
  return (
    <IconButton
      icon={FolderTree}
      label={t('trees.mark', { project: home(project).name })}
      onClick={() => tools.open({ kind: 'trees', project })}
    />
  );
}
