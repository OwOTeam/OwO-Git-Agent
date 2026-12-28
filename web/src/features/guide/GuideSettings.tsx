import { Check, MapPin, Play, RotateCcw } from 'lucide-react';
import { useI18n } from '../../i18n';
import { lengthsOf, roughly, total } from '../../lib/film';
import { readWatched } from '../../lib/watched';
import { BASIC, EXTRA } from '../../logic/chapters';
import { useGuide } from '../../logic/guide';
import { useKit } from '../../parts/kit';
import './guide.css';

const GROUPS = [
  { name: 'basics', chapters: BASIC },
  { name: 'extras', chapters: EXTRA },
] as const;

/** In the settings: go on with the guide, see it again, or only the part that somebody looks for. */
export function GuideSettings() {
  const { t, language } = useI18n();
  const { Button, Card, names } = useKit();
  const { stopped, watch, watchOne, showAround } = useGuide();
  const { seen } = readWatched();
  const time = roughly(total(lengthsOf(BASIC, language, t)), language);
  return (
    <Card title={t('settings.guide')}>
      <div className="guide-again">
        <p className={names.muted}>{t('settings.guide_hint', { time })}</p>
        <div className={names.row}>
          {stopped && (
            <Button icon={Play} onClick={() => watch({ goesOn: true, way: 'settings' })}>
              {t('film.go_on', { chapter: t(`film.${stopped}`) })}
            </Button>
          )}
          <Button icon={stopped ? RotateCcw : Play} onClick={() => watch({ way: 'settings' })}>
            {t(stopped ? 'film.from_start' : 'settings.guide_open')}
          </Button>
          <Button icon={MapPin} onClick={() => showAround('settings')}>
            {t('guide.around')}
          </Button>
        </div>
        {GROUPS.map(({ name, chapters }) => (
          <div key={name} role="group" aria-label={t(`film.${name}`)}>
            <p className="guide-again__name">{t(`film.${name}`)}</p>
            <div className={names.row}>
              {chapters.map(({ id }) => {
                const isSeen = seen.includes(id);
                const only = t('film.only', { name: t(`film.${id}`) });
                return (
                  <Button key={id} kind="quiet" icon={isSeen ? Check : Play} label={isSeen ? `${only}, ${t('film.seen')}` : only} onClick={() => watchOne(id)}>
                    {t(`film.${id}`)}
                  </Button>
                );
              })}
            </div>
          </div>
        ))}
      </div>
    </Card>
  );
}
