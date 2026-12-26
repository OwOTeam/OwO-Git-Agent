import { api, toApiError } from '../api/client';
import type { Forecast } from '../api/forecast';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { useBranchOff } from './branchOff';
import { useRehearse } from './rehearsed';
import { useSecretCheck } from './secrets';
import type { Question } from './shell';
import { useWatched, type Carried, type Ways } from './transfers';

interface Options extends Ways {
  /** Says more than that something is pushed. */
  about?: Partial<Question>;
  /** The branch on the remote can be replaced if it has other commits. */
  replace?: boolean;
}

/** Pushes the branch in use. False if the user stopped it, or if there is nothing to push. */
export function usePushOf() {
  const { t } = useI18n();
  const check = useSecretCheck();
  const rehearse = useRehearse();
  const branchOff = useBranchOff();
  const watched = useWatched();
  const carry = async (project: Project, { about, replace = false }: Options): Promise<boolean> => {
    const accepted = await check(project, { before: 'push' });
    if (!accepted) return false;
    // The commits here come along to the new branch.
    const detour = {
      label: t('git.branch_title'),
      run: () => void branchOff(project, null, t('rule_ahead.here')),
    };
    const send = async (mode: 'normal' | 'force_with_lease', question: (forecast: Forecast) => Question) => {
      const act = (headers: Record<string, string>) =>
        api.post(`/projects/${project.id}/push`, { mode, accepted }, headers);
      const plan = { does: 'push', mode } as const;
      return (await rehearse(project, { plan, question, nothing: t('sync.nothing_to_push'), act })) !== null;
    };
    try {
      return await send('normal', ({ to, rehearsal }) => ({
        title: t('sync.push_title', { branch: [...new Set(to.flatMap((there) => there.branches))].join(', ') }),
        lines: [],
        confirm: t('sync.push'),
        // What everybody has seen cannot be taken back.
        easy: to.length > 0 && to.every((there) => there.public === false) && !rehearsal?.unpushed.length,
        detour,
        ...about,
      }));
    } catch (reason) {
      if (!replace || toApiError(reason).code !== 'git_push_rejected') throw reason;
      return send('force_with_lease', () => ({
        title: t('sync.force_title'),
        lines: [t('sync.force_text'), t('sync.force_when')],
        confirm: t('sync.force'),
        danger: true,
        detour,
      }));
    }
  };
  return async (project: Project, options: Options = {}): Promise<Carried | false> => {
    const { result, last } = await watched(project, 'push', () => carry(project, options), options);
    return result && { last };
  };
}

/** The same for one project. */
export function usePush(project: Project) {
  const push = usePushOf();
  return (options?: Options) => push(project, options);
}
