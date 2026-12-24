import { Check, TriangleAlert } from 'lucide-react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useProtection } from '../../logic/leaks';
import { useKit } from '../../parts/kit';
import { OutLink } from '../../parts/OutLink';

/** Whether GitHub looks for secrets itself. Only shows it: changing it is up to the owner. */
export function GitHubGuard({ project }: { project: Project }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { data, error } = useProtection(project);
  if (!data && !error) return null;
  const off = data && (data.scanning === false || data.push_protection === false);
  return (
    <section className="leaks__group">
      <h3>{t('leaks.github_title')}</h3>
      {error && <p className={names.muted}>{t('leaks.github_failed')}</p>}
      {data && (
        <>
          <ul className="leaks__guard">
            <Line label={t('leaks.github_scanning')} on={data.scanning} />
            <Line label={t('leaks.github_push')} on={data.push_protection} />
          </ul>
          {data.scanning === null && <p className={names.muted}>{t('leaks.github_unseen')}</p>}
          {off && data.private && <p className={names.muted}>{t('leaks.github_paid')}</p>}
          {off && <OutLink href={data.settings}>{t('leaks.github_settings')}</OutLink>}
        </>
      )}
    </section>
  );
}

function Line({ label, on }: { label: string; on: boolean | null }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  return (
    <li>
      <span>{label}</span>
      {on === null && <Tag>{t('leaks.github_unknown')}</Tag>}
      {on === true && (
        <Tag tone="good" icon={Check}>
          {t('leaks.github_on')}
        </Tag>
      )}
      {on === false && (
        <Tag tone="warning" icon={TriangleAlert}>
          {t('leaks.github_off')}
        </Tag>
      )}
    </li>
  );
}
