import { useI18n } from '../../../i18n';
import { useGuide } from '../../../logic/guide';
import { part } from '../../../parts/part';
import { useModal } from '../../../parts/useModal';
import { Hello } from './Hello';
import './film.css';

const Theatre = part(() => import('./Theatre'));

/** Fills the window: how it looks, the film, and what else there is to see. */
export function Film({ hasProjects }: { hasProjects: boolean }) {
  const { t } = useI18n();
  const { page, showing, skip, begin } = useGuide();
  const leave = () => (page === 'more' ? begin() : skip(hasProjects));
  // It has no place beside it, and it is not closed by accident.
  const { ref, onCancel } = useModal({ onClose: leave, stays: true });
  return (
    <dialog ref={ref} className="film" aria-label={t(page === 'welcome' ? 'guide.welcome' : 'film.label')} onCancel={onCancel}>
      {page === 'welcome' ? <Hello onSkip={leave} /> : <Theatre showing={page === 'film' ? showing : null} onSkip={leave} />}
    </dialog>
  );
}
