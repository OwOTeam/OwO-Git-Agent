import { EyeOff, FileMinus, KeyRound, ListTree, ShieldCheck, TriangleAlert } from 'lucide-react';
import { useMemo } from 'react';
import type { Before, Finding, Screening } from '../../api/secrets';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useFindings } from '../../logic/secrets';
import { useKit } from '../../parts/kit';
import { PathList } from '../files/PathList';
import './secrets.css';

interface Props {
  project: Project;
  before: Before;
  first: Screening;
  answer: (accepted: string[] | null) => void;
}

/** Shows what looks like a secret, before it is committed or pushed. */
export function Secrets({ project, before, first, answer }: Props) {
  const { t, number } = useI18n();
  const { Button, Empty, Note, Window, names } = useKit();
  const state = useFindings(project, before, first, answer);
  const { found, files, push } = state;
  const unread = useMemo(() => [...new Set(found.unread)].map((path) => ({ path })), [found.unread]);
  const action = t(push ? 'secrets.push' : 'secrets.commit');
  return (
    <Window
      title={state.clean ? action : t(push ? 'secrets.title_push' : 'secrets.title_commit')}
      wide
      stays
      onClose={state.cancel}
      footer={
        <>
          {!state.clean && (
            <label className={`${names.check} secrets__seen`}>
              <input type="checkbox" checked={state.seen} onChange={(event) => state.setSeen(event.target.checked)} />
              <span>{t(push ? 'secrets.seen_push' : 'secrets.seen_commit')}</span>
            </label>
          )}
          <Button onClick={state.cancel}>{t('common.cancel')}</Button>
          <Button kind="primary" disabled={!state.seen || Boolean(state.busy)} onClick={state.goOn}>
            {action}
          </Button>
        </>
      }
    >
      <div className="secrets">
        {!state.clean && <p className="secrets__why">{t(push ? 'secrets.why_push' : 'secrets.why_commit')}</p>}
        {found.failed && <Note>{t('secrets.failed')}</Note>}
        {state.clean && (
          <div className="secrets__clean">
            <Empty icon={ShieldCheck} title={t('secrets.clean')} />
          </div>
        )}
        {files.map(({ path, findings }) => (
          <section key={path} className="secrets__file">
            <header>
              <h3 className={names.mono}>{path}</h3>
              {state.leaveOut && (
                <Button icon={FileMinus} busy={state.busy === path} onClick={() => void state.leaveOut!(path)}>
                  {t('secrets.leave_out')}
                </Button>
              )}
              {state.ignore && (
                <Button icon={EyeOff} kind="quiet" onClick={() => void state.ignore!(path)}>
                  {t('secrets.ignore')}
                </Button>
              )}
            </header>
            <ul>
              {findings.map((finding) => (
                <Row
                  key={`${finding.id}:${finding.commit}:${finding.line}`}
                  finding={finding}
                  busy={state.busy === finding.id}
                  onNotSecret={() => void state.notSecret(finding)}
                />
              ))}
            </ul>
          </section>
        ))}
        {found.more > 0 && <p className={names.muted}>{t('secrets.more', { number: number(found.more), count: found.more })}</p>}
        {found.unread.length > 0 && (
          <section className="secrets__file">
            <PathList title={t('secrets.unread')} label={t('leaks.unchecked_files')} files={unread} selected={null} countLabel="files.paths_inside" />
          </section>
        )}
        {state.tidy && files.length > 0 && (
          <Button icon={ListTree} onClick={state.tidy}>
            {t('secrets.tidy')}
          </Button>
        )}
        <p className={names.muted}>{t('secrets.limits')}</p>
      </div>
    </Window>
  );
}

function Row({ finding, busy, onNotSecret }: { finding: Finding; busy: boolean; onNotSecret: () => void }) {
  const { t, number } = useI18n();
  const { Button, Tag, names } = useKit();
  const { kind, service, level, line, commit, hint } = finding;
  return (
    <li>
      <Tag tone={level === 'stop' ? 'problem' : 'warning'} icon={level === 'stop' ? KeyRound : TriangleAlert}>
        {t(kind === 'file' ? 'secrets.level_file' : `secrets.level_${level}`)}
      </Tag>
      <span className="secrets__what">
        <strong>{service ? t('secrets.kind_service', { service }) : t(`secrets.kind_${kind}`)}</strong>
        <span className={names.muted}>
          {line !== null && <span>{t('secrets.line', { number: number(line) })}</span>}
          {commit && <span className={`${names.mono} no-break`}>{commit.slice(0, 8)}</span>}
          {hint && <span className={names.mono}>{hint}</span>}
        </span>
      </span>
      <Button kind="quiet" busy={busy} onClick={onNotSecret}>
        {t('secrets.not_secret')}
      </Button>
    </li>
  );
}
