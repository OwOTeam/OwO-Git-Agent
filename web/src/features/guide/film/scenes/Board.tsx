import { Bot, Check, FileText } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { AGENT_NAMES } from '../../../../logic/agents';
import { PARTS } from '../../../../logic/conversations';
import { useKit } from '../../../../parts/kit';
import { Tick } from '../../../../parts/Tick';
import { Asked, Frame, Moving, Told, type SceneProps } from '../parts';

const FILE = 'docs/TODO.md';
const LANES = ['planned', 'doing', 'done'] as const;
type Lane = (typeof LANES)[number];

/** Lines of a file and a conversation become cards. Then one of them is finished. */
export function BoardScene({ step, beat: moment, still }: SceneProps) {
  const { t } = useI18n();
  const { Views, names } = useKit();
  const beat = still && step > 0 ? 4 : moment;
  const isBoard = step > 0 || beat > 0;
  /** It is dragged, and stays where it was until the question is answered. */
  const isHeld = step > 0 && beat > 1 && beat < 5;
  const isAsked = isHeld && beat > 2;
  const isDone = step > 0 && beat > 4;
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
          <>
            <Views
              label={t('talks.parts')}
              value="cards"
              options={PARTS.map((part) => ({ id: part, label: t(`talks.part_${part}`) }))}
              onChange={() => {}}
            />
            <div className="film-lanes">
              {LANES.map((lane) => {
                const here = cards.filter((card) => card.lane === lane);
                return (
                  <section key={lane} data-at={lane}>
                    <h3>
                      {t(`board.stage_${lane}`)} <span className={names.muted}>{here.length}</span>
                    </h3>
                    {here.map(({ id, title, inFile }) => (
                      <div
                        key={id}
                        className="film-lanes__card"
                        data-key={`card ${id}`}
                        data-held={(isHeld && id === 'covers') || undefined}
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
          </>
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
        <Asked title={t('board.tick_title')} line={t('board.tick_at', { file: FILE, line: 12 })} confirm={t('board.tick_and_move', { file: 'TODO.md' })}>
          {(['tick', 'move'] as const).map((id) => (
            <label key={id} className={names.check}>
              <Tick type="radio" name="film-tick" checked={id === 'tick'} readOnly />
              <span>{t(`board.tick_${id}`)}</span>
            </label>
          ))}
        </Asked>
      )}
      {isDone && <Told icon={Check}>{t('board.ticked', { file: FILE })}</Told>}
    </Frame>
  );
}
