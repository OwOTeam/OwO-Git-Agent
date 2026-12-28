import { Check, Info, GitMerge, GitPullRequestArrow, TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Project } from '../../api/types';
import { LaterPush } from '../../features/rehearsal/LaterPush';
import { useI18n } from '../../i18n';
import { MovedSubmodules } from '../../features/rehearsal/SubmoduleFacts';
import { MergeFiles } from '../../features/tools/MergeFiles';
import { WriteWithAi } from '../../features/WriteWithAi';
import { stopText, useIntegration } from '../../logic/integration';
import { Btn, Disclose, Icon, Loading, Problem, Statement } from '../kit';

interface Props {
  project: Project;
  source: string;
  onDone: () => Promise<void>;
}

/** What a merge and a rebase would do, before either of them runs. */
export function Plan({ project, source, onDone }: Props) {
  const { t } = useI18n();
  const plan = useIntegration(project, source, onDone);
  const { preview, data, target, blocked, busy } = plan;
  if (preview.error) return <Problem error={preview.error} onRetry={preview.reload} />;
  if (!data) return <Loading label={t('integrate.rehearsing')} />;
  const recommended = data.advice.strategy;
  const calm = recommended === 'nothing';
  return (
    <section className="stack" aria-label={t('integrate.title', { source, target })}>
      <h3>{t('integrate.title', { source, target })}</h3>
      <Statement from="calc">
        <p>{plan.reason}</p>
        <p className="small">{t('integrate.numbers', { source, target, ahead: data.ahead, behind: data.behind })}</p>
      </Statement>
      {data.dirty && !calm && (
        <div className="note">
          <Icon of={TriangleAlert} />
          <div>
            <p>{t('integrate.dirty')}</p>
            <label className="pick">
              <input
                type="checkbox"
                checked={plan.autostash}
                onChange={(event) => plan.setAutostash(event.target.checked)}
              />
              {t('integrate.autostash')}
            </label>
          </div>
        </div>
      )}
      <MergeFiles key={data.seen} project={project} data={data} />
      {recommended === 'fast_forward' && <p className="muted">{t('integrate.no_commit')}</p>}
      {recommended === 'fast_forward' && (
        <div className="row">
          <Btn
            kind="primary"
            disabled={blocked}
            busy={busy === 'fast_forward'}
            onClick={() => plan.start('fast_forward')}
          >
            {t('integrate.into', { source })}
          </Btn>
        </div>
      )}
      {plan.diverged && (
        <>
          <div className="pair">
            <Way
              source={source}
              conflicts={data.merge_conflicts.length > 0}
              name="merge"
              best={recommended === 'merge'}
              disabled={blocked}
              busy={busy === 'merge'}
              onStart={() => plan.start('merge')}
            >
              <Outcome files={data.merge_conflicts} />
              <Point>{t('integrate.merge_what', { source, target })}</Point>
              <Stopped lines={plan.later.merge} />
            </Way>
            <Way
              source={source}
              conflicts={!!data.rebase_stop}
              name="rebase"
              best={recommended === 'rebase'}
              disabled={blocked}
              busy={busy === 'rebase'}
              onStart={() => plan.start('rebase')}
            >
              {data.rebase_unknown ? (
                <Point>{t('integrate.rebase_unknown')}</Point>
              ) : (
                <Outcome files={data.rebase_stop?.files ?? []} stop={stopText(data, t)} />
              )}
              <Point>{t('integrate.rebase_what', { source, target, count: data.rebase_steps })}</Point>
              {data.published > 0 && (
                <li className="bad">
                  <Icon of={TriangleAlert} />
                  <span>{t('integrate.published', { count: data.published })}</span>
                </li>
              )}
              <Stopped lines={plan.later.rebase} />
            </Way>
          </div>
          {plan.explanation && (
            <Statement from="inf">
              <p className="prose">{plan.explanation}</p>
            </Statement>
          )}
          {(plan.explaining || !plan.explanation) && (
            <div className="row">
              <WriteWithAi
                label={t('integrate.explain')}
                stopLabel={t('assistant.stop')}
                kind="quiet"
                writing={plan.explaining}
                onStart={plan.explain}
                onStop={plan.stopExplaining}
              />
            </div>
          )}
          {data.changed_on_both.length > 0 && (
            <Disclose summary={t('integrate.both', { count: data.changed_on_both.length })}>
              <p className="small muted">{t('integrate.both_hint')}</p>
              <ul className="bullets mono">
                {data.changed_on_both.map((path) => (
                  <li key={path}>{path}</li>
                ))}
              </ul>
            </Disclose>
          )}
        </>
      )}
      <LaterPush later={plan.later} />
      <MovedSubmodules steps={data.submodules} />
      {data.incoming.length > 0 && (
        <Disclose summary={t('integrate.incoming', { count: data.behind, source })}>
          <ul className="bullets">
            {data.incoming.map((commit) => (
              <li key={commit.id}>
                {commit.subject} <span className="small muted">({commit.author})</span>
              </li>
            ))}
          </ul>
        </Disclose>
      )}
      {!calm && <p className="small muted">{t('integrate.safe')}</p>}
    </section>
  );
}

interface WayProps {
  conflicts: boolean;
  source: string;
  name: 'merge' | 'rebase';
  best: boolean;
  disabled: boolean;
  busy: boolean;
  onStart: () => void;
  children: ReactNode;
}

function Way({ conflicts, source, name, best, disabled, busy, onStart, children }: WayProps) {
  const { t } = useI18n();
  return (
    <section className="card way" aria-label={t(`strategy.${name}`)}>
      <h3>
        <Icon of={name === 'merge' ? GitMerge : GitPullRequestArrow} />
        {t(`strategy.${name}`)}
        {best && (
          <span className="tag">
            <Icon of={Check} />
            {t('integrate.recommended')}
          </span>
        )}
      </h3>
      <ul className="outcome">{children}</ul>
      <Btn kind={best ? 'primary' : undefined} disabled={disabled} busy={busy} onClick={onStart}>
        {t(conflicts ? `integrate.${name}_resolve` : name === 'merge' ? 'integrate.into' : 'integrate.onto', { source })}
      </Btn>
    </section>
  );
}

function Point({ children }: { children: ReactNode }) {
  return (
    <li>
      <Icon of={Info} />
      <span>{children}</span>
    </li>
  );
}

/** What GitHub will say to the push afterwards. */
function Stopped({ lines }: { lines: string[] }) {
  return lines.map((line) => (
    <li key={line} className="bad">
      <Icon of={TriangleAlert} />
      <span>{line}</span>
    </li>
  ));
}

function Outcome({ files, stop }: { files: string[]; stop?: string | null }) {
  const { t } = useI18n();
  if (!files.length) {
    return (
      <li className="ok">
        <Icon of={Check} />
        <span>{t('integrate.no_conflicts')}</span>
      </li>
    );
  }
  return (
    <li className="bad">
      <Icon of={TriangleAlert} />
      <div>
        <p>{stop ?? t('integrate.conflicts', { count: files.length })}</p>
        <ul className="bullets mono">
          {files.slice(0, 6).map((path) => (
            <li key={path}>{path}</li>
          ))}
          {files.length > 6 && <li>…</li>}
        </ul>
      </div>
    </li>
  );
}
