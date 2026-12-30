import { GitMerge, GitPullRequestArrow, MessageCircleQuestion, ThumbsUp } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Preview, Project, Strategy } from '../../api/types';
import { LaterPush } from '../../features/rehearsal/LaterPush';
import { useI18n } from '../../i18n';
import { MovedSubmodules } from '../../features/rehearsal/SubmoduleFacts';
import { MergeFiles } from '../../features/tools/MergeFiles';
import { WriteWithAi } from '../../features/WriteWithAi';
import { stopText, useIntegration } from '../../logic/integration';
import { useKit } from '../../parts/kit';
import { Badge, Button, Claim, Dialog, Loading, Problem } from './ui';

interface Props {
  project: Project;
  source: string;
  onClose: () => void;
  onDone: () => Promise<void>;
}

/** Shows what a merge and a rebase would do before either of them runs. */
export function IntegrateDialog({ project, source, onClose, onDone }: Props) {
  const { t } = useI18n();
  const { Disclose } = useKit();
  const plan = useIntegration(project, source, onDone);
  const { preview, data, target, blocked, busy } = plan;
  const start = async (strategy: Strategy) => {
    if (await plan.start(strategy)) onClose();
  };
  return (
    <Dialog title={t('integrate.title', { source, target })} size="large" onClose={onClose}>
      {preview.error && <Problem error={preview.error} onRetry={preview.reload} />}
      {preview.loading && <Loading label={t('integrate.rehearsing')} />}
      {data && (
        <>
          <p className="lead">{t('integrate.numbers', { source, target, ahead: data.ahead, behind: data.behind })}</p>
          {data.dirty && data.advice.strategy !== 'nothing' && (
            <div className="callout callout--warning">
              <p>{t('integrate.dirty')}</p>
              <label className="check">
                <input
                  type="checkbox"
                  checked={plan.autostash}
                  onChange={(event) => plan.setAutostash(event.target.checked)}
                />
                {t('integrate.autostash')}
              </label>
            </div>
          )}
          <MergeFiles key={data.seen} project={project} data={data} />
          {!plan.diverged && (
            <div className="callout">
              <p>{plan.reason}</p>
              {data.advice.strategy === 'fast_forward' && <p>{t('integrate.no_commit')}</p>}
              {data.advice.strategy === 'fast_forward' && (
                <Button
                  tone="primary"
                  disabled={blocked}
                  busy={busy === 'fast_forward'}
                  onClick={() => start('fast_forward')}
                >
                  {t('integrate.into', { source })}
                </Button>
              )}
            </div>
          )}
          {plan.diverged && (
            <>
              <div className="options">
                <Option
                  name="merge"
                  data={data}
                  reason={plan.reason}
                  icon={<GitMerge size={20} aria-hidden />}
                  disabled={blocked}
                  busy={busy === 'merge'}
                  onStart={() => start('merge')}
                >
                  <Outcome files={data.merge_conflicts} />
                  <li>{t('integrate.merge_what', { source, target })}</li>
                  <Stopped lines={plan.later.merge} />
                </Option>
                <Option
                  name="rebase"
                  data={data}
                  reason={plan.reason}
                  icon={<GitPullRequestArrow size={20} aria-hidden />}
                  disabled={blocked}
                  busy={busy === 'rebase'}
                  onStart={() => start('rebase')}
                >
                  {data.rebase_unknown ? (
                    <li>{t('integrate.rebase_unknown')}</li>
                  ) : (
                    <Outcome files={data.rebase_stop?.files ?? []} stop={stopText(data, t)} />
                  )}
                  <li>{t('integrate.rebase_what', { source, target, count: data.rebase_steps })}</li>
                  {data.published > 0 && (
                    <li className="warning-text">{t('integrate.published', { count: data.published })}</li>
                  )}
                  <Stopped lines={plan.later.rebase} />
                </Option>
              </div>
              {data.changed_on_both.length > 0 && (
                <Disclose summary={t('integrate.both', { count: data.changed_on_both.length })}>
                  <p className="muted">{t('integrate.both_hint')}</p>
                  <ul className="bullets mono">
                    {data.changed_on_both.map((path) => (
                      <li key={path}>{path}</li>
                    ))}
                  </ul>
                </Disclose>
              )}
              <div className="explain">
                <WriteWithAi
                  label={t('integrate.explain')}
                  stopLabel={t('assistant.stop')}
                  icon={MessageCircleQuestion}
                  writing={plan.explaining}
                  onStart={plan.explain}
                  onStop={plan.stopExplaining}
                />
                {plan.explanation && (
                  <Claim>
                    <p className="prose">{plan.explanation}</p>
                  </Claim>
                )}
              </div>
            </>
          )}
          <LaterPush later={plan.later} />
          <MovedSubmodules steps={data.submodules} />
          {data.incoming.length > 0 && (
            <Disclose summary={t('integrate.incoming', { count: data.behind, source })}>
              <ul className="bullets">
                {data.incoming.map((commit) => (
                  <li key={commit.id}>
                    <span className="mono muted no-break">{commit.id.slice(0, 8)}</span> {commit.subject}{' '}
                    <span className="muted">({commit.author})</span>
                  </li>
                ))}
              </ul>
            </Disclose>
          )}
          <p className="hint">{t('integrate.safe')}</p>
        </>
      )}
    </Dialog>
  );
}

interface OptionProps {
  name: 'merge' | 'rebase';
  data: Preview;
  reason: string | undefined;
  icon: ReactNode;
  disabled?: boolean;
  busy: boolean;
  onStart: () => void;
  children: ReactNode;
}

function Option({ name, data, reason, icon, disabled, busy, onStart, children }: OptionProps) {
  const { t } = useI18n();
  const { source } = data;
  const conflicts = name === 'merge' ? data.merge_conflicts.length > 0 : !!data.rebase_stop;
  const recommended = data.advice.strategy === name;
  return (
    <section className={`option ${recommended ? 'option--recommended' : ''}`}>
      <h3>
        {icon} {t(`strategy.${name}`)}
        {recommended && (
          <Badge>
            <ThumbsUp size={12} aria-hidden /> {t('integrate.recommended')}
          </Badge>
        )}
      </h3>
      {recommended && <p className="option__reason">{reason}</p>}
      <ul className="bullets">{children}</ul>
      <Button tone={recommended ? 'primary' : 'plain'} disabled={disabled} busy={busy} onClick={onStart}>
        {t(conflicts ? `integrate.${name}_resolve` : name === 'merge' ? 'integrate.into' : 'integrate.onto', { source })}
      </Button>
    </section>
  );
}

/** What GitHub will say to the push afterwards. */
function Stopped({ lines }: { lines: string[] }) {
  return lines.map((line) => (
    <li key={line} className="warning-text">
      {line}
    </li>
  ));
}

function Outcome({ files, stop }: { files: string[]; stop?: string | null }) {
  const { t } = useI18n();
  if (!files.length) return <li className="success-text">{t('integrate.no_conflicts')}</li>;
  return (
    <li className="warning-text">
      {stop ?? t('integrate.conflicts', { count: files.length })}
      <ul className="mono">
        {files.slice(0, 6).map((path) => (
          <li key={path}>{path}</li>
        ))}
        {files.length > 6 && <li>…</li>}
      </ul>
    </li>
  );
}
