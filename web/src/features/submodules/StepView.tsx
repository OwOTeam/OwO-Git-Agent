import { FolderOpen } from 'lucide-react';
import type { Step, Walk } from '../../api/submodules';
import type { Commit, FileDiff, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useOpenSubmodule } from '../../logic/submoduleOpen';
import { shortened, useWalk } from '../../logic/submodules';
import { useKit } from '../../parts/kit';
import './submodules.css';

interface Props {
  project: Project;
  step: Step;
  /** The task in whose folder it happened. */
  task?: string;
}

/** A submodule at another commit. Git shows only the two numbers, so this lists what lies between them. */
export function StepView({ project, step, task }: Props) {
  const { t } = useI18n();
  const { Loading, Note, Problem, names } = useKit();
  const walk = useWalk(project, step, task);
  const [from, to] = [shortened(step.from), shortened(step.to)];
  if (!step.from || !step.to) {
    return (
      <div className="submodule-step">
        <p>{step.to ? t('submodules.step_new', { to }) : t('submodules.step_gone', { from })}</p>
      </div>
    );
  }
  if (step.from === step.to) return <Inside project={task ? undefined : project} path={step.path} commit={to} />;
  // Nothing in it can be pressed, and the list can be long: this lets the keyboard scroll it.
  return (
    <div className="submodule-step" role="region" aria-label={t('submodules.step')} tabIndex={0}>
      <p>
        <strong>{walk.data ? title(walk.data, t) : t('submodules.step')}</strong>{' '}
        <span className={names.mono} data-copyable>
          {t('submodules.from_to', { from, to })}
        </span>
      </p>
      {walk.error && <Problem error={walk.error} onRetry={walk.reload} />}
      {walk.loading && !walk.data && <Loading />}
      {walk.data?.standing.is === 'unknown' && <Note>{t('submodules.step_unknown')}</Note>}
      {walk.data && <Between walk={walk.data} />}
    </div>
  );
}

/** The folder of a task is gone soon, so nobody goes there. */
function Inside({ project, path, commit }: { project: Project | undefined; path: string; commit: string }) {
  const { t } = useI18n();
  const { names } = useKit();
  return (
    <div className="submodule-step">
      <p>{t('submodules.step_inside', { to: commit })}</p>
      {project && (
        <div className={names.row}>
          <OpenButton project={project} path={path} />
        </div>
      )}
    </div>
  );
}

/** Shows the submodule like any other project. */
export function OpenButton({ project, path }: { project: Project; path: string }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { open, busy } = useOpenSubmodule(project);
  return (
    <Button icon={FolderOpen} busy={busy !== null} label={t('submodules.open_name', { path })} onClick={() => void open(path)}>
      {t('submodules.open_this')}
    </Button>
  );
}

/** The commits that come along, and the ones that are left behind. */
export function Between({ walk }: { walk: Walk }) {
  const { t } = useI18n();
  const all = count(walk);
  return (
    <>
      <Commits title={t('submodules.step_more')} commits={walk.more} all={all.more} />
      <Commits title={t('submodules.step_less')} commits={walk.gone} all={all.gone} />
    </>
  );
}

export function count({ standing }: Walk) {
  if (standing.is === 'newer') return { more: standing.by, gone: 0 };
  if (standing.is === 'older') return { more: 0, gone: standing.by };
  return standing.is === 'apart' ? { more: standing.extra, gone: standing.missing } : { more: 0, gone: 0 };
}

export function title(walk: Walk, t: ReturnType<typeof useI18n>['t']) {
  const { more, gone } = count(walk);
  if (more && gone) return t('submodules.step_apart', { more, gone });
  if (more) return t('submodules.step_forward', { count: more });
  return gone ? t('submodules.step_back', { count: gone }) : t('submodules.step');
}

function Commits({ title, commits, all }: { title: string; commits: Commit[]; all: number }) {
  const { Card } = useKit();
  if (!commits.length) return null;
  return (
    <Card title={title}>
      <CommitList commits={commits} all={all} />
    </Card>
  );
}

/** `all` can be more than the list has. */
export function CommitList({ commits, all }: { commits: Commit[]; all: number }) {
  const { t, ago, dateTime } = useI18n();
  const { names } = useKit();
  return (
    <>
      <ul className="submodule-commits">
        {commits.map((commit) => (
          <li key={commit.id}>
            <span data-copyable>{commit.subject}</span>
            <span className={names.muted}>
              {commit.author} · <time title={dateTime(commit.date)}>{ago(commit.date)}</time> ·{' '}
              <span className={names.mono}>{shortened(commit.id)}</span>
            </span>
          </li>
        ))}
      </ul>
      {all > commits.length && <p className={names.muted}>{t('compare.more', { count: all - commits.length })}</p>}
    </>
  );
}

/** What is different in a file: its lines, or the commits if it is a submodule. */
export function Difference({
  project,
  diff,
  task,
  onRemark,
}: {
  project: Project;
  diff: FileDiff;
  task?: string;
  onRemark?: (line: number) => void;
}) {
  const { Diff } = useKit();
  if (diff.submodule) return <StepView project={project} step={diff.submodule} task={task} />;
  return <Diff diff={diff} onRemark={onRemark} />;
}
