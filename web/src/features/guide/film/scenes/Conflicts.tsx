import { Check, CheckCircle2, Circle, TriangleAlert } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { useShell } from '../../../../logic/shell';
import { useKit } from '../../../../parts/kit';
import { Asked, Frame, type SceneProps } from '../parts';

/** Two versions of a line, each with its name, and one is taken. */
export function ConflictsScene({ step, beat }: SceneProps) {
  const { t } = useI18n();
  const { Button, Card, Tag, names } = useKit();
  const { settings } = useShell();
  // The two sides look different in the two interfaces.
  const glass = settings.interface === 'glass';
  const isDecided = step > 0 || beat > 1;
  const isSaved = step > 0 && beat > 2;
  const isAsked = step > 0 && (beat === 1 || beat === 2);
  const path = 'src/price.ts';
  const sides = [
    { letter: 'a', role: 'current_branch', name: 'main', by: t('film.made_price'), code: 'const price = "12 €";' },
    { letter: 'b', role: 'incoming_branch', name: 'search', by: t('film.made_search'), code: 'const price = 12;' },
  ];
  return (
    <Frame view={isSaved ? 'changes' : 'conflicts'}>
      {isSaved ? (
        <div className="film-ask">
          <Card title={t('operation.merge')}>
            <Button kind="primary">{t('operation.finish_merge')}</Button>
          </Card>
        </div>
      ) : (
        <div className="film-ask">
          <h3 className="film-path">{path}</h3>
          <Card
            title={t('conflict.number', { number: 1, total: 1 })}
            mark={
              <Tag tone={isDecided ? 'good' : 'warning'} icon={isDecided ? Check : TriangleAlert}>
                {t(isDecided ? 'conflict.decided' : 'conflict.undecided')}
              </Tag>
            }
          >
            <div className="film-sides">
              {sides.map(({ letter, role, name, by, code }) => (
                <figure
                  key={letter}
                  className={glass ? `version ${letter}` : `version version--${letter}`}
                  data-taken={(isDecided && letter === 'a') || undefined}
                >
                  <figcaption>
                    <span className={glass ? `letter ${letter}` : `side side--${letter}`}>{letter.toUpperCase()}</span>
                    <span>
                      {t(`side.${role}`)} · {name}
                      <small className={names.muted}>{by}</small>
                    </span>
                  </figcaption>
                  <pre className="code">{code}</pre>
                </figure>
              ))}
            </div>
            <div className={names.row}>
              <span data-at="mine">
                <Button icon={isDecided ? CheckCircle2 : Circle}>{t('conflict.use_a')}</Button>
              </span>
              <Button icon={Circle}>{t('conflict.use_b')}</Button>
              <Button icon={Circle}>{t('conflict.use_both')}</Button>
            </div>
            <div className="film-result">
              <strong>{t('conflict.result')}</strong>
              <pre className="code">{isDecided ? <span className="film-in">{sides[0]!.code}</span> : <span className={names.muted}>…</span>}</pre>
            </div>
          </Card>
          {step > 0 && (
            <footer>
              <span className={names.muted}>{t('conflict.all_decided')}</span>
              <span data-at="save">
                <Button kind="primary" icon={CheckCircle2}>{t('conflict.save')}</Button>
              </span>
            </footer>
          )}
        </div>
      )}
      {isAsked && (
        <Asked title={t('conflict.save_title', { path })} line={t('conflict.save_text')} confirm={t('conflict.save')} />
      )}
    </Frame>
  );
}
