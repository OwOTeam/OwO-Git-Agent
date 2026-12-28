import '../styles/branches.css';
import type { ProjectState } from '../../logic/project';
import {
  Archive,
  ArrowDown,
  ArrowUp,
  Cloud,
  Ellipsis,
  FolderInput,
  Plus,
  ArrowRightLeft,
  ShieldCheck,
  ArchiveRestore,
  Tag,
  GitMerge,
  History,
  Rewind,
  Trash2,
} from 'lucide-react';
import type { MouseEvent } from 'react';
import type { Branch, Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { ProtectedMark } from '../../features/github/ProtectedMark';
import { useBackups, useBranches, useStashes } from '../../logic/branches';
import { useProtectedBranches } from '../../logic/branchRules';
import { useMenu } from '../../logic/menu';
import { useBranchMenu, useStashMenu, useTagMenu } from '../../logic/menus';
import { useTags } from '../../logic/tags';
import { useTools } from '../../logic/tools';
import { useElsewhere } from '../../logic/trees';
import { BackupFiles } from '../../features/tools/BackupFiles';
import { Details } from '../../parts/Unfold';
import { useGit } from '../../logic/git';
import { Gliding } from '../../parts/Gliding';
import { Labels } from '../../parts/Labels';
import { SignatureMark } from '../../features/SignatureMark';
import { TagActions, TagForm } from '../../features/TagParts';
import { TagDifference, TagStateLabel, TagSummary } from '../../features/TagSync';
import { Badge, Button, IconButton, Empty, Loading, Problem } from '../components/ui';

interface PartProps {
  project: Project;
  status: Status;
  refresh: () => Promise<void>;
}

export function BranchesView({ onIntegrate, sync, ...part }: PartProps & {
  onIntegrate: (source: string) => void;
  sync: ProjectState['sync'];
}) {
  const { t } = useI18n();
  const { project, status, refresh } = part;
  const git = useGit(project);
  const state = useBranches(project, status, refresh);
  const { branches, busy } = state;
  const guard = useProtectedBranches(project);
  const tools = useTools();
  const place = useElsewhere(project);
  const menu = useMenu();
  const { entries } = useBranchMenu({
    project,
    status,
    sync,
    branches: branches.data ?? [],
    onSwitch: state.switchTo,
    onDelete: state.remove,
    onIntegrate: (branch) => onIntegrate(branch.name),
    nameThere: guard.nameThere,
  });
  const row = (branch: Branch) => (
    <BranchRow
      key={branch.name}
      branch={branch}
      other={branch.elsewhere && place(branch.name, branch.elsewhere)}
      busy={busy === branch.name}
      canIntegrate={state.canIntegrate(branch)}
      isSame={state.isSame(branch)}
      current={status.branch}
      guarded={guard.protectedAs(branch)}
      onSwitch={() => state.switchTo(branch)}
      onIntegrate={() => onIntegrate(branch.name)}
      onDelete={() => state.remove(branch)}
      onMenu={(event) => menu.open(event, branch.name, entries(branch))}
    />
  );
  return (
    <div className="columns branch-page">
      <section className="panel">
        <h2>{t('branch.title')}</h2>
        <form
          className="inline"
          onSubmit={(event) => {
            event.preventDefault();
            void state.create();
          }}
        >
          <input
            className="input mono"
            value={state.name}
            spellCheck={false}
            placeholder={t('branch.new_placeholder')}
            aria-label={t('branch.new_label', { branch: status.branch ?? 'HEAD' })}
            onChange={(event) => state.setName(event.target.value)}
          />
          <Button type="submit" icon={Plus} disabled={!state.name.trim()} busy={busy === 'create'}>
            {t('branch.create')}
          </Button>
        </form>
        <input
          className="input"
          type="search"
          value={state.filter}
          placeholder={t('branch.filter')}
          aria-label={t('branch.filter')}
          onChange={(event) => state.setFilter(event.target.value)}
        />
        {branches.error && <Problem error={branches.error} onRetry={branches.reload} />}
        {branches.loading && <Loading />}
        {guard.unknown && <p className="hint">{t('branch_rule.list_unknown')}</p>}
        {state.local.length > 0 && (
          <div>
            <h3>{t('branch.local')}</h3>
            <Gliding className="branches">{state.local.map(row)}</Gliding>
          </div>
        )}
        <div>
          <div className="part-head">
            <h3>{t('branch.remote')}</h3>
            <Button icon={Cloud} tone="quiet" onClick={() => tools.open({ kind: 'remotes', project })}>
              {t('remote.manage')}
            </Button>
          </div>
          {state.remote.length > 0 ? (
            <Gliding className="branches">{state.remote.map(row)}</Gliding>
          ) : (
            branches.data && (!status.has_remotes ? (
              <Empty icon={Cloud} title={t('remote.none')}>
                <Button icon={Plus} onClick={() => git.addRemote([])}>{t('remote.add')}</Button>
              </Empty>
            ) : <p className="hint">{t(state.filter ? 'branch.no_hits' : 'branch.no_remote')}</p>)
          )}
        </div>
      </section>
      <Tags {...part} />
      <Stashes {...part} />
      <Backups {...part} />
    </div>
  );
}

interface RowProps {
  branch: Branch;
  /** The way to the folder in which it is open. */
  other: ReturnType<ReturnType<typeof useElsewhere>> | null;
  current: string | null;
  /** Its name on GitHub, if it is protected there. */
  guarded: string | null;
  busy: boolean;
  canIntegrate: boolean;
  /** On the same commit as the current branch. */
  isSame: boolean;
  onSwitch: () => void;
  onIntegrate: () => void;
  onDelete: () => void;
  onMenu: (event: MouseEvent) => void;
}

function BranchRow(props: RowProps) {
  const { branch, other, current, guarded, busy, canIntegrate, isSame, onSwitch, onIntegrate, onDelete, onMenu } = props;
  const { t, ago } = useI18n();
  const { elsewhere } = branch;
  return (
    <li className={branch.current ? 'branches__current' : ''} onContextMenu={onMenu}>
      <div className="branches__text">
        <span className="branches__name mono">
          {branch.name}
          {branch.current && <Badge tone="current">{t('branch.current')}</Badge>}
          {guarded && <ProtectedMark name={guarded} />}
          {elsewhere && <Badge title={elsewhere.path}>{t('trees.in_other')}</Badge>}
          {branch.upstream_gone && <Badge tone="warning">{t('branch.gone')}</Badge>}
          {branch.behind > 0 && (
            <Badge title={t('sidebar.behind', { count: branch.behind })}>
              <ArrowDown size={12} aria-hidden />
              {branch.behind}
            </Badge>
          )}
          {branch.ahead > 0 && (
            <Badge title={t('sidebar.ahead', { count: branch.ahead })}>
              <ArrowUp size={12} aria-hidden />
              {branch.ahead}
            </Badge>
          )}
        </span>
        <span className="muted">
          {branch.subject} · <time>{ago(branch.date)}</time>
        </span>
        {isSame && <span className="muted">{t('branch.same_commit')}</span>}
        {elsewhere?.missing && <span className="muted">{other!.text}</span>}
      </div>
      <div className="branches__actions">
        {!branch.current && (
          <>
            {other ? (
              <Button icon={FolderInput} title={elsewhere?.path} onClick={other.run}>
                {other.label}
              </Button>
            ) : (
              <Button icon={ArrowRightLeft} busy={busy} onClick={onSwitch}>
                {t('branch.switch')}
              </Button>
            )}
            {canIntegrate && (
              <Button
                icon={GitMerge}
                aria-label={t('branch.integrate_label', { source: branch.name, target: current ?? 'HEAD' })}
                onClick={onIntegrate}
              >
                {t('branch.integrate')}
              </Button>
            )}
            {!branch.remote && !elsewhere && (
              <Button tone="remove" icon={Trash2} aria-label={t('branch.delete_label', { branch: branch.name })} onClick={onDelete}>
                {t('branch.delete')}
              </Button>
            )}
          </>
        )}
        <IconButton icon={Ellipsis} label={t('git.more_of', { name: branch.name })} onClick={onMenu} />
      </div>
    </li>
  );
}

function Tags({ project, status, refresh }: PartProps) {
  const { t, ago } = useI18n();
  const state = useTags(project, status, refresh);
  const { tags, rows, shown } = state;
  const menu = useMenu();
  const entries = useTagMenu(project, status, state);
  return (
    <section className="panel">
      <h2>{t('tag.title')}</h2>
      {tags.error && <Problem error={tags.error} onRetry={tags.reload} />}
      {tags.loading && <Loading />}
      {tags.data && !rows.length && <Empty icon={Tag} title={t('tag.empty')} />}
      <TagForm state={state} />
      <TagSummary state={state} />
      <Gliding className="branches" aria-label={t('tag.title')} hidden={!shown.length}>
        {shown.map((row) => (
          <li key={row.name} onContextMenu={(event) => menu.open(event, row.name, entries(row))}>
            <div className="branches__text">
              <span className="branches__name">
                <Labels labels={[{ kind: 'tag', name: row.name, current: false }]} />
                <TagStateLabel state={row.state} />
                {row.here && <SignatureMark checked={state.signatures.get(row.here.id)} />}
              </span>
              <span className="muted">
                {row.here ? <>{row.here.subject} · <time>{ago(row.here.date)}</time></> : (row.there?.subject ?? t('tag.not_here'))}
              </span>
              <TagDifference state={state} row={row} />
            </div>
            <TagActions state={state} row={row} />
          </li>
        ))}
      </Gliding>
    </section>
  );
}

function Stashes({ project, status, refresh }: PartProps) {
  const { t, ago } = useI18n();
  const state = useStashes(project, status, refresh);
  const { stashes, message, setMessage, push, pop, drop, busy, canPush } = state;
  const menu = useMenu();
  const entries = useStashMenu(state);
  return (
    <section className="panel">
      <h2>{t('stash.title')}</h2>
      <p className="muted">{t('stash.hint')}</p>
      <form
        className="inline"
        onSubmit={(event) => {
          event.preventDefault();
          void push();
        }}
      >
        <input
          className="input"
          disabled={!canPush}
          value={message}
          placeholder={t('stash.placeholder')}
          aria-label={t('stash.placeholder')}
          onChange={(event) => setMessage(event.target.value)}
        />
        <Button type="submit" icon={Archive} busy={busy === 'push'} disabled={!canPush}>
          {t('stash.push')}
        </Button>
      </form>
      {!canPush && <p className="hint">{t('stash.nothing')}</p>}
      {stashes.error && <Problem error={stashes.error} onRetry={stashes.reload} />}
      <Gliding className="branches" hidden={!stashes.data?.length}>
        {(stashes.data ?? []).map((stash) => (
          <li key={stashes.data!.length - stash.index} onContextMenu={(event) => menu.open(event, stash.message, entries(stash))}>
            <div className="branches__text">
              <span>{stash.message}</span>
              <time className="muted">{ago(stash.date)}</time>
            </div>
            <div className="branches__actions">
              <Button icon={ArchiveRestore} busy={busy === 'pop'} onClick={() => pop(stash)}>
                {t('stash.pop')}
              </Button>
              <Button tone="remove" icon={Trash2} onClick={() => drop(stash)}>{t('stash.drop')}</Button>
            </div>
          </li>
        ))}
      </Gliding>
    </section>
  );
}

function Backups({ project, status, refresh }: PartProps) {
  const { t, ago, dateTime } = useI18n();
  const state = useBackups(project, status, refresh);
  const { backups, shown, restore, busy, selected, select } = state;
  const tools = useTools();
  const steps = (
    <Button icon={Rewind} tone="quiet" onClick={() => tools.open({ kind: 'steps', project })}>
      {t('steps.title')}
    </Button>
  );
  return (
    <section className="panel">
      <div className="part-head">
        <h2>{t('backup.title')}</h2>
        {!!shown.length && steps}
      </div>
      {backups.loading && <Loading />}
      {backups.error && <Problem error={backups.error} onRetry={backups.reload} />}
      {!backups.error && backups.data?.length === 0 && (
        <Empty icon={ShieldCheck} title={t('backup.empty')}>{steps}</Empty>
      )}
      {!!shown.length && <p className="muted">{t('backup.hint')}</p>}
      <Gliding className="branches" hidden={!shown.length} aria-label={t('backup.title')}>
        {shown.map((backup) => (
          <li key={backup.id}>
            <div className="branches__text">
              <strong data-copyable>{state.title(backup)}</strong>
              <span className="muted" data-copyable>
                <time title={dateTime(backup.time)}>{ago(backup.time)}</time> · {state.brief(backup)}
              </span>
            </div>
            <Button icon={state.needsSwitch(backup) ? ArrowRightLeft : History}
              busy={busy === backup.id} onClick={() => restore(backup)}>
              {state.label(backup)}
            </Button>
            <Details className="backup-details" open={selected === backup.id}
              onToggle={(open) => {
                if (open) select(backup.id);
                else if (selected === backup.id) select(null);
              }}>
              <summary>{t('common.details')}</summary>
              {selected === backup.id && <BackupFiles project={project} backup={backup} from={state.compareFrom(backup)} />}
            </Details>
          </li>
        ))}
      </Gliding>
    </section>
  );
}
