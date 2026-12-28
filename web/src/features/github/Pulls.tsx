import { Check, CircleX, GitMerge, GitPullRequest, GitPullRequestDraft, Plus, RotateCcw } from 'lucide-react';
import { WritingField } from '../WritingField';
import type { MergeMethod, Pull, PullDetail } from '../../api/types';
import { useI18n } from '../../i18n';
import type { HubProps } from '../../logic/hosting';
import { usePull, usePulls, type PullsState } from '../../logic/pulls';
import { useKit } from '../../parts/kit';
import { GitHubLink, OutLink } from '../../parts/OutLink';
import { Obstacles } from '../rehearsal/Obstacles';
import type { SectionProps } from './GitHubView';
import { ListHead, PagedList, ReviewTag, StateTag, Talk } from './parts';

export function Pulls({ head, ...hub }: SectionProps) {
  const { t, ago } = useI18n();
  const { Button, Empty, Panes, Row, names, useShowRight } = useKit();
  const showRight = useShowRight();
  const state = usePulls(hub);
  const { list, current } = state;
  return (
    <Panes
      head={head}
      rightKey={state.writing ? '+' : String(current)}
      rightLabel={state.writing ? t('pull.new') : `#${current}`}
      left={
        <>
          <ListHead
            state={state.state}
            onState={state.setState}
            total={state.total}
            action={
              <Button
                icon={Plus}
                disabledReason={state.newReason}
                onClick={() => {
                  state.setWriting(true);
                  showRight();
                }}
              >
                {t('pull.new')}
              </Button>
            }
          />
          <PagedList list={list} label={t('hub.pulls')} empty={<p className={names.muted}>{t(`pull.none_${state.state}`)}</p>}>
            {list.all.map((pull) => (
              <Row
                key={pull.number}
                current={!state.writing && pull.number === current}
                title={pull.title}
                marks={
                  <>
                    {pull.state === 'open' && !pull.draft ? null : <PullState pull={pull} />}
                    {pull.checks && pull.state === 'open' && <StateTag state={pull.checks} />}
                  </>
                }
                note={`#${pull.number} · ${pull.head} → ${pull.base} · ${ago(pull.created_at)}`}
                onOpen={() => {
                  state.choose(pull.number);
                  showRight();
                }}
              />
            ))}
          </PagedList>
        </>
      }
      right={
        state.writing ? (
          <NewPull hub={hub} state={state} />
        ) : current !== null ? (
          <PullView key={current} hub={hub} number={current} onChanged={list.reload} />
        ) : (
          <Empty icon={GitPullRequest} title={t(`pull.none_${state.state}`)} />
        )
      }
    />
  );
}

function NewPull({ hub, state }: { hub: HubProps; state: PullsState }) {
  const { t } = useI18n();
  const { Button, Field, Note, names } = useKit();
  const { draft, change } = state;
  return (
    <form
      className={names.stack}
      onSubmit={(event) => {
        event.preventDefault();
        void state.create();
      }}
    >
      <h2>{t('pull.new')}</h2>
      <Field label={t('pull.base')} hint={t('pull.from', { branch: state.head ?? '–' })}>
        <input className={names.input} value={draft.base} spellCheck={false} onChange={(event) => change({ base: event.target.value })} />
      </Field>
      {state.same && <Note>{t('pull.same_branch', { branch: draft.base })}</Note>}
      <Field label={t('hub.title')}>
        <input className={names.input} value={draft.title} onChange={(event) => change({ title: event.target.value })} />
      </Field>
      <Field label={t('hub.text')} hint={t('hub.markdown')}>
        <WritingField className={names.input} rows={8} value={draft.body} onChange={(event) => change({ body: event.target.value })} />
      </Field>
      <label className={names.check}>
        <input type="checkbox" checked={draft.draft} onChange={(event) => change({ draft: event.target.checked })} />
        {t('pull.as_draft')}
      </label>
      {draft.draft && hub.repository.private && <p className={names.muted}>{t('pull.draft_paid')}</p>}
      <div className={names.row}>
        <Button type="submit" kind="primary" busy={state.busy} disabledReason={state.createReason}>
          {t('pull.create')}
        </Button>
        <Button onClick={() => state.setWriting(false)}>{t('common.cancel')}</Button>
      </div>
    </form>
  );
}

function PullState({ pull }: { pull: Pull }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  const kind = pull.state === 'open' && pull.draft ? 'draft' : pull.state;
  const icon = { open: GitPullRequest, draft: GitPullRequestDraft, merged: GitMerge, closed: CircleX }[kind];
  return (
    <Tag icon={icon} tone={kind === 'open' ? 'active' : kind === 'closed' ? 'over' : 'plain'}>
      {t(`pull.state_${kind}`)}
    </Tag>
  );
}

function PullView({ hub, number, onChanged }: { hub: HubProps; number: number; onChanged: () => Promise<void> }) {
  const { t, dateTime } = useI18n();
  const { Button, Card, Loading, Problem, names } = useKit();
  const state = usePull(hub, number, onChanged);
  const { detail, busy } = state;
  const pull = detail.data;
  if (!pull) return detail.error ? <Problem error={detail.error} onRetry={detail.reload} /> : <Loading />;
  const { can_write } = hub.repository;
  return (
    <>
      <div className={names.stack}>
        <div className="hub-line">
          <h2 data-copyable>{pull.title}</h2>
          <PullState pull={pull} />
        </div>
        <p className={names.muted}>
          #{pull.number} · {pull.author} · {dateTime(pull.created_at)}
          <br />
          <span className={names.mono}>
            {pull.head} → {pull.base}
          </span>{' '}
          · {t('pull.size', { count: pull.files, added: pull.added, removed: pull.removed })}
        </p>
        <div className={names.row}>
          {pull.review && <ReviewTag review={pull.review} />}
          {pull.state === 'open' && pull.draft && can_write && (
            <Button icon={Check} busy={busy === 'ready'} onClick={() => void state.ready()}>
              {t('pull.ready')}
            </Button>
          )}
          {pull.state === 'open' && (
            <Button kind="quiet" icon={CircleX} busy={busy === 'state'} onClick={() => void state.setOpen(false)}>
              {t('pull.close')}
            </Button>
          )}
          {pull.state === 'closed' && (
            <Button icon={RotateCcw} busy={busy === 'state'} onClick={() => void state.setOpen(true)}>
              {t('pull.reopen')}
            </Button>
          )}
          <GitHubLink href={pull.url} label={t('hub.open_page')} />
        </div>
      </div>
      {pull.check_list.length > 0 && (
        <Card title={t('pull.checks')}>
          <ul className="steps">
            {pull.check_list.map((check, at) => (
              <li key={at}>
                {check.url ? (
                  <OutLink href={check.url}>{check.name}</OutLink>
                ) : (
                  <span>{check.name}</span>
                )}
                <StateTag state={check.state} />
              </li>
            ))}
          </ul>
        </Card>
      )}
      {pull.state === 'open' && can_write && <MergeCard hub={hub} state={state} pull={pull} />}
      <Talk body={pull.body} talk={pull.talk} earlier={pull.earlier} url={pull.url} comment={state.comment} />
    </>
  );
}

/** Says whether it can be merged and, if not, what is in the way. */
function MergeCard({ hub, state, pull }: { hub: HubProps; state: ReturnType<typeof usePull>; pull: PullDetail }) {
  const { t } = useI18n();
  const { Button, Card, Note, Views, names } = useKit();
  const possible = pull.merge === 'ready' || pull.merge === 'unstable';
  const methods = hub.repository.merge_methods;
  return (
    <Card title={t('pull.merge')}>
      <div className={names.stack}>
        {pull.merge === 'ready' ? <p>{t('pull.merge_ready')}</p> : <Note>{t(`pull.merge_${pull.merge}`)}</Note>}
        {pull.merge === 'blocked' && <InTheWay state={state} url={pull.url} />}
        {possible && (
          <>
            {methods.length > 1 && (
              <Views
                label={t('pull.method')}
                value={state.method}
                options={methods.map((id) => ({ id, label: t(`pull.method_${id}`) }))}
                onChange={(id) => state.setMethod(id as MergeMethod)}
              />
            )}
            <p className={names.muted}>{t(`pull.method_${state.method}_text`)}</p>
            {!pull.from_fork && (
              <label className={names.check}>
                <input type="checkbox" checked={state.deleteBranch} onChange={(event) => state.setDeleteBranch(event.target.checked)} />
                {t('pull.delete_branch', { branch: pull.head })}
              </label>
            )}
            <div className={names.row}>
              <Button kind="primary" icon={GitMerge} busy={state.busy === 'merge'} onClick={() => void state.merge(pull)}>
                {t('pull.merge')}
              </Button>
            </div>
          </>
        )}
      </div>
    </Card>
  );
}

/** Which rules of the target branch are not met. */
function InTheWay({ state, url }: { state: ReturnType<typeof usePull>; url: string }) {
  const { t } = useI18n();
  const { Loading, names } = useKit();
  const { data, loading, error } = state.rules;
  if (loading) return <Loading />;
  const there = <OutLink href={url}>{t('hub.open_page')}</OutLink>;
  if (error || !data?.obstacles.length) {
    return (
      <p className="hub-by">
        <span className={names.muted}>{t('rule_ahead.pull_unknown')}</span> {there}
      </p>
    );
  }
  return (
    <>
      <Obstacles
        obstacles={data.obstacles}
        title={(verdict) => t(`rule_ahead.pull_${verdict}`)}
        advice={(verdict) =>
          verdict === 'excepted' && (
            <p className="hub-by">
              <span>{t('rule_ahead.pull_anyway')}</span> {there}
            </p>
          )
        }
      />
      {data.told === 'part' && <p className={names.muted}>{t('rule_ahead.pull_part')}</p>}
    </>
  );
}
