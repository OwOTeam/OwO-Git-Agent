import { CircleCheck, CircleDot, CircleSlash, Hammer, MessageSquare, Plus, RotateCcw } from 'lucide-react';
import { WritingField } from '../WritingField';
import type { Issue } from '../../api/types';
import { useI18n } from '../../i18n';
import { useWork } from '../../logic/handover';
import type { HubProps } from '../../logic/hosting';
import { useIssue, useIssues, type IssuesState } from '../../logic/issues';
import { useKit } from '../../parts/kit';
import { GitHubLink } from '../../parts/OutLink';
import type { SectionProps } from './GitHubView';
import { ListHead, PagedList, Talk } from './parts';

export function Issues({ head, ...hub }: SectionProps) {
  const { t, ago } = useI18n();
  const { Button, Empty, Page, Panes, Row, Tag, names, useShowRight } = useKit();
  const showRight = useShowRight();
  const state = useIssues(hub);
  const { list, current } = state;
  if (!hub.repository.has_issues) {
    return (
      <Page label={t('hub.issues')}>
        <div className="hub-home">
          <div className="hub-home__head">{head}</div>
          <Empty icon={CircleSlash} title={t('issue.off')} />
        </div>
      </Page>
    );
  }
  return (
    <Panes
      head={head}
      rightKey={state.writing ? '+' : String(current)}
      rightLabel={state.writing ? t('issue.new') : `#${current}`}
      left={
        <>
          <ListHead
            state={state.state}
            onState={state.setState}
            total={state.total}
            action={
              <Button
                icon={Plus}
                onClick={() => {
                  state.setWriting(true);
                  showRight();
                }}
              >
                {t('issue.new')}
              </Button>
            }
          />
          <PagedList list={list} label={t('hub.issues')} empty={<p className={names.muted}>{t(`issue.none_${state.state}`)}</p>}>
            {list.all.map((issue) => (
              <Row
                key={issue.number}
                current={!state.writing && issue.number === current}
                title={issue.title}
                marks={issue.labels.slice(0, 2).map((label) => <Tag key={label}>{label}</Tag>)}
                note={`#${issue.number} · ${issue.author} · ${ago(issue.created_at)}${
                  issue.comments ? ` · ${t('hub.comments', { count: issue.comments })}` : ''
                }`}
                onOpen={() => {
                  state.choose(issue.number);
                  showRight();
                }}
              />
            ))}
          </PagedList>
        </>
      }
      right={
        state.writing ? (
          <NewIssue state={state} />
        ) : current !== null ? (
          <IssueView key={current} hub={hub} number={current} onChanged={list.reload} />
        ) : (
          <Empty icon={CircleDot} title={t(`issue.none_${state.state}`)} />
        )
      }
    />
  );
}

function NewIssue({ state }: { state: IssuesState }) {
  const { t } = useI18n();
  const { Button, Field, names } = useKit();
  const { draft, change } = state;
  return (
    <form
      className={names.stack}
      onSubmit={(event) => {
        event.preventDefault();
        void state.create();
      }}
    >
      <h2>{t('issue.new')}</h2>
      <Field label={t('hub.title')}>
        <input className={names.input} value={draft.title} onChange={(event) => change({ title: event.target.value })} />
      </Field>
      <Field label={t('hub.text')} hint={t('hub.markdown')}>
        <WritingField className={names.input} rows={10} value={draft.body} onChange={(event) => change({ body: event.target.value })} />
      </Field>
      <div className={names.row}>
        <Button type="submit" kind="primary" busy={state.busy} disabled={!draft.title.trim()}>
          {t('issue.create')}
        </Button>
        <Button onClick={() => state.setWriting(false)}>{t('common.cancel')}</Button>
      </div>
    </form>
  );
}

function IssueState({ state }: { state: Issue['state'] }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  const icon = { open: CircleDot, completed: CircleCheck, not_planned: CircleSlash }[state];
  return (
    <Tag icon={icon} tone={state === 'open' ? 'active' : state === 'not_planned' ? 'over' : 'plain'}>
      {t(`issue.state_${state}`)}
    </Tag>
  );
}

function IssueView({ hub, number, onChanged }: { hub: HubProps; number: number; onChanged: () => Promise<void> }) {
  const { t, dateTime } = useI18n();
  const { Button, Loading, Problem, Tag, names } = useKit();
  const state = useIssue(hub, number, onChanged);
  const { detail, busy } = state;
  const work = useWork(hub.project);
  const issue = detail.data;
  if (!issue) return detail.error ? <Problem error={detail.error} onRetry={detail.reload} /> : <Loading />;
  return (
    <>
      <div className={names.stack}>
        <div className="hub-line">
          <h2 data-copyable>{issue.title}</h2>
          <IssueState state={issue.state} />
        </div>
        <p className={names.muted}>
          #{issue.number} · {issue.author} · {dateTime(issue.created_at)}
        </p>
        {issue.labels.length > 0 && (
          <div className={names.row}>
            {issue.labels.map((label) => (
              <Tag key={label}>{label}</Tag>
            ))}
          </div>
        )}
        <div className={names.row}>
          {issue.state === 'open' ? (
            <>
              <Button icon={Hammer} onClick={() => work.issue(issue)}>
                {t('work.start')}
              </Button>
              <Button icon={CircleCheck} busy={busy === 'complete'} onClick={() => void state.change('complete')}>
                {t('issue.complete')}
              </Button>
              <Button kind="quiet" icon={CircleSlash} busy={busy === 'dismiss'} onClick={() => void state.change('dismiss')}>
                {t('issue.dismiss')}
              </Button>
            </>
          ) : (
            <Button icon={RotateCcw} busy={busy === 'reopen'} onClick={() => void state.change('reopen')}>
              {t('issue.reopen')}
            </Button>
          )}
          <GitHubLink href={issue.url} label={t('hub.open_page')} />
        </div>
      </div>
      <Talk body={issue.body} talk={issue.talk} earlier={issue.earlier} url={issue.url} comment={state.comment} />
      {issue.comments === 0 && (
        <p className={names.muted}>
          <MessageSquare size={14} aria-hidden /> {t('hub.no_comments')}
        </p>
      )}
    </>
  );
}
