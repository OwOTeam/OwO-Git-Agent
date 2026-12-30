import type { AgentPolicy, AiPolicy, Project } from '../api/types';
import { useI18n } from '../i18n';
import { useKit } from '../parts/kit';
import { useStay } from '../parts/usePress';

interface Choice<T> {
  value: T;
  onChange: (choice: T) => void;
  label?: string;
  busy?: boolean;
  first?: boolean;
}

/** Short labels in a row of projects. The project dialog explains each option in full. */
export function CloudChoice({ value, onChange, label, busy, first }: Choice<AiPolicy>) {
  const { t } = useI18n();
  const { names } = useKit();
  const { attributes, refuses } = useStay<HTMLSelectElement>({ busy });
  return (
    <select
      {...attributes}
      data-focus={first || undefined}
      aria-label={label}
      className={names.input}
      value={value}
      onChange={(event) => !refuses && onChange(event.target.value as AiPolicy)}
    >
      <option value="ask">{t(label ? 'permissions.ask' : 'project.ai_ask')}</option>
      <option value="allow">{t(label ? 'permissions.allow' : 'project.ai_allow')}</option>
      <option value="local_only">{t('project.ai_local_only')}</option>
    </select>
  );
}

export function TaskChoice({ value, onChange, label, busy, local }: Choice<AgentPolicy> & { local: boolean }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { attributes, refuses } = useStay<HTMLSelectElement>({ busy, disabled: local });
  return (
    <select
      {...attributes}
      aria-label={label}
      title={local ? t('project.agents_local') : undefined}
      className={names.input}
      value={local && label ? '' : value}
      onChange={(event) => !refuses && !local && onChange(event.target.value as AgentPolicy)}
    >
      {local && label && <option value="">{t('rule_change.may_not')}</option>}
      <option value="ask">{t(label ? 'permissions.ask' : 'project.agents_ask')}</option>
      <option value="allow">{t(label ? 'permissions.allow' : 'project.agents_allow')}</option>
    </select>
  );
}

interface Props {
  draft: Project;
  change: (part: Partial<Project>) => void;
}

/** Who may read the files of a project: models in a cloud, and agents. */
export function AiChoices({ draft, change }: Props) {
  const { t } = useI18n();
  const { Field } = useKit();
  const local = draft.ai_policy === 'local_only';
  return (
    <>
      <Field label={t('project.ai')} hint={t('project.ai_hint')}>
        <CloudChoice value={draft.ai_policy} onChange={(ai_policy) => change({ ai_policy })} />
      </Field>
      <Field label={t('project.agents')} hint={t(local ? 'project.agents_local' : 'project.agents_hint')}>
        <TaskChoice value={draft.agent_policy} local={local} onChange={(agent_policy) => change({ agent_policy })} />
      </Field>
    </>
  );
}
