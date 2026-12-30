import { CloudAlert, CloudCheck, CloudDownload, CloudOff, CloudUpload, GitCompare, RefreshCw } from 'lucide-react';
import { useState } from 'react';
import { ApiError } from '../api/client';
import type { ServerTag, Tag } from '../api/types';
import { useI18n } from '../i18n';
import { TAG_STATES, type TagRow, type TagState } from '../lib/tagSync';
import type { Tags } from '../logic/tags';
import { useTools } from '../logic/tools';
import { useKit } from '../parts/kit';
import { Labels } from '../parts/Labels';
import { SignatureMark } from './SignatureMark';
import { WindowTransfer } from './transfer/TransferCard';
import './tagSync.css';

const LOOKS = {
  same: { tone: 'plain', icon: CloudCheck },
  here: { tone: 'warning', icon: CloudUpload },
  there: { tone: 'warning', icon: CloudDownload },
  different: { tone: 'problem', icon: CloudAlert },
  unknown: { tone: 'over', icon: CloudOff },
} as const satisfies Record<TagState, unknown>;

/** Where a tag is. Nothing while the server is being asked, and without one. */
export function TagStateLabel({ state }: { state: TagState | null }) {
  const { t } = useI18n();
  const { Tag: Label } = useKit();
  if (!state) return null;
  return (
    <Label tone={LOOKS[state].tone} icon={LOOKS[state].icon}>
      {t(`tag.state_${state}`)}
    </Label>
  );
}

/** Above the list: how both sides compare. A number shows only those tags. */
export function TagSummary({ state }: { state: Tags }) {
  const { t, ago, explain } = useI18n();
  const { Button, IconButton, Loading, Note, Problem, names } = useKit();
  const { server, remotes, counts, only, rows, busy } = state;
  const [open, setOpen] = useState(false);
  if (!server.data) {
    if (server.error) return <Problem error={server.error} onRetry={state.check} />;
    if (remotes.error) return <Problem error={remotes.error} onRetry={remotes.reload} />;
    return (
      <div className="tag-sum__wait">
        <Loading label={t('tag.asking')} />
      </div>
    );
  }
  const { remote, checked_at, problem } = server.data;
  if (remote === null && !remotes.data?.length) return null;
  const present = TAG_STATES.filter((one) => one !== 'unknown' && counts[one] > 0);
  const alike = present.length === 1 && present[0] === 'same';
  return (
    <div className="tag-sum" role="group" aria-label={t('tag.sync_state')}>
      <Other state={state} />
      {remote === null ? null : problem ? (
        <Note>
          <span className="tag-sum__problem">
            <strong>{t('tag.unanswered')}</strong>
            <span>{explain(new ApiError(problem.code, problem.detail))}</span>
            <span>{checked_at ? t('tag.answer_of', { ago: ago(checked_at) }) : t('tag.never_answered')}</span>
            <span>
              <Button icon={RefreshCw} busy={busy === 'check'} onClick={state.check}>
                {t('common.try_again')}
              </Button>
            </span>
          </span>
        </Note>
      ) : (
        <span className="tag-sum__when">
          <span className={names.muted}>{t('tag.checked', { ago: ago(checked_at!) })}</span>
          <IconButton icon={RefreshCw} label={t('tag.check')} busy={busy === 'check'} onClick={state.check} />
        </span>
      )}
      {alike && <p className="tag-sum__parts">{t('tag.all_same', { count: counts.same })}</p>}
      {present.length > 0 && !alike && (
        <p className="tag-sum__parts">
          {present.map((one) => (
            <button key={one} type="button" aria-pressed={only === one} onClick={() => state.show(only === one ? null : one)}>
              {t(`tag.count_${one}`, { count: counts[one] })}
            </button>
          ))}
          {only && (
            <button type="button" onClick={() => state.show(null)}>
              {t('tag.show_all', { count: rows.length })}
            </button>
          )}
        </p>
      )}
      {counts.here + counts.there > 0 && !problem && (
        <span>
          <Button icon={RefreshCw} busy={busy === 'sync'} disabledReason={state.fetchReason} onClick={() => setOpen(true)}>
            {t('tag.sync')}
          </Button>
        </span>
      )}
      {open && <SyncWindow state={state} onClose={() => setOpen(false)} />}
    </div>
  );
}

/** Which remote this is about. With several, another one can be chosen. */
function Other({ state }: { state: Tags }) {
  const { t } = useI18n();
  const { names } = useKit();
  const all = state.remotes.data ?? [];
  const remote = state.server.data?.remote ?? '';
  if (all.length < 2) return remote && <p className={`tag-sum__with ${names.muted}`}>{t('tag.compared_with', { remote })}</p>;
  return (
    <label className="tag-sum__with">
      {t(remote ? 'tag.compare_with' : 'tag.compare_choose')}
      <select className={names.input} value={remote} onChange={(event) => state.compareWith(event.target.value)}>
        {!remote && <option value="">{t('tag.compare_none')}</option>}
        {all.map(({ name }) => (
          <option key={name}>{name}</option>
        ))}
      </select>
    </label>
  );
}

/** What would be sent and what would come. Nothing is chosen before the user does it. */
function SyncWindow({ state, onClose }: { state: Tags; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Card, Window, names } = useKit();
  const [chosen, setChosen] = useState<ReadonlySet<string>>(new Set());
  const [here, there, different] = (['here', 'there', 'different'] as const).map((one) =>
    state.rows.filter((row) => row.state === one),
  ) as [TagRow[], TagRow[], TagRow[]];
  const pick = (rows: TagRow[], on: boolean) => {
    const next = new Set(chosen);
    for (const { name } of rows) if (on) next.add(name);
    else next.delete(name);
    setChosen(next);
  };
  const named = (rows: TagRow[]) => rows.map((row) => row.name).filter((name) => chosen.has(name));
  const [pushed, fetched] = [named(here), named(there)];
  const syncReason = !pushed.length && !fetched.length ? t('tag.pick_needed')
    : (fetched.length ? state.fetchReason : undefined) ?? (pushed.length ? state.pushReason : undefined);
  const list = (title: string, hint: string, rows: TagRow[]) =>
    rows.length > 0 && (
      <Card title={title}>
        <p className={names.muted}>{hint}</p>
        <div className="tag-pick" role="group" aria-label={title}>
          {rows.length > 1 && (
            <label className={names.check}>
              <input
                type="checkbox"
                checked={rows.every((row) => chosen.has(row.name))}
                onChange={(event) => pick(rows, event.target.checked)}
              />
              {t('tag.pick_all', { count: rows.length })}
            </label>
          )}
          {rows.map((row) => (
            <label key={row.name} className={names.check}>
              <input
                type="checkbox"
                aria-label={row.name}
                checked={chosen.has(row.name)}
                onChange={(event) => pick([row], event.target.checked)}
              />
              <span className="tag-pick__text">
                <span className="tag-pick__name">
                  <Labels labels={[{ kind: 'tag', name: row.name, current: false }]} />
                  {row.here && <SignatureMark checked={state.signatures.get(row.here.id)} />}
                </span>
                <span className={names.muted}>{subjectOf(row) ?? t('tag.not_here')}</span>
              </span>
            </label>
          ))}
        </div>
      </Card>
    );
  return (
    <Window
      title={t('tag.sync_title')}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t('common.cancel')}</Button>
          <Button
            kind="primary"
            busy={state.busy === 'sync'}
            disabledReason={syncReason}
            onClick={() => void state.sync({ fetched, pushed }).then((done) => done && onClose())}
          >
            {chosen.size ? t('tag.sync_chosen', { count: chosen.size }) : t('tag.sync_none')}
          </Button>
        </>
      }
    >
      <WindowTransfer project={state.project.id} kind="tag" busy={state.busy === 'sync'} />
      {list(t('tag.to_push'), t('tag.to_push_text'), here)}
      {list(t('tag.to_fetch'), t('tag.to_fetch_text'), there)}
      {different.length > 0 && (
        <Card title={t('tag.left_alone')}>
          <p className={names.muted}>{t('tag.left_alone_text')}</p>
          <Labels labels={different.map(({ name }) => ({ kind: 'tag', name, current: false }))} />
        </Card>
      )}
    </Window>
  );
}

const subjectOf = (row: TagRow) => (row.here ? row.here.subject : row.there!.subject);

/** Both sides have a tag of this name. Only the user can say which one is right. */
export function TagDifference({ state, row }: { state: Tags; row: TagRow }) {
  const { t } = useI18n();
  const { Button, Note } = useKit();
  const { open } = useTools();
  if (row.state !== 'different' || !row.here || !row.there) return null;
  const { here, there } = row as { here: Tag; there: ServerTag };
  const alike = here.commit === there.commit;
  return (
    <Note>
      <span className="tag-sides">
        <strong>{t(alike ? 'tag.other_object' : 'tag.other_commit')}</strong>
        <Side name={t('tag.side_here')} commit={here.commit} subject={here.subject} />
        <Side name={t('tag.side_there')} commit={there.commit} subject={there.subject ?? t('tag.commit_not_here')} />
        <span>{t('tag.stays')}</span>
        {!alike && there.subject !== null && (
          <span>
            <Button
              icon={GitCompare}
              onClick={() => open({ kind: 'compare', project: state.project, from: here.commit, to: there.commit })}
            >
              {t('tag.compare')}
            </Button>
          </span>
        )}
      </span>
    </Note>
  );
}

function Side({ name, commit, subject }: { name: string; commit: string; subject: string }) {
  const { names } = useKit();
  return (
    <span className="tag-sides__one" data-copyable>
      {name} <span className={`${names.mono} no-break`}>{commit.slice(0, 8)}</span> {subject}
    </span>
  );
}
