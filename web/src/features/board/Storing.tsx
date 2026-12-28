import { FilePlus2, GitBranch, Globe, Info } from 'lucide-react';
import type { Project, TaskPlan } from '../../api/types';
import { useI18n } from '../../i18n';
import type { BoardState } from '../../logic/board';
import { useMoving, type Storing } from '../../logic/storing';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import './board.css';

/** Whether a new card stays in this program or goes into a file of the project. */
export function StorePick({ state, className }: { state: BoardState; className: string }) {
  const { t } = useI18n();
  const { inFile, choose } = state.storing;
  return (
    <select
      className={className}
      value={inFile ? 'file' : 'program'}
      aria-label={t('storing.where')}
      onChange={(event) => choose({ inFile: event.target.value === 'file' })}
    >
      <option value="program">{t('storing.program')}</option>
      <option value="file">{t('storing.file')}</option>
    </select>
  );
}

/** Below the field: which file, which branch, and the very lines. */
export function StorePanel({ state }: { state: BoardState }) {
  const { t } = useI18n();
  const { Button, Problem } = useKit();
  const { hidden } = state.finder;
  const { inFile, capture } = state.storing;
  const { plan, error, reload } = capture;
  return (
    <>
      <Unfold>
        {hidden && (
          <div className="store__same" role="status">
            <Info size={16} aria-hidden />
            <span>{t('board.added_hidden', { title: hidden.title })}</span>
            <Button kind="quiet" onClick={() => state.open(hidden.id)}>{t('board.open')}</Button>
          </div>
        )}
      </Unfold>
      <Unfold>{!inFile ? null : plan ? <Panel state={state} plan={plan} /> : error ? <Problem error={error} onRetry={reload} /> : null}</Unfold>
    </>
  );
}

function Panel({ state, plan }: { state: BoardState; plan: TaskPlan }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { storing, typed } = state;
  const [same] = plan.same;
  const title = typed.trim();
  return (
    <section className="store" aria-label={t('storing.file')}>
      <Target storing={storing} plan={plan} />
      {same ? (
        <div className="store__same" role="status">
          <Info size={16} aria-hidden />
          <span>{t('storing.same', { line: same.line, title: same.title })}</span>
          {state.board?.cards.some((card) => card.id === same.there) && (
            <Button kind="quiet" onClick={() => state.open(same.there)}>
              {t('board.open')}
            </Button>
          )}
        </div>
      ) : (
        title && <Lines lines={plan.lines} />
      )}
      <Committing storing={storing} plan={plan} words={title && storing.wording([title], plan.path)} />
    </section>
  );
}

function Target({ storing, plan }: { storing: Storing; plan: TaskPlan }) {
  const { t } = useI18n();
  const { Field, Note, names } = useKit();
  const { places, branch, line, under } = plan;
  const place = storing.placeOfPlan(plan);
  const isNew = !places.some((one) => one.exists);
  return (
    <>
      {isNew && <p>{t('storing.no_file')}</p>}
      {(places.length > 1 || isNew) && (
        <Field label={t(isNew ? 'storing.create_where' : 'storing.which')}>
          <select className={names.input} value={place?.path ?? ''} onChange={(event) => storing.choose({ path: event.target.value })}>
            {!place && <option value="">{t('storing.choose')}</option>}
            {places.map((one) => (
              <option key={one.path} value={one.path}>
                {one.path}
              </option>
            ))}
          </select>
        </Field>
      )}
      {place && (
        <p className="store__place">
          {place.exists ? null : <FilePlus2 size={16} aria-hidden />}
          <strong className="break-anywhere">{place.path}</strong>
          <span className={names.muted}>
            {!place.exists ? t('storing.new_file') : under ? t('storing.under', { line, heading: under }) : t('storing.line', { line })}
          </span>
          {branch && (
            <span className={`store__branch ${names.muted}`}>
              <GitBranch size={14} aria-hidden />
              {t('storing.on_branch', { branch })}
            </span>
          )}
        </p>
      )}
      {place?.exists && !place.used && <Note>{t('storing.unread')}</Note>}
    </>
  );
}

function Lines({ lines }: { lines: string[] }) {
  const { t } = useI18n();
  const { names } = useKit();
  if (!lines.length) return null;
  return (
    <pre className={`store__lines ${names.raw}`} aria-label={t('storing.lines')}>
      {lines.join('\n')}
    </pre>
  );
}

function Committing({ storing, plan, words }: { storing: Storing; plan: TaskPlan; words: string }) {
  const { t } = useI18n();
  const { Diff, Disclose, Field, Note, names } = useKit();
  const { hinder, pending } = plan;
  const { commit, readers, message } = storing;
  // Before the user has chosen a file, nothing can be said about one.
  const isOpen = !storing.placeOfPlan(plan);
  return (
    <>
      {isOpen ? null : hinder ? (
        <p className={names.muted}>{t(`storing.hinder_${hinder}`)}</p>
      ) : (
        <label className={names.check}>
          <input type="checkbox" checked={commit} onChange={(event) => storing.choose({ commit: event.target.checked })} />
          {t('storing.commit_now')}
        </label>
      )}
      <Unfold className={names.stack}>
        {commit && !hinder && !isOpen && (
          <>
            <Field label={t('storing.message')}>
              <input
                className={names.input}
                value={message ?? words}
                placeholder={t('storing.message_empty')}
                onChange={(event) => storing.setMessage(event.target.value)}
              />
            </Field>
            {pending.length > 0 && (
              <>
                <Note>{t('storing.pending')}</Note>
                <Disclose summary={t('storing.pending_show')}>
                  {pending.map((diff, index) => (
                    <Diff key={index} diff={diff} />
                  ))}
                </Disclose>
              </>
            )}
          </>
        )}
      </Unfold>
      {(isOpen || !hinder) && readers === 'public' && (
        <p className="store__public">
          <Globe size={16} aria-hidden /> <span>{t('storing.public')}</span>
        </p>
      )}
      {(isOpen || !hinder) && readers === 'unknown' && <p className={names.muted}>{t('storing.maybe_public')}</p>}
    </>
  );
}

/** Own cards go into the file, one or several at once. */
export function MoveWindow({ project, state }: { project: Project; state: BoardState }) {
  const { moving } = state.storing;
  return moving && <Moving project={project} state={state} first={moving} />;
}

function Moving({ project, state, first }: { project: Project; state: BoardState; first: string[] }) {
  const { t } = useI18n();
  const { Button, Loading, Problem, Window, names } = useKit();
  const { storing } = state;
  const moving = useMoving(project, storing, first);
  const { picked, same, merge, going } = moving;
  const { plan, error, reload } = moving.preview;
  const close = () => storing.move(null);
  return (
    <Window
      title={t('storing.move_title')}
      wide
      stays={state.busy === 'store'}
      onClose={close}
      footer={
        <>
          <Button onClick={close}>{t('common.cancel')}</Button>
          <Button kind="primary" busy={state.busy === 'store'} disabled={!moving.ready} onClick={() => void moving.go()}>
            {t('storing.move_go', { count: going.length })}
          </Button>
        </>
      }
    >
      <p>{t('storing.move_text')}</p>
      <ul className="card-picks" aria-label={t('storing.move_cards')}>
        {storing.movable.map((card) => {
          const known = same.find((one) => one.card === card.id);
          return (
            <li key={card.id}>
              <label className={names.check}>
                <input
                  type="checkbox"
                  checked={picked.includes(card.id)}
                  onChange={(event) => moving.toggle(card.id, event.target.checked)}
                />
                <span className="card-picks__text">
                  <strong>{card.title}</strong>
                  {card.note && <span className={names.muted}>{card.note}</span>}
                </span>
              </label>
              {known && (
                <div className="store__merge">
                  <span>{t('storing.same', { line: known.line, title: known.title })}</span>
                  <label className={names.check}>
                    <input
                      type="checkbox"
                      checked={merge.includes(card.id)}
                      onChange={(event) => moving.setMerge(card.id, event.target.checked)}
                    />
                    {t('storing.merge')}
                  </label>
                  <span className={names.muted}>{t(known.loses_note ? 'storing.merge_loses' : 'storing.merge_keeps')}</span>
                </div>
              )}
            </li>
          );
        })}
      </ul>
      {plan ? (
        <div className="store">
          <Target storing={storing} plan={plan} />
          <Lines lines={plan.lines} />
          <Committing storing={storing} plan={plan} words={moving.words} />
        </div>
      ) : error ? (
        <Problem error={error} onRetry={reload} />
      ) : (
        <Loading />
      )}
    </Window>
  );
}

/** Tasks in files of other branches are not on the board, and not lost. */
export function AwayNote({ state }: { state: BoardState }) {
  const { t } = useI18n();
  const { names } = useKit();
  const away = state.board?.away ?? [];
  if (!away.length) return null;
  return (
    <ul className={`store__away ${names.muted}`}>
      {away.map(({ branch, path, count }) => (
        <li key={`${branch}\n${path}`}>
          <GitBranch size={14} aria-hidden />
          <span>{t('storing.away', { count, branch, file: path })}</span>
        </li>
      ))}
    </ul>
  );
}
