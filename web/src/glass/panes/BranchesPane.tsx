import type { ProjectState } from '../../logic/project';
import { ArrowRightLeft, Cloud, Ellipsis, Plus, FolderInput, GitBranch, Search, Trash2 } from 'lucide-react';
import { useEffect, useState, type MouseEvent, type ReactNode } from 'react';
import type { Branch } from '../../api/types';
import { useI18n } from '../../i18n';
import { ProtectedMark } from '../../features/github/ProtectedMark';
import { useBranches } from '../../logic/branches';
import { useProtectedBranches } from '../../logic/branchRules';
import { useGit } from '../../logic/git';
import { useMenu } from '../../logic/menu';
import { useBranchMenu } from '../../logic/menus';
import { useTools } from '../../logic/tools';
import { useElsewhere } from '../../logic/trees';
import { Columns } from '../Columns';
import { useFrame } from '../frame';
import { Btn, Empty, Icon, IconBtn, Loading, Problem, Seg } from '../kit';
import { Gliding } from '../../parts/Gliding';
import { Backups, Stashes } from './KeptParts';
import { Plan } from './Plan';
import { Tags } from './TagsPart';
import type { PaneProps } from './shared';

type Part = 'branches' | 'tags' | 'stashes' | 'backups';

interface Props extends PaneProps {
  sync: ProjectState['sync'];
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
          { id: 'stashes', label: t('stash.title') },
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

function Branches({ project, status, refresh, sync, source, onSource, head }: PartProps) {
  const { t } = useI18n();
  const { showRight } = useFrame();
  const state = useBranches(project, status, refresh);
  const { branches, local, remote, busy } = state;
  const guard = useProtectedBranches(project);
  const all = branches.data ?? [];
  const tools = useTools();
  const place = useElsewhere(project);
  const menu = useMenu();
  const git = useGit(project);
  const { entries } = useBranchMenu({
    project,
    status,
    sync,
    branches: all,
    onSwitch: state.switchTo,
    onDelete: state.remove,
    onIntegrate: (branch) => {
      onSource(branch.name);
      showRight();
    },
    nameThere: guard.nameThere,
  });
  const openMenu = (event: MouseEvent, branch: Branch) => menu.open(event, branch.name, entries(branch));
  const chosen = all.find((branch) => branch.name === source) ?? all.find((branch) => branch.current) ?? all[0];
  const other = chosen?.elsewhere && place(chosen.name, chosen.elsewhere);
  const list = (title: string, rows: Branch[], more?: ReactNode) =>
    (rows.length > 0 || more) && (
      <section className="stack">
        <div className="line">
          <h2>{title}</h2>
          {more}
        </div>
        {rows.length > 0 ? (
          <Gliding className="rows" aria-label={title}>
            {rows.map((branch) => (
              <BranchRow
                key={branch.name}
                branch={branch}
                current={branch === chosen}
                guarded={guard.protectedAs(branch)}
                onSelect={() => {
                  onSource(branch.name);
                  showRight();
                }}
                onMenu={(event) => openMenu(event, branch)}
              />
            ))}
          </Gliding>
        ) : (
          branches.data && (!status.has_remotes ? (
            <Empty icon={Cloud} title={t('remote.none')}>
              <Btn icon={Plus} onClick={() => git.addRemote([])}>{t('remote.add')}</Btn>
            </Empty>
          ) : <p className="missing">{t(state.filter ? 'branch.no_hits' : 'branch.no_remote')}</p>)
        )}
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
            <Btn type="submit" icon={Plus} disabled={!state.name.trim()} busy={busy === 'create'}>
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
          {guard.unknown && <p className="missing">{t('branch_rule.list_unknown')}</p>}
          {list(t('branch.local'), local)}
          {list(
            t('branch.remote'),
            remote,
            <Btn small kind="quiet" icon={Cloud} onClick={() => tools.open({ kind: 'remotes', project })}>
              {t('remote.manage')}
            </Btn>,
          )}
        </>
      }
      rightKey={chosen?.name}
      rightLabel={chosen?.name}
      right={
        chosen ? (
          <>
            <div className="heading">
              <h2 data-copyable>{chosen.name}</h2>
              {chosen.current && <span className="tag current">{t('branch.current')}</span>}
              {chosen.upstream_gone && <span className="tag open">{t('branch.gone')}</span>}
              <IconBtn icon={Ellipsis} label={t('git.more')} onClick={(event) => openMenu(event, chosen)} />
            </div>
            <BranchFacts branch={chosen} />
            {other && (
              <>
                <p className="muted">{other.text}</p>
                <div className="row">
                  <Btn icon={FolderInput} onClick={other.run}>
                    {other.label}
                  </Btn>
                </div>
              </>
            )}
            {!chosen.current && !chosen.elsewhere && (
              <div className="row">
                <Btn icon={ArrowRightLeft} busy={busy === chosen.name} onClick={() => state.switchTo(chosen)}>
                  {t('branch.switch')}
                </Btn>
                {!chosen.remote && (
                  <Btn kind="remove" icon={Trash2} onClick={() => state.remove(chosen)}>
                    {t('branch.delete')}
                  </Btn>
                )}
              </div>
            )}
            {state.isSame(chosen) && <p className="missing">{t('branch.same_commit')}</p>}
            {state.canIntegrate(chosen) && (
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

interface RowProps {
  branch: Branch;
  current: boolean;
  /** Its name on GitHub, if it is protected there. */
  guarded: string | null;
  onSelect: () => void;
  onMenu: (event: MouseEvent) => void;
}

function BranchRow({ branch, current, guarded, onSelect, onMenu }: RowProps) {
  const { t, ago } = useI18n();
  return (
    <li onContextMenu={onMenu}>
      <button type="button" className="pickrow" aria-current={current || undefined} onClick={onSelect}>
        <span className="two">
          <span className="top-line">
            <span className="name">{branch.name}</span>
            {branch.current && <span className="tag current">{t('branch.current')}</span>}
            {guarded && <ProtectedMark name={guarded} />}
            {branch.elsewhere && <span className="tag">{t('trees.in_other')}</span>}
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
