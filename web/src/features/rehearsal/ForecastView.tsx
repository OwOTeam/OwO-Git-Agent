import { ArrowRight, Globe, Lock } from 'lucide-react';
import type { Forecast, Target } from '../../api/forecast';
import { useI18n } from '../../i18n';
import { useKit } from '../../parts/kit';
import { Facts, hasPictures, Pictures } from './Pictures';

/** What the user's own operation will do, as part of the question about it. */
export function ForecastView({ forecast }: { forecast: Forecast }) {
  const { rehearsal, to } = forecast;
  return (
    <div className="rehearsal">
      {to && <Goal to={to} />}
      {rehearsal && <Facts rehearsal={rehearsal} quiet />}
      {hasPictures(rehearsal) && <Pictures rehearsal={rehearsal!} live />}
    </div>
  );
}

/** Where it goes, and who can see it there. */
function Goal({ to }: { to: Target }) {
  const { t } = useI18n();
  const { Note, names } = useKit();
  const { branch, url, github } = to;
  return (
    <>
      <p className="rehearsal__goal">
        <ArrowRight size={16} aria-hidden />
        <span>{branch ? t('rehearse.to_branch', { branch, url }) : t('rehearse.to', { url })}</span>
      </p>
      {github && to.public && (
        <p className="rehearsal__alarm">
          <Globe size={16} aria-hidden /> {t('rehearse.public')}
        </p>
      )}
      {github && to.public === false && (
        <p className={`rehearsal__goal ${names.muted}`}>
          <Lock size={16} aria-hidden /> <span>{t('rehearse.private')}</span>
        </p>
      )}
      {github && to.public === null && <Note>{t('rehearse.visibility_unknown')}</Note>}
    </>
  );
}
