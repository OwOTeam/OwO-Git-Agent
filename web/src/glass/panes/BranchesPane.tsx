import { Archive, ArchiveRestore, GitBranch, History, Search, ShieldCheck, Trash2 } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import type { Branch } from '../../api/types';
import { useI18n } from '../../i18n';
import { useBackups, useBranches, useStashes } from '../../logic/branches';
import { Columns } from '../Columns';
import { useFrame } from '../frame';
import { Btn, Empty, Icon, Loading, Problem, Seg } from '../kit';
import { Plan } from './Plan';
import { Tags } from './TagsPart';
import type { PaneProps } from './shared';

type Part = 'branches' | 'tags' | 'stashes' | 'backups';

interface Props extends PaneProps {
  banner?: ReactNode;
  /** Branch whose merge or rebase is being considered. */
  source: string | null;
  onSource: (source: string | null) => void;
}

/** Three lists of the same kind: choose on the left, see and act on the right. */
export function BranchesPane(props: Props) {
  const { t } = useI18n();
  const [part, setPart] = useState<Part>('branches');
  const { source } = props;
  // A pull that needs a decision leads to the branch it came from.
  useEffect(() => {
    if (source) setPart('branches');
  }, [source]);
  const head = (
    <>
      {props.banner}
      <Seg
        label={t('tab.branches')}
        value={part}
        options={[
          { id: 'branches', label: t('branch.title') },
          { id: 'tags', label: t('tag.title') },
          { id: 'stashes', label: t('stash.short') },
          { id: 'backups', label: t('backup.title') },
        ]}
        onChange={setPart}
      />
    </>
  );
  const shared = { ...props, head };
  if (part === 'tags') return <Tags {...shared} />;
  if (part === 'stashes') return <Stashes {...shared} />;
  if (part === 'backups') return <Backups {...shared} />;
  return <Branches {...shared} />;
}

export type PartProps = Props & { head: ReactNode };

function Branches({ project, status, refresh, source, onSource, head }: PartProps) {
  const { t } = useI18n();
  const { showRight } = useFrame();
  const state = useBranches(project, status, refresh);
  const { branches, local, remote, busy } = state;
  const all = branches.data ?? [];
  const chosen = all.find((branch) => branch.name === source) ?? all.find((branch) => branch.current) ?? all[0];
  const list = (title: string, rows: Branch[]) =>
    rows.length > 0 && (
      <section className="stack">
        <h2>{title}</h2>
        <ul className="rows" aria-label={title}>
          {rows.map((branch) => (
            <BranchRow
              key={branch.name}
              branch={branch}
              current={branch === chosen}
              onSelect={() => {
                onSource(branch.name);
                showRight();
              }}
            />
          ))}
        </ul>
      </section>
    );
  return (
    <Columns
      left={
        <>
          {head}
          <form
            className="inline"
            onSubmit={(event) => {
              event.preventDefault();
              void state.create();
            }}
          >
            <input
              className="inp"
              value={state.name}
              spellCheck={false}
              placeholder={t('branch.new_placeholder')}
              aria-label={t('branch.new_label', { branch: status.branch ?? 'HEAD' })}
              onChange={(event) => state.setName(event.target.value)}
            />
            <Btn type="submit" disabled={!state.name.trim()} busy={busy === 'create'}>
              {t('branch.create')}
            </Btn>
          </form>
          <div className="find">
            <Icon of={Search} />
            <input
              type="search"
              value={state.filter}
              placeholder={t('branch.filter')}
              aria-label={t('branch.filter')}
              onChange={(event) => state.setFilter(event.target.value)}
            />
          </div>
          {branches.error && <Problem error={branches.error} onRetry={branches.reload} />}
          {branches.loading && <Loading />}
          {list(t('branch.local'), local)}
          {list(t('branch.remote'), remote)}
        </>
      }
      rightKey={chosen?.name}
      rightLabel={chosen?.name}
      right={
        chosen ? (
          <>
            <div className="line">
              <h2>{chosen.name}</h2>
              {chosen.current && <span className="tag ok">{t('branch.current')}</span>}
              {chosen.upstream_gone && <span className="tag open">{t('branch.gone')}</span>}
            </div>
            <BranchFacts branch={chosen} />
            {!chosen.current && (
              <div className="row">
                <Btn busy={busy === chosen.name} onClick={() => state.switchTo(chosen)}>
                  {t('branch.switch_to')}
                </Btn>
                {!chosen.remote && (
                  <Btn kind="quiet" icon={Trash2} onClick={() => state.remove(chosen)}>
                    {t('branch.delete')}
                  </Btn>
                )}
              </div>
            )}
            {state.canIntegrate && !chosen.current && (
              <Plan
                key={`${chosen.name}:${chosen.head}:${status.head}`}
                project={project}
                source={chosen.name}
                onDone={async () => {
                  await Promise.all([refresh(), branches.reload()]);
                }}
              />
            )}
          </>
        ) : (
          <Empty icon={GitBranch} title={t('history.empty')} />
        )
      }
    />
  );
}

function BranchRow({ branch, current, onSelect }: { branch: Branch; current: boolean; onSelect: () => void }) {
  const { t, ago } = useI18n();
  return (
    <li>
      <button type="button" className="pickrow" aria-current={current || undefined} onClick={onSelect}>
        <span className="two">
          <span className="top-line">
            <span className="name">{branch.name}</span>
            {branch.current && <span className="tag ok">{t('branch.current')}</span>}
          </span>
          <span className="small muted">
            {branch.subject} · {ago(branch.date)}
          </span>
        </span>
      </button>
    </li>
  );
}

function BranchFacts({ branch }: { branch: Branch }) {
  const { t, ago } = useI18n();
  return (
    <div className="card stack">
      <p>
        {branch.subject} <span className="small muted">{ago(branch.date)}</span>
      </p>
      {branch.upstream && !branch.upstream_gone && (
        <p className="small muted">
          {branch.upstream}
          {branch.behind > 0 && ` · ${t('sidebar.behind', { count: branch.behind })}`}
          {branch.ahead > 0 && ` · ${t('sidebar.ahead', { count: branch.ahead })}`}
          {!branch.behind && !branch.ahead && ` · ${t('branch.in_step')}`}
        </p>
      )}
      {!branch.remote && !branch.upstream && <p className="missing">{t('branch.no_upstream')}</p>}
    </div>
  );
}

function Stashes({ project, status, refresh, head }: PartProps) {
  const { t, ago } = useI18n();
  const { showRight } = useFrame();
  const { stashes, message, setMessage, push, pop, drop, busy, canPush } = useStashes(project, status, refresh);
  const [index, setIndex] = useState(0);
  const all = stashes.data ?? [];
  const chosen = all.find((stash) => stash.index === index) ?? all[0];
  return (
    <Columns
      left={
        <>
          {head}
          <p className="muted">{t('stash.hint')}</p>
          <form
            className="inline"
            onSubmit={(event) => {
              event.preventDefault();
              void push();
            }}
          >
            <input
              className="inp"
              value={message}
              placeholder={t('stash.placeholder')}
              aria-label={t('stash.placeholder')}
              onChange={(event) => setMessage(event.target.value)}
            />
            <Btn type="submit" busy={busy === 'push'} disabled={!canPush}>
              {t('stash.push')}
            </Btn>
          </form>
          {stashes.error && <Problem error={stashes.error} onRetry={stashes.reload} />}
          <ul className="rows" aria-label={t('stash.short')} hidden={!all.length}>
            {all.map((stash) => (
              <li key={stash.index}>
                <button
                  type="button"
                  className="pickrow"
                  aria-current={stash === chosen || undefined}
                  onClick={() => {
                    setIndex(stash.index);
                    showRight();
                  }}
                >
                  <span className="two">
                    <span className="name">{stash.message}</span>
                    <span className="small muted">{ago(stash.date)}</span>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </>
      }
      rightKey={String(chosen?.index)}
      rightLabel={t('stash.short')}
      right={
        chosen ? (
          <>
            <h2>{chosen.message}</h2>
            <p className="muted">{ago(chosen.date)}</p>
            <div className="row">
              <Btn kind="primary" icon={ArchiveRestore} busy={busy === 'pop'} onClick={() => pop(chosen)}>
                {t('stash.pop')}
              </Btn>
              <Btn kind="quiet" icon={Trash2} onClick={() => drop(chosen)}>
                {t('stash.drop')}
              </Btn>
            </div>
          </>
        ) : (
          <Empty icon={Archive} title={t('stash.empty')}>
            <p className="muted">{t('stash.hint')}</p>
          </Empty>
        )
      }
    />
  );
}

function Backups({ project, status, refresh, head }: PartProps) {
  const { t, ago, dateTime } = useI18n();
  const { showRight } = useFrame();
  const { backups, shown, describe, restore, busy } = useBackups(project, status, refresh);
  const [id, setId] = useState<string | null>(null);
  const chosen = shown.find((backup) => backup.id === id) ?? shown[0];
  return (
    <Columns
      left={
        <>
          {head}
          <p className="muted">{t('backup.hint')}</p>
          {backups.error && <Problem error={backups.error} onRetry={backups.reload} />}
          <ul className="rows" aria-label={t('backup.title')} hidden={!shown.length}>
            {shown.map((backup) => (
              <li key={backup.id}>
                <button
                  type="button"
                  className="pickrow"
                  aria-current={backup === chosen || undefined}
                  onClick={() => {
                    setId(backup.id);
                    showRight();
                  }}
                >
                  <span className="two">
                    <span className="name">
                      {t(`backup.before_${backup.action}`)} {backup.branch}
                    </span>
                    <span className="small muted">
                      {ago(backup.time)} · {backup.subject}
                    </span>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </>
      }
      rightKey={chosen?.id}
      rightLabel={t('backup.title')}
      right={
        chosen ? (
          <>
            <h2>
              {t(`backup.before_${chosen.action}`)} {chosen.branch}
            </h2>
            <p className="muted">{dateTime(chosen.time)}</p>
            <div className="card stack">
              <p>{describe(chosen)}</p>
              <p className="mono muted">{chosen.commit}</p>
            </div>
            <div className="row">
              <Btn kind="primary" icon={History} busy={busy === 'restore'} onClick={() => restore(chosen)}>
                {t('backup.restore')}
              </Btn>
            </div>
          </>
        ) : (
          <Empty icon={ShieldCheck} title={t('backup.empty')}>
            <p className="muted">{t('backup.hint')}</p>
          </Empty>
        )
      }
    />
  );
}
