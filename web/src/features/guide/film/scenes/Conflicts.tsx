import { Check, TriangleAlert } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { useShell } from '../../../../logic/shell';
import { useKit } from '../../../../parts/kit';
import { Frame, type SceneProps } from '../parts';

/** Two versions of a line, each with its name, and one is taken. */
export function ConflictsScene({ beat }: SceneProps) {
  const { t } = useI18n();
  const { Button, Card, Tag, names } = useKit();
  const { settings } = useShell();
  // The two sides look different in the two interfaces.
  const glass = settings.interface === 'glass';
  const isDecided = beat > 1;
  const sides = [
    { letter: 'a', role: 'current_branch', name: 'main', by: t('film.made_price'), code: 'const price = "12 €";' },
    { letter: 'b', role: 'incoming_branch', name: 'search', by: t('film.made_search'), code: 'const price = 12;' },
  ];
  return (
    <Frame view="conflicts">
      <div className="film-ask">
        <Card
          title="src/price.ts"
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
              <Button icon={isDecided ? Check : undefined}>{t('conflict.use_a')}</Button>
            </span>
            <Button>{t('conflict.use_b')}</Button>
            <Button>{t('conflict.use_both')}</Button>
          </div>
          <div className="film-result">
            <strong>{t('conflict.result')}</strong>
            <pre className="code">{isDecided ? <span className="film-in">{sides[0]!.code}</span> : <span className={names.muted}>…</span>}</pre>
          </div>
        </Card>
      </div>
    </Frame>
  );
}
