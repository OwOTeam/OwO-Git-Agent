import { ShieldAlert } from 'lucide-react';
import type { Project, Summary } from '../../api/types';
import { useI18n } from '../../i18n';
import { useLeakBar } from '../../logic/leaks';
import { useKit } from '../../parts/kit';
import './leaks.css';

/** Secrets of this project were pushed. Stays until they are replaced or put off. */
export function LeakBar({ project, summary }: { project: Project; summary: Summary | undefined }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { open, later, busy } = useLeakBar(project);
  const count = summary?.leaks.pressing ?? 0;
  if (!count) return null;
  return (
    <section className="leak-bar" role="alert">
      <ShieldAlert size={18} aria-hidden />
      <p>{t('leaks.bar', { count })}</p>
      <Button onClick={open}>{t('leaks.look')}</Button>
      <Button kind="quiet" busy={busy} onClick={() => void later()}>
        {t('leaks.later')}
      </Button>
    </section>
  );
}
