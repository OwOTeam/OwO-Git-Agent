import { Check, Play } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useI18n } from '../../../i18n';
import { lengthsOf, roughly, total } from '../../../lib/film';
import { readWatched } from '../../../lib/watched';
import { chaptersOf, EXTRA, type ChapterId } from '../../../logic/chapters';
import { useGuide } from '../../../logic/guide';
import { useKit } from '../../../parts/kit';

/** What else there is. Nothing is ticked: whoever wants to begin can begin. */
export function More() {
  const { t, language } = useI18n();
  const { Button, IconButton, Tag, names } = useKit();
  const { watchChosen, begin } = useGuide();
  const { seen } = readWatched();
  const [chosen, choose] = useState<ReadonlySet<ChapterId>>(new Set());
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    title.current?.focus({ preventScroll: true });
  }, []);
  const length = (ids: readonly ChapterId[]) => roughly(total(lengthsOf(chaptersOf(ids), language, t)), language);
  const ids = EXTRA.map(({ id }) => id).filter((id) => chosen.has(id));
  const isAll = ids.length === EXTRA.length;
  const toggle = (id: ChapterId) => {
    const next = new Set(chosen);
    if (!next.delete(id)) next.add(id);
    choose(next);
  };
  return (
    <div className="film-page film-more">
      <div className="film-more__head">
        <div>
          <h2 ref={title} tabIndex={-1}>
            {t('film.more')}
          </h2>
          <p>{t('film.more_text')}</p>
        </div>
        <Button kind="quiet" onClick={() => choose(new Set(isAll ? [] : EXTRA.map(({ id }) => id)))}>
          {t(isAll ? 'film.more_none' : 'film.more_all')}
        </Button>
      </div>
      <ul>
        {EXTRA.map(({ id }) => (
          <li key={id} data-chosen={chosen.has(id) || undefined}>
            <label>
              <input type="checkbox" checked={chosen.has(id)} onChange={() => toggle(id)} />
              <span>
                <strong>{t(`film.${id}`)}</strong>
                <span className={names.muted}>{t(`film.${id}_text`)}</span>
              </span>
            </label>
            <span className="film-more__end">
              {seen.includes(id) ? (
                <Tag tone="good" icon={Check}>
                  {t('film.seen')}
                </Tag>
              ) : (
                <span className={names.muted}>{length([id])}</span>
              )}
              <IconButton icon={Play} label={t('film.only', { name: t(`film.${id}`) })} onClick={() => watchChosen([id])} />
            </span>
          </li>
        ))}
      </ul>
      <footer>
        <Button kind={ids.length ? 'quiet' : 'primary'} onClick={begin}>
          {t('guide.start')}
        </Button>
        {ids.length > 0 && (
          <Button kind="primary" icon={Play} onClick={() => watchChosen(ids)}>
            {t('film.more_watch', { count: ids.length, time: length(ids) })}
          </Button>
        )}
      </footer>
    </div>
  );
}
