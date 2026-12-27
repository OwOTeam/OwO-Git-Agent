import { GitFork } from 'lucide-react';
import { useMemo, type ReactNode } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { openTab } from '../../logic/openTab';
import { useFirstCommit } from '../../logic/takeover';
import { useKit } from '../../parts/kit';
import { Address } from '../Address';
import { PathList } from '../files/PathList';
import { Groups } from '../Groups';

interface Props {
  project: Project;
  onClose: () => void;
}

type State = ReturnType<typeof useFirstCommit>;

/** One thing at a time: what to ignore, what to commit, and what comes next. */
export function FirstCommit({ project, onClose }: Props) {
  const { t } = useI18n();
  const { Button, Loading, Problem, Window } = useKit();
  const state = useFirstCommit(project);
  if (state.loading || state.error) {
    return (
      <Window title={t('takeover.first')} onClose={onClose} footer={<Button onClick={onClose}>{t('common.close')}</Button>}>
        {state.error ? <Problem error={state.error} onRetry={() => void state.reload()} /> : <Loading label={t('takeover.reading')} />}
      </Window>
    );
  }
  if (state.step === 'rules') return <Rules state={state} onClose={onClose} />;
  if (state.step === 'files') return <Files state={state} onClose={onClose} />;
  return <Done project={project} onClose={onClose} />;
}

function Rules({ state, onClose }: { state: State; onClose: () => void }) {
  const { t, number, size } = useI18n();
  const { Button, Window, names } = useKit();
  const count = state.chosen.length;
  return (
    <Window
      title={t('takeover.rules')}
      stays
      onClose={onClose}
      footer={
        <>
          <Button kind="quiet" disabled={state.busy !== null} onClick={state.skip}>
            {t('takeover.skip')}
          </Button>
          <Button kind="primary" disabled={!count} busy={state.busy === 'ignore'} onClick={() => void state.ignore()}>
            {t('takeover.ignore', { count })}
          </Button>
        </>
      }
    >
      <p>{t('takeover.rules_text')}</p>
      <fieldset className="ways">
        <legend className="ways__title">{t('takeover.rules')}</legend>
        {state.suggestions.map((one) => (
          <label key={one.reason + one.name} className={names.check}>
            <input type="checkbox" checked={state.isChosen(one)} onChange={() => state.toggle(one)} />
            <span className="ways__text">
              <strong className={names.mono}>{one.name}</strong>
              <span className={names.muted}>
                {t(`takeover.reason_${one.reason}`)} · {t('takeover.count', { count: one.files, number: number(one.files) })} ·{' '}
                {size(one.size)}
              </span>
            </span>
          </label>
        ))}
      </fieldset>
      <p className={names.muted}>{t('takeover.rules_later')}</p>
    </Window>
  );
}

function Files({ state, onClose }: { state: State; onClose: () => void }) {
  const { t, number, size } = useI18n();
  const { Button, Field, Window, names } = useKit();
  const { files, repositories } = state;
  const entries = useMemo(() => files.map((path) => ({ path })), [files]);
  const count = files.length;
  const later = <Button onClick={onClose}>{t(count ? 'takeover.later' : 'common.close')}</Button>;
  return (
    <Window
      title={t('takeover.first')}
      stays
      onClose={onClose}
      footer={
        <>
          {later}
          {count > 0 && (
            <Button
              kind="primary"
              disabled={!state.message.trim()}
              busy={state.busy === 'commit'}
              onClick={() => void state.commit()}
            >
              {t('takeover.commit', { count, number: number(count) })}
            </Button>
          )}
        </>
      }
    >
      <p>{t(count ? 'takeover.first_text' : 'takeover.empty')}</p>
      {count > 0 && (
        <PathList
          title={`${t('takeover.count', { count, number: number(count) })} · ${size(state.size)}`}
          label={t('files.paths')}
          files={entries}
          selected={null}
          countLabel="files.paths_inside"
        />
      )}
      {repositories.length > 0 && <Groups groups={[{ title: t('takeover.own'), items: repositories }]} />}
      {count > 0 && (
        <>
          <Field label={t('commit.message')}>
            <input
              data-focus
              className={names.input}
              value={state.message}
              onChange={(event) => state.setMessage(event.target.value)}
            />
          </Field>
          <p className={names.muted}>{t('takeover.pick')}</p>
        </>
      )}
    </Window>
  );
}

function Done({ project, onClose }: Props) {
  const { t } = useI18n();
  const { Button, Disclose, Window } = useKit();
  const storage = `${project.path}${project.path.includes('\\') ? '\\' : '/'}.git`;
  const steps: [string, ReactNode?][] = [
    [t('takeover.back_list')],
    [t('takeover.back_folder'), <Address key="folder" text={storage} label={t('takeover.back_copy')} />],
  ];
  return (
    <Window
      title={t('takeover.done')}
      stays
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t('common.close')}</Button>
          <Button
            kind="primary"
            icon={GitFork}
            onClick={() => {
              onClose();
              openTab(project, 'github');
            }}
          >
            {t('takeover.publish')}
          </Button>
        </>
      }
    >
      <p>{t('takeover.done_text')}</p>
      <Disclose summary={t('takeover.back')}>
        <ol className="takeover-back">
          {steps.map(([text, more]) => (
            <li key={text}>
              {text}
              {more}
            </li>
          ))}
        </ol>
        <p>{t('takeover.back_lost')}</p>
      </Disclose>
    </Window>
  );
}
