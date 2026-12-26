import { Bot, Check, FileText } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { AGENT_NAMES } from '../../../../logic/agents';
import { useKit } from '../../../../parts/kit';
import { Frame, Moving, Told, type SceneProps } from '../parts';

const FILE = 'docs/TODO.md';
const LANES = ['planned', 'doing', 'done'] as const;
type Lane = (typeof LANES)[number];

/** Lines of a file and a conversation become cards. Then one of them is finished. */
export function BoardScene({ step, beat, still }: SceneProps) {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const isBoard = step > 0 || beat > 0;
  const isAsked = step > 0 && beat > 1 && beat < 4 && !still;
  const isDone = step > 0 && beat > 1;
  const isTicked = step > 0 && beat > 3;
  const lines = [
    { id: 'covers', title: t('film.card_covers'), lane: (isDone ? 'done' : 'planned') as Lane, ticked: false },
    { id: 'search', title: t('film.made_search'), lane: 'planned' as Lane, ticked: false },
    { id: 'amount', title: t('film.made_amount'), lane: 'done' as Lane, ticked: true },
  ];
  const talk = { id: 'talk', title: t('film.card_talk'), lane: 'doing' as Lane };
  const cards = [...lines.map((one) => ({ ...one, inFile: true })), { ...talk, inFile: false }];
  return (
    <Frame view="board">
      <Moving moment={`${isBoard} ${isDone}`}>
        {isBoard ? (
          <div className="film-lanes">
            {LANES.map((lane) => {
              const here = cards.filter((card) => card.lane === lane);
              return (
                <section key={lane}>
                  <h3>
                    {t(`board.stage_${lane}`)} <span className={names.muted}>{here.length}</span>
                  </h3>
                  {here.map(({ id, title, inFile }) => (
                    <div
                      key={id}
                      className="film-lanes__card"
                      data-key={`card ${id}`}
                      data-held={(isAsked && id === 'covers') || undefined}
                      data-at={id === 'covers' ? 'card' : undefined}
                    >
                      <strong>{title}</strong>
                      <span className={names.muted}>
                        {inFile ? <FileText size={13} aria-hidden /> : <Bot size={13} aria-hidden />}
                        {t(inFile ? 'board.kept_file' : 'board.kept_talk')}
                      </span>
                    </div>
                  ))}
                </section>
              );
            })}
          </div>
        ) : (
          <div className="film-origins">
            <section>
              <h3 className="film-path">{FILE}</h3>
              <ul>
                {lines.map(({ id, title, ticked }) => (
                  <li key={id} data-key={`card ${id}`}>
                    <span className="film-box" data-ticked={ticked || undefined}>
                      {ticked && <Check size={12} aria-hidden />}
                    </span>
                    {title}
                  </li>
                ))}
              </ul>
            </section>
            <section>
              <h3>{AGENT_NAMES.claude}</h3>
              <ul>
                <li data-key="card talk">
                  <Bot size={16} aria-hidden />
                  {talk.title}
                </li>
              </ul>
            </section>
          </div>
        )}
      </Moving>
      {isAsked && (
        <div className="film-question film-in">
          <h3>{t('board.tick_title')}</h3>
          <p className={names.muted}>{t('board.tick_text', { file: FILE, line: 12 })}</p>
          {(['tick', 'move'] as const).map((id) => (
            <label key={id} className={names.check}>
              <input type="radio" name="film-tick" checked={id === 'tick'} readOnly tabIndex={-1} />
              <span>{t(`board.tick_${id}`)}</span>
            </label>
          ))}
          <span data-at="tick">
            <Button kind="primary">{t('board.tick_confirm')}</Button>
          </span>
        </div>
      )}
      {isTicked && <Told icon={Check}>{t('board.ticked', { file: FILE })}</Told>}
    </Frame>
  );
}
