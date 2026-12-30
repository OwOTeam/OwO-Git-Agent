import { useState } from 'react';
import { api } from '../api/client';
import { UNCHECKED, type Before, type Finding, type Screening } from '../api/secrets';
import type { Project, Status } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import { useAction, useShell } from './shell';
import { useTools } from './tools';
import { holdSpinner } from './waiting';

const at = (project: Project) => `/projects/${project.id}/secrets`;
const look = (project: Project, before: Before) => api.post<Screening>(`${at(project)}/check`, before);
const isClean = ({ findings, unread, failed }: Screening) => !findings.length && !unread.length && !failed;

export const isPush = ({ before }: Before) => before.startsWith('push');

/**
 * Looks for secrets before a commit or a push and shows them. Gives the ids
 * the user accepted, or null if it should not go on. The service checks once
 * more, so forgetting this only leads to a refusal. `agreed` are ids the user
 * accepted a moment ago.
 */
export function useSecretCheck() {
  const { open } = useTools();
  return async (project: Project, before: Before, agreed: string[] = []): Promise<string[] | null> => {
    const first = await look(project, before);
    if (isClean(first)) return [];
    const known = first.findings.every(({ id }) => agreed.includes(id));
    if (known && !first.failed) return agreed;
    return new Promise((answer) => {
      const release = holdSpinner();
      open({
        kind: 'secrets',
        project,
        before,
        first,
        answer: (accepted) => {
          release();
          answer(accepted);
        },
      });
    });
  };
}

export interface FoundFile {
  path: string;
  findings: Finding[];
}

/** The findings of one check, and what can be done about them. */
export function useFindings(
  project: Project,
  before: Before,
  first: Screening,
  answer: (accepted: string[] | null) => void,
) {
  const { t } = useI18n();
  const { notify, fail } = useShell();
  const { open, close } = useTools();
  const { busy, run } = useAction();
  const [found, setFound] = useState(first);
  const [seen, setSeen] = useState(false);

  const finish = (accepted: string[] | null) => {
    close();
    answer(accepted);
  };
  const files: FoundFile[] = [];
  for (const finding of found.findings) {
    const file = files.find(({ path }) => path === finding.path);
    if (file) file.findings.push(finding);
    else files.push({ path: finding.path, findings: [finding] });
  }

  const notSecret = (finding: Finding) =>
    run({ name: finding.id, project, operation: t('secrets.not_secret') }, async () => {
      const { id, path, kind } = finding;
      await api.post(`${at(project)}/marks`, { marks: [{ id, path, kind }] });
      setFound(await look(project, before));
      const undo = async () => {
        await api.post(`${at(project)}/marks/remove`, { ids: [id] });
        setFound(await look(project, before));
      };
      notify({
        tone: 'ok',
        title: t('secrets.marked'),
        action: { label: t('common.undo'), run: () => void undo().catch((error) => fail(error, undefined, { project: project.name, operation: t('common.undo') })) },
      });
    });

  const unstage = async (path: string) => {
    await api.post(`/projects/${project.id}/unstage`, { paths: [path] });
    announce(project.id);
  };
  /** Takes a file out of this commit. The file itself stays as it is. */
  const leaveOut = (path: string) =>
    run({ name: path, project, operation: t('secrets.leave_out') }, async () => {
      await unstage(path);
      const { staged } = await api.get<Status>(`/projects/${project.id}/status`);
      if (staged.length || before.before === 'amend') return setFound(await look(project, before));
      finish(null);
      notify({ tone: 'ok', title: t('secrets.nothing_left') });
    });
  const ignore = (path: string) =>
    run({ name: path, project, operation: t('secrets.ignore') }, async () => {
      await unstage(path);
      finish(null);
      open({ kind: 'ignore_file', project, path });
    });

  const staged = before.before === 'commit';
  const clean = isClean(found);
  return {
    found,
    files,
    clean,
    busy,
    push: isPush(before),
    seen: seen || clean,
    setSeen,
    notSecret,
    /** Only what is staged can be taken out again. */
    leaveOut: staged ? leaveOut : undefined,
    ignore: staged ? ignore : undefined,
    /** Commits that only exist here can still be changed. */
    tidy:
      before.before === 'push'
        ? () => {
            finish(null);
            open({ kind: 'tidy', project });
          }
        : undefined,
    cancel: () => finish(null),
    goOn: () => finish([...found.findings.map(({ id }) => id), ...(found.failed ? [UNCHECKED] : [])]),
  };
}
