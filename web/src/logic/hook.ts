import { api } from '../api/client';
import type { Hook } from '../api/secrets';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

/** The Git hook that looks for secrets. It is one file inside of `.git`. */
export function useHook(project: Project) {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const { busy, run } = useAction();
  const at = `/projects/${project.id}/secrets/hook`;
  const hook = useResource(at, () => api.get<Hook>(at));
  const change = (on: boolean) =>
    run({ name: 'hook', project, operation: t(on ? 'hook.on' : 'hook.off') }, async () => {
      const agreed = await confirm({
        title: t(on ? 'hook.on_title' : 'hook.off_title'),
        lines: [t(on ? 'hook.on_text' : 'hook.off_text')],
        items: [hook.data!.path],
        confirm: t(on ? 'hook.on' : 'hook.off'),
      });
      if (!agreed) return;
      await api.put(at, { on }).finally(hook.reload);
      notify({ tone: 'ok', replace: `hook:${project.id}`, title: t(on ? 'hook.is_on' : 'hook.is_off') });
    });
  return { hook: hook.data, busy: busy === 'hook', change };
}
