import { useI18n } from '../../i18n';
import { AGENTS } from '../../logic/board';
import { useShell } from '../../logic/shell';
import { useTalkQuestion, useTalkSources, type TalkSources as State } from '../../logic/talkSources';
import { useKit } from '../../parts/kit';
import './board.css';

/** In the settings: whose conversations are read, and where they are. */
export function TalkSourceSettings() {
  const { t } = useI18n();
  const { Card, Loading, Problem, names } = useKit();
  const state = useTalkSources();
  const { sources, allowed, decide } = state;
  if (sources.error) return <Problem error={sources.error} onRetry={sources.reload} />;
  if (!sources.data) return <Loading />;
  return (
    <Card title={t('sources.title')}>
      <p className={names.muted}>{t('sources.text')}</p>
      <ul className="talk-sources">
        {sources.data.map((source) => (
          <li key={source.agent}>
            <label className={names.check}>
              <input
                type="checkbox"
                role="switch"
                className="switch"
                checked={allowed(source.agent) === true}
                disabled={!source.found}
                onChange={(event) => void decide({ [source.agent]: event.target.checked })}
              />
              <Where source={source} />
            </label>
          </li>
        ))}
      </ul>
    </Card>
  );
}

function Where({ source }: { source: NonNullable<State['sources']['data']>[number] }) {
  const { t } = useI18n();
  const { names } = useKit();
  return (
    <span className="talk-sources__text">
      <strong>{AGENTS[source.agent]}</strong>
      <span className={names.muted}>
        {source.found ? t('sources.count', { count: source.talks }) : t('sources.missing')}
      </span>
      {source.found && <span className={`${names.muted} break-anywhere`}>{source.folder}</span>}
    </span>
  );
}

/** On the board, before anything was read. */
export function TalkQuestion({ state }: { state: State }) {
  const { t } = useI18n();
  const { Button, Card, names } = useKit();
  const question = useTalkQuestion(state);
  return (
    <Card title={t('sources.ask')}>
      <p>{t('sources.ask_text')}</p>
      <ul className="talk-sources">
        {state.found.map((source) => (
          <li key={source.agent}>
            <label className={names.check}>
              <input
                type="checkbox"
                checked={question.chosen(source.agent)}
                onChange={() => question.toggle(source.agent)}
              />
              <Where source={source} />
            </label>
          </li>
        ))}
      </ul>
      <div className={names.row}>
        <Button kind="primary" disabled={question.none} onClick={() => void question.answer(true)}>
          {t('sources.allow')}
        </Button>
        <Button onClick={() => void question.answer(false)}>{t('sources.refuse')}</Button>
      </div>
    </Card>
  );
}

/** Says all the time whose conversations the board is made of. */
export function ReadFrom({ state }: { state: State }) {
  const { t } = useI18n();
  const { openSettings } = useShell();
  const { Button } = useKit();
  if (!state.sources.data) return null;
  const names = state.read.map((agent) => AGENTS[agent]).join(', ');
  return (
    <span className="read-from">
      <span>{names ? t('sources.from', { names }) : t('sources.none')}</span>
      <Button kind="quiet" onClick={() => openSettings('board')}>
        {t('sources.change')}
      </Button>
    </span>
  );
}
