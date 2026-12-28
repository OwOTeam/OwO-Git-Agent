import {
  ArchiveRestore,
  ArrowDownToLine,
  ArrowUpFromLine,
  Cherry,
  CloudOff,
  Copy,
  Download,
  EyeOff,
  FileClock,
  FileText,
  FolderInput,
  FolderTree,
  GitBranchPlus,
  GitCompare,
  GitCommitHorizontal,
  GitMerge,
  ListOrdered,
  ListTree,
  Milestone,
  Minus,
  Pencil,
  PenLine,
  Plus,
  RefreshCw,
  ShieldCheck,
  Trash2,
  Undo2,
  Unplug,
  Upload,
  Waypoints,
} from 'lucide-react';
import { useContext } from 'react';
import type { SyncKind } from '../api/transfers';
import type { Branch, ChangeKind, Commit, FileChange, Project, Stash, Status, Tag } from '../api/types';
import { useI18n } from '../i18n';
import type { MenuEntry } from '../lib/menu';
import type { TagRow } from '../lib/tagSync';
import { canStage } from '../lib/submodules';
import type { TreeRow } from '../lib/tree';
import { showRules } from './branchRules';
import { canIntegrate, type useStashes } from './branches';
import { useApplyCommit } from './branches.preview';
import { useGit } from './git';
import { compareCommits, ComparisonStart } from './history';
import { useShell } from './shell';
import { syncAvailability } from './syncAvailability';
import type { SyncButton } from './syncButtons';
import type { Tags } from './tags';
import { useTools } from './tools';
import { useFamily } from './trees';

/** Everything that can be done with a commit, for its menu and its page. */
export function useCommitMenu(project: Project, status: Status) {
  const { t } = useI18n();
  const git = useGit(project);
  const applyCommit = useApplyCommit(project);
  const start = useContext(ComparisonStart);
  const { notify } = useShell();
  const tools = useTools();
  const ready = !status.operation;
  const entries = (commit: Commit): MenuEntry[] => {
    const here = commit.id === status.head;
    const from = start?.current;
    return [
      {
        label: t('git.copy_id'),
        icon: Copy,
        hint: commit.id.slice(0, 8),
        run: () => void git.copy(commit.id),
      },
      { label: t('git.copy_message'), icon: Copy, run: () => void git.copy(commit.subject) },
      null,
      {
        label: t('git.branch_here'),
        icon: GitBranchPlus,
        disabled: !ready,
        run: () => void git.branchFrom(commit.id, commit.id.slice(0, 8)),
      },
      {
        label: t('trees.open_commit'),
        icon: FolderTree,
        run: () => tools.open({ kind: 'new_tree', project, first: { of: 'commit', commit: commit.id } }),
      },
      {
        label: t('git.compare_head'),
        icon: GitCompare,
        disabled: here || !status.head,
        run: () => tools.open({ kind: 'compare', project, from: status.branch ?? 'HEAD', to: commit.id }),
      },
      ...(from && from !== commit.id ? [{
        label: t('git.compare_branch', { branch: from.slice(0, 8) }),
        icon: GitCompare,
        run: () => tools.open(compareCommits(project, from, commit.id)),
      }] : []),
      ...(start ? [{
        label: t('compare.start'),
        icon: GitCommitHorizontal,
        disabled: from === commit.id,
        run: () => {
          start.current = commit.id;
          notify({ tone: 'info', title: t('compare.chosen', { id: commit.id.slice(0, 8) }) });
        },
      }] : []),
      null,
      { label: t('git.pick'), icon: Cherry, disabled: !ready || here, run: () => void applyCommit('pick', commit) },
      { label: t('git.revert'), icon: Undo2, disabled: !ready, run: () => void applyCommit('revert', commit) },
      { label: t('git.tidy'), icon: ListOrdered, disabled: !ready, run: () => tools.open({ kind: 'tidy', project }) },
      null,
      {
        label: t('git.reset_here', { branch: status.branch ?? 'HEAD' }),
        icon: Milestone,
        danger: true,
        disabled: !ready || here,
        run: () => void git.reset(commit),
      },
    ];
  };
  return { entries, git };
}

interface BranchMenuProps {
  project: Project;
  status: Status;
  sync: Record<SyncKind, SyncButton>;
  /** All branches, to choose what to follow. */
  branches: Branch[];
  onSwitch: (branch: Branch) => void;
  onDelete: (branch: Branch) => void;
  /** Shows the merge-or-rebase preview. */
  onIntegrate: (branch: Branch) => void;
  /** What the branch is called on GitHub, if it is there. */
  nameThere: (branch: Branch) => string | null;
}

export function useBranchMenu({ project, status, sync, branches, onSwitch, onDelete, onIntegrate, nameThere }: BranchMenuProps) {
  const { t } = useI18n();
  const git = useGit(project);
  const tools = useTools();
  const family = useFamily();
  const ready = !status.operation;
  const { fetch: remoteReason } = syncAvailability(t, status);
  const remotes = branches.filter((branch) => branch.remote);
  const syncEntry = (kind: SyncKind, icon: typeof RefreshCw): MenuEntry => ({
    label: t(`sync.${kind}`),
    icon,
    disabledReason: sync[kind].disabledReason ?? (sync[kind].busy ? t('sync.in_progress') : undefined),
    run: sync[kind].onClick,
  });
  /** Git opens a branch in one folder only. */
  const ways = (branch: Branch): MenuEntry[] => {
    const { elsewhere, name, remote } = branch;
    if (elsewhere) return [{ label: t('trees.go'), icon: FolderInput, run: () => void family.go(elsewhere) }];
    return [
      {
        label: t('branch.switch'),
        icon: Waypoints,
        disabled: branch.current || !ready,
        run: () => onSwitch(branch),
      },
      {
        label: t('trees.open_branch'),
        icon: FolderTree,
        disabled: branch.current,
        run: () => tools.open({ kind: 'new_tree', project, first: { of: 'branch', name, remote } }),
      },
    ];
  };
  const rules = (branch: Branch): MenuEntry[] => {
    const name = nameThere(branch);
    return name === null ? [] : [{ label: t('rule_change.open'), icon: ShieldCheck, run: () => showRules(project, name) }];
  };
  const entries = (branch: Branch): MenuEntry[] => [
    ...ways(branch),
    ...(branch.current ? [
      null,
      syncEntry('fetch', RefreshCw),
      syncEntry('pull', ArrowDownToLine),
      syncEntry('push', ArrowUpFromLine),
      null,
    ] : []),
    {
      label: t('git.branch_from'),
      icon: GitBranchPlus,
      disabled: !ready,
      run: () => void git.branchFrom(branch.name, branch.name),
    },
    null,
    ...(canIntegrate(branch, status)
      ? [
          {
            label: t('git.integrate', { branch: status.branch ?? 'HEAD' }),
            icon: GitMerge,
            run: () => onIntegrate(branch),
          },
        ]
      : []),
    ...(branch.current
      ? []
      : [
          {
            label: t('git.compare_branch', { branch: status.branch ?? 'HEAD' }),
            icon: GitCompare,
            disabled: branch.head === status.head,
            run: () => tools.open({ kind: 'compare', project, from: status.branch ?? 'HEAD', to: branch.name }),
          },
        ]),
    null,
    ...(branch.remote
      ? []
      : [
          { label: t('git.rename'), icon: Pencil, run: () => void git.rename(branch) },
          {
            label: t('git.upstream'),
            icon: Unplug,
            disabledReason: remotes.length ? undefined : remoteReason ?? t('sync.no_remote_branch'),
            run: () => void git.follow(branch, remotes),
          },
        ]),
    { label: t('git.copy_name'), icon: Copy, run: () => void git.copy(branch.name) },
    ...rules(branch),
    null,
    branch.remote
      ? {
          label: t('git.delete_remote'),
          icon: CloudOff,
          danger: true,
          run: () => void git.removeRemoteBranch(branch),
        }
      : {
          label: t('branch.delete'),
          icon: Trash2,
          danger: true,
          disabled: branch.current || branch.elsewhere !== null,
          run: () => onDelete(branch),
        },
  ];
  return { entries, git };
}

interface FileMenuProps {
  project: Project;
  /** Set where the file is a change that is not committed yet. */
  onStage?: (files: FileChange[]) => void;
  onUnstage?: (files: FileChange[]) => void;
  onDiscard?: (files: FileChange[]) => void;
  /** Set while nothing can be staged or unstaged. */
  fixed?: string;
  /** Where the file is looked at, if not in the folder. */
  commit?: string;
}

export function useFileMenu({ project, onStage, onUnstage, onDiscard, fixed, commit }: FileMenuProps) {
  const { t } = useI18n();
  const git = useGit(project);
  const tools = useTools();
  const ignore = (path: string): MenuEntry => ({
    label: t('git.ignore'),
    icon: EyeOff,
    run: () => tools.open({ kind: 'ignore_file', project, path }),
  });
  const move = (files: FileChange[], searching = false): MenuEntry[] => {
    const stageable = onStage ? files.filter(canStage).length : 0;
    return [
      ...(onStage ? [{
        label: searching ? t('changes.stage_matches', { count: stageable }) : t('changes.stage'),
        icon: Plus, disabled: stageable === 0 || Boolean(fixed), run: () => onStage(files),
      }] : []),
      ...(onUnstage ? [{
        label: searching ? t('changes.unstage_matches', { count: files.length }) : t('changes.unstage'),
        icon: Minus, disabled: Boolean(fixed), run: () => onUnstage(files),
      }] : []),
    ];
  };
  const discard = (files: FileChange[]): MenuEntry[] =>
    onDiscard ? [{ label: t('changes.discard'), icon: Trash2, danger: true, run: () => onDiscard(files) }] : [];
  const entries = (file: FileChange): MenuEntry[] => {
    const known = file.kind !== 'untracked' && file.kind !== 'added';
    const show = (view: 'history' | 'lines') => tools.open({ kind: 'file', project, path: file.path, commit, view });
    return [
      ...move([file]),
      null,
      { label: t('file.history'), icon: FileClock, disabled: !known && !commit, run: () => show('history') },
      {
        label: t('file.lines'),
        icon: ListTree,
        disabled: file.kind === 'untracked' || file.kind === 'deleted' || Boolean(file.submodule),
        run: () => show('lines'),
      },
      null,
      { label: t('file.copy_path'), icon: Copy, run: () => void git.copy(file.path) },
      ...(file.kind === 'untracked' && !commit ? [ignore(file.path)] : []),
      null,
      ...discard([file]),
    ];
  };
  /** For a folder that is shown because of the changes in it. */
  const folder = (path: string, files: FileChange[], searching = false): MenuEntry[] => [
    ...move(files, searching),
    null,
    { label: t('file.copy_path'), icon: Copy, run: () => void git.copy(path) },
    ...(files.some((file) => file.kind === 'untracked') ? [ignore(`${path}/`)] : []),
    null,
    ...discard(files),
  ];
  return { entries, folder, ignore, git };
}

/** For the files and folders next to the project. */
export function useTreeMenu(project: Project, onOpen: (path: string) => void) {
  const { t } = useI18n();
  const { entries, ignore, git } = useFileMenu({ project });
  const tools = useTools();
  // Git knows nothing about ignored files, so there is no history to show.
  const ignored = (path: string, folder: boolean): MenuEntry[] => [
    ...(folder ? [] : [{ label: t('tree.open'), icon: FileText, run: () => onOpen(path) }]),
    {
      label: t('ignore.why'),
      icon: EyeOff,
      run: () => tools.open({ kind: 'ignored', project, path: folder ? `${path}/` : path }),
    },
    null,
    { label: t('file.copy_path'), icon: Copy, run: () => void git.copy(path) },
  ];
  /** `fresh` is a folder with something new in it. */
  return ({ path, folder, ignored: left }: TreeRow, kind: ChangeKind = 'modified', fresh = false): MenuEntry[] =>
    left
      ? ignored(path, folder)
      : folder
      ? [{ label: t('file.copy_path'), icon: Copy, run: () => void git.copy(path) }, ...(fresh ? [ignore(`${path}/`)] : [])]
      : [
          { label: t('tree.open'), icon: FileText, disabled: kind === 'deleted', run: () => onOpen(path) },
          ...entries({ path, old_path: null, kind }),
        ];
}

/** `state` is what the list of tags works with. */
export function useTagMenu(project: Project, status: Status, state: Tags) {
  const { t } = useI18n();
  const git = useGit(project);
  const onlyThere = (name: string): MenuEntry[] => [
    { label: t('git.copy_name'), icon: Copy, run: () => void git.copy(name) },
    { label: t('tag.fetch'), icon: Download, disabledReason: state.fetchReason, run: () => void state.bring(name) },
  ];
  const ofTag = (row: TagRow, tag: Tag): MenuEntry[] => [
    { label: t('git.copy_name'), icon: Copy, run: () => void git.copy(tag.name) },
    {
      label: t('git.branch_from'),
      icon: GitBranchPlus,
      disabled: Boolean(status.operation),
      run: () => void git.branchFrom(tag.name, tag.name),
    },
    null,
    ...(state.canSign(row) ? [{ label: t('tag.sign_now'), icon: PenLine, run: () => void state.signTag(tag) }] : []),
    ...(state.offersPush(row) ? [{
      label: t('tag.push'), icon: Upload, disabledReason: state.pushReason, run: () => void state.push(tag.name),
    }] : []),
    null,
    { label: t('tag.delete'), icon: Trash2, danger: true, run: () => void state.remove(tag) },
  ];
  return (row: TagRow) => (row.here ? ofTag(row, row.here) : onlyThere(row.name));
}

/** `state` is what the list of put-away changes works with. */
export function useStashMenu(state: ReturnType<typeof useStashes>) {
  const { t } = useI18n();
  return (stash: Stash): MenuEntry[] => [
    { label: t('stash.pop'), icon: ArchiveRestore, run: () => void state.pop(stash) },
    null,
    { label: t('stash.drop'), icon: Trash2, danger: true, run: () => void state.drop(stash) },
  ];
}
