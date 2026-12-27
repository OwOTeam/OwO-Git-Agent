import { RefreshCw, ShieldCheck } from 'lucide-react';
import { useMemo, useState } from 'react';
import type { Leak, LeaksView } from '../../api/leaks';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { inGroups, type LeakGroup } from '../../lib/leaks';
import { useLeaks } from '../../logic/leaks';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import { PathList } from '../files/PathList';
import { GitHubGuard } from './GitHubGuard';
import { LeakItem } from './LeakItem';
import './leaks.css';

/** Before somebody asks for more. */
const FIRST = 10;
const STEPS = ['replace', 'used', 'settings'] as const;

/** Secrets in all that was ever committed, and what to do about them. */
export function Leaks({ project }: { project: Project }) {
  const { t, ago, number } = useI18n();
  const { Button, Disclose, Empty, Loading, Problem, names } = useKit();
  const { view, running, busy, answer, again } = useLeaks(project);
  const { data } = view;
  const unread = useMemo(() => (data?.unread ?? []).map((path) => ({ path })), [data?.unread]);
  if (!data) return view.error ? <Problem error={view.error} onRetry={view.reload} /> : <Loading />;
  const groups = inGroups(data.leaks);
  const complete = !running && !data.progress && !data.failure;
  return (
    <div className="leaks">
      <State view={data} running={running} />
      {complete && !groups.length && (
        <div className="leaks__clean">
          <Empty icon={ShieldCheck} title={t('leaks.none')}>
            {!data.shallow && <p className={names.muted}>{t('leaks.none_text')}</p>}
          </Empty>
        </div>
      )}
      {groups.map(({ group, leaks }) => {
        const list = <Group project={project} leaks={leaks} busy={busy} onAnswer={answer} />;
        const title = t(`leaks.${group}_title`, { count: leaks.length });
        if (group === 'done') return <Disclose key={group} summary={title}>{list}</Disclose>;
        return (
          <section key={group} className="leaks__group">
            <h3>{title}</h3>
            <About group={group} />
            {list}
          </section>
        );
      })}
      {data.more > 0 && <p className={names.muted}>{t('secrets.more', { number: number(data.more), count: data.more })}</p>}
      {data.unread.length > 0 && (
        <Disclose summary={t('leaks.unread', { count: data.unread.length })}>
          <PathList title={t('files.paths')} label={t('leaks.unchecked_files')} files={unread} selected={null} countLabel="files.paths_inside" />
        </Disclose>
      )}
      <GitHubGuard project={project} />
      <Disclose summary={t('leaks.why_title')}>
        <p>{t('leaks.why_text')}</p>
      </Disclose>
      <Disclose summary={t('leaks.limits_title')}>
        <p>{t('leaks.limits_text')}</p>
      </Disclose>
      <div className="leaks__end">
        <span className={names.muted}>
          {[
            data.looked_at && t('leaks.looked', { ago: ago(data.looked_at) }),
            t(data.fetched_at ? 'leaks.fetched' : 'leaks.never_fetched', { ago: data.fetched_at ? ago(data.fetched_at) : '' }),
          ]
            .filter(Boolean)
            .join(' · ')}
        </span>
        <Button icon={RefreshCw} kind="quiet" busy={busy === 'check' || running} onClick={() => void again()}>
          {t('leaks.again')}
        </Button>
      </div>
    </div>
  );
}

/** Whether all of it was looked at. What was not, is never called clean. */
function State({ view, running }: { view: LeaksView; running: boolean }) {
  const { t, number } = useI18n();
  const { Loading, Note } = useKit();
  const { progress, failure, shallow } = view;
  return (
    <>
      {running && (
        <Loading
          label={
            progress?.total
              ? t('leaks.searching', { done: number(progress.done), total: number(progress.total) })
              : t('leaks.waiting')
          }
        />
      )}
      {!running && failure && <Note>{t('leaks.unfinished', { reason: t(`error.${failure}`) })}</Note>}
      {!running && !failure && progress && <Note>{t('leaks.unfinished_plain')}</Note>}
      {shallow && <Note>{t('leaks.shallow')}</Note>}
    </>
  );
}

function About({ group }: { group: LeakGroup }) {
  const { t } = useI18n();
  if (group !== 'urgent') return <p>{t(`leaks.${group}_text`)}</p>;
  return (
    <>
      <p>{t('leaks.urgent_text')}</p>
      <ol>
        {STEPS.map((step) => (
          <li key={step}>{t(`leaks.step_${step}`)}</li>
        ))}
      </ol>
    </>
  );
}

interface GroupProps {
  project: Project;
  leaks: Leak[];
  busy: string | null;
  onAnswer: ReturnType<typeof useLeaks>['answer'];
}

function Group({ project, leaks, busy, onAnswer }: GroupProps) {
  const { t } = useI18n();
  const { Button } = useKit();
  const [all, setAll] = useState(false);
  const shown = all ? leaks : leaks.slice(0, FIRST);
  return (
    <>
      <Gliding className="leaks__list">
        {shown.map((leak) => (
          <LeakItem
            key={leak.id}
            project={project}
            leak={leak}
            busy={busy === leak.id}
            onAnswer={(given) => void onAnswer(leak, given)}
          />
        ))}
      </Gliding>
      {shown.length < leaks.length && (
        <Button onClick={() => setAll(true)}>
          {t('leaks.show_all', { count: leaks.length })}
        </Button>
      )}
    </>
  );
}
