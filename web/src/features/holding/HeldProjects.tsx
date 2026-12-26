import { useI18n } from '../../i18n';
import { useHolding } from '../../logic/holding';
import { useKit } from '../../parts/kit';
import '../visits/visits.css';

/** Where agents outside wait for the user before Git, and the end of it. `none` says so if there is no such project. */
export function HeldProjects({ none }: { none?: boolean }) {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const { data, projects, busy, hold } = useHolding();
  if (!data || (!projects.length && !none)) return null;
  return (
    <section aria-label={t('hold.projects')}>
      <h3 className="visits__title">{t('hold.projects')}</h3>
      {projects.length === 0 && <p className={names.none}>{t('hold.none')}</p>}
      <ul className="visits">
        {projects.map((project) => (
          <li key={project.id}>
            <strong className="visits__text">{project.name}</strong>
            <Button busy={busy === project.id} label={t('hold.stop_one', { project: project.name })} onClick={() => void hold(project, false)}>
              {t('hold.stop')}
            </Button>
          </li>
        ))}
      </ul>
    </section>
  );
}
