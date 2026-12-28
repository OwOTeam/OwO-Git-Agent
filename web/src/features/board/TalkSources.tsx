import { MessagesSquare } from 'lucide-react';
import { useI18n } from '../../i18n';
import { AGENTS } from '../../logic/agents';
import type { BoardState } from '../../logic/board';
import { useShell } from '../../logic/shell';
import { useTalkQuestion, useTalkSources, type TalkSources as State } from '../../logic/talkSources';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';
import './board.css';

/** In the settings: whose conversations are read, and where they are. */
export function TalkSourceSettings() {
  const { t } = useI18n();
  const { Card, Loading, Problem, names } = useKit();
  const state = useTalkSources();
  const { sources, allowed, change } = state;
  const { confirm } = useShell();
  const toggle = async (agent: keyof typeof AGENTS, on: boolean) => {
    if (!on && !(await confirm({
      title: t('sources.stop_ask', { agent: AGENTS[agent] }),
      lines: [t('sources.usage_deleted'), t('sources.recount')],
      confirm: t('sources.stop_reading'),
      danger: true,
    }))) return;
    await change(agent, on);
  };
  if (sources.error) return <Problem error={sources.error} onRetry={sources.reload} />;
  if (!sources.data) return <Loading />;
  return (
    <Card title={t('sources.title')}>
      <p className={names.muted}>{t('sources.for_all')}</p>
      <ul className="talk-sources">
        {sources.data.map((source) => (
          <li key={source.agent}>
            <label className={`${names.check} talk-sources__switch`}>
              <Where source={source} paused={source.found && !allowed(source.agent)} />
              <Tick
                type="checkbox"
                role="switch"
                className="switch"
                checked={allowed(source.agent)}
                disabled={!source.found}
                onChange={(event) => void toggle(source.agent, event.target.checked)}
              />
            </label>
          </li>
        ))}
      </ul>
    </Card>
  );
}

function Where({ source, paused }: { paused?: boolean; source: NonNullable<State['sources']['data']>[number] }) {
  const { t } = useI18n();
  const { names } = useKit();
  return (
    <span className="talk-sources__text">
      <strong>{AGENTS[source.agent]}</strong>
      <span className={names.muted}>
        {paused && <>{t('sources.paused')} · </>}
        {source.found ? t('sources.count', { count: source.talks }) : t('sources.missing')}
      </span>
      {source.found && <span className={`${names.muted} break-anywhere`}>{source.folder}</span>}
      {source.found && source.app && <span className={`${names.muted} break-anywhere`}>{t('sources.app', { folder: source.app })}</span>}
    </span>
  );
}

/** The question, above whatever is open. Closing it changes nothing: nothing is read. */
export function TalkConsent({ onClose }: { onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Loading, Window, names } = useKit();
  const state = useTalkSources();
  const question = useTalkQuestion(state);
  return (
    <Window
      title={t('sources.ask')}
      stays
      onClose={onClose}
      footer={
        <>
          <Button disabled={question.saving} onClick={() => void question.answer(false)}>
            {t('sources.refuse')}
          </Button>
          <Button
            kind="primary"
            busy={question.saving}
            disabled={!state.found.length || question.none}
            onClick={() => void question.answer(true)}
          >
            {t('sources.allow')}
          </Button>
        </>
      }
    >
      <p>{t('sources.ask_text')}</p>
      {!state.sources.data && <Loading />}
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
      <p className={names.muted}>{t('sources.scope')}</p>
    </Window>
  );
}

/** In place of the columns, until the user has decided and the board has followed. */
export function TalkGate({ state }: { state: BoardState }) {
  const { t } = useI18n();
  const { Button, Empty, Loading, names } = useKit();
  const { sources, gate, board } = state;
  if (gate !== 'ask') return <Loading label={gate === 'reading' ? t('board.scanning') : undefined} />;
  const kept = board?.cards.length ?? 0;
  const own = () => void sources.decide(Object.fromEntries(sources.found.map(({ agent }) => [agent, false])), true);
  return (
    <Empty icon={MessagesSquare} title={t('sources.gate')}>
      <p>{t('sources.gate_text')}</p>
      {kept > 0 && <p className={names.muted}>{t('sources.kept', { count: kept })}</p>}
      <div className={names.row}>
        <Button kind="primary" onClick={sources.ask}>
          {t('sources.choose')}
        </Button>
        <Button onClick={own}>{t('sources.own_only')}</Button>
      </div>
    </Empty>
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
      {(names || state.found.length > 0) && (
        <Button kind="quiet" onClick={() => (names ? openSettings('board') : state.ask())}>
          {t(names ? 'sources.change' : 'sources.choose')}
        </Button>
      )}
    </span>
  );
}
