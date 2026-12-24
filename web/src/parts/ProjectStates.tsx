import type { Summary } from '../api/types';
import { useI18n } from '../i18n';
import { projectStates } from '../lib/projectState';

/** What waits in a project, in words: a number alone says nothing. */
export function ProjectStates({ summary }: { summary: Summary }) {
  const { t } = useI18n();
  const states = projectStates(summary);
  if (!states.length) return null;
  return (
    <span className="states">
      {states.map(({ name, count }) => (
        <span key={name} className={`states__one states__one--${name}`} title={t(`state.${name}_hint`)}>
          {count !== null && <b>{count}</b>} {t(`state.${name}`, { count: count ?? 0 })}
        </span>
      ))}
    </span>
  );
}
