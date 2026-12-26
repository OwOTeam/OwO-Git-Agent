import type { Project } from '../../api/types';
import { api } from '../../api/client';
import { useI18n } from '../../i18n';
import { useResource } from '../../lib/useResource';
import { useHolding } from '../../logic/holding';
import { useKit } from '../../parts/kit';
import { HookList } from '../follow/HookList';
import { ProjectSelect } from '../ProjectSelect';
import { HeldProjects } from './HeldProjects';

/** In the settings: agents outside wait for the user before they change something with Git. */
export function HoldCard() {
  const { t } = useI18n();
  const { Card, Field, names } = useKit();
  const all = useResource('hold-projects', () => api.get<{ projects: Project[] }>('/projects'));
  const { isHeld, hold } = useHolding();
  const free = all.data?.projects.filter(({ id }) => !isHeld(id)) ?? [];
  const add = (id: string) => {
    const project = free.find((one) => one.id === id);
    if (project) void hold(project, true);
  };
  return (
    <Card title={t('hold.title')}>
      <p>{t('hold.text')}</p>
      <p className={names.muted}>{t('hold.limits')}</p>
      <HookList kind="hold" label={t('hold.title')} />
      <HeldProjects none />
      {free.length > 0 && (
        <Field label={t('hold.add')}>
          <ProjectSelect projects={free} all={t('hold.choose')} value="" onChange={add} />
        </Field>
      )}
    </Card>
  );
}
