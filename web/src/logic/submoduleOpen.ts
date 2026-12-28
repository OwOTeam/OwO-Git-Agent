import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { addFrom } from './adding';
import { useAction, useShell } from './shell';
import { at } from './submodules';
import { useTools } from './tools';
import { useFamily } from './trees';

/** Shows a submodule like any other project. The first time, it is added to the list. */
export function useOpenSubmodule(project: Project) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { close } = useTools();
  const family = useFamily();
  const { busy, run } = useAction();
  const open = (path: string) =>
    run({ name: path, project, operation: t('submodules.open_name', { path }) }, async () => {
      const made = await addFrom(`${at(project)}/open`, { path }, family.has);
      close();
      await family.go(made);
      if (family.has(made.id)) return;
      const parent = family.home(project).name;
      notify({ tone: 'ok', title: t('submodules.opened', { name: made.name, project: parent }), detail: t('submodules.opened_text') });
    });
  return { open, busy };
}
