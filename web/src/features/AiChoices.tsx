import type { AgentPolicy, AiPolicy, Project } from '../api/types';
import { useI18n } from '../i18n';
import { useKit } from '../parts/kit';

interface Props {
  draft: Project;
  change: (part: Partial<Project>) => void;
}

/** Who may read the files of a project: models in a cloud, and agents. */
export function AiChoices({ draft, change }: Props) {
  const { t } = useI18n();
  const { Field, names } = useKit();
  const local = draft.ai_policy === 'local_only';
  return (
    <>
      <Field label={t('project.ai')} hint={t('project.ai_hint')}>
        <select
          className={names.input}
          value={draft.ai_policy}
          onChange={(event) => change({ ai_policy: event.target.value as AiPolicy })}
        >
          {(['ask', 'allow', 'local_only'] as const).map((policy) => (
            <option key={policy} value={policy}>
              {t(`project.ai_${policy}`)}
            </option>
          ))}
        </select>
      </Field>
      <Field label={t('project.agents')} hint={t(local ? 'project.agents_local' : 'project.agents_hint')}>
        <select
          className={names.input}
          value={draft.agent_policy}
          disabled={local}
          onChange={(event) => change({ agent_policy: event.target.value as AgentPolicy })}
        >
          {(['ask', 'allow'] as const).map((policy) => (
            <option key={policy} value={policy}>
              {t(`project.agents_${policy}`)}
            </option>
          ))}
        </select>
      </Field>
    </>
  );
}
