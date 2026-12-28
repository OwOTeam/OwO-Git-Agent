import { CheckCheck, Minus, Plus, PenLine, TriangleAlert } from 'lucide-react';
import { useRef, type ReactNode } from 'react';
import { WriteWithAi } from '../../features/WriteWithAi';
import { WritingField } from '../../features/WritingField';
import { useI18n } from '../../i18n';
import { hasCommandKey } from '../../lib/platform';
import { useChanges, useCommit } from '../../logic/changes';
import { useFindable } from '../../logic/find';
import { ChangeLists } from '../../features/files/ChangeLists';
import { FindBar, FindButton, FindLoading } from '../../features/find/FindBar';
import { TooLarge } from '../../features/files/TooLarge';
import { FileContent } from '../../features/preview/FileContent';
import { UnsignedHint } from '../../features/TagParts';
import { Columns } from '../Columns';
import { useFrame } from '../frame';
import { Btn, Empty, Problem } from '../kit';
import { Tick } from '../../parts/Tick';
import { Unfold } from '../../parts/Unfold';
import { Diff, type PaneProps } from './shared';

export function ChangesPane({ project, status, refresh, banner }: PaneProps & { banner?: ReactNode }) {
  const { t } = useI18n();
  const { showRight } = useFrame();
  const changes = useChanges(project, status, refresh);
  const { selection, diff, busy } = changes;
  const diffArea = useRef<HTMLDivElement>(null);
  const waiting = useFindable(diffArea, { slot: 'changes', fileKey: selection ? `${selection.staged}:${selection.path}` : '' });
  const select = (path: string, staged: boolean) => {
    changes.select(path, staged);
    showRight();
  };
  const composer = status.operation?.kind !== 'rebase' && status.operation?.kind !== 'cherry_pick' && (
    <CommitForm key={status.operation?.kind === 'merge' ? status.head : 'normal'} project={project} status={status} refresh={refresh} />
  );
  if (changes.empty) {
    return (
      <Columns
        left={
          <>
            {banner}
            <div className="changes-empty">
              <Empty icon={changes.empty.left ? TriangleAlert : CheckCheck} title={changes.empty.title}>
                <p className="muted">{changes.empty.hint}</p>
              </Empty>
            </div>
          </>
        }
        dock={status.operation?.kind === 'merge' && composer}
        right={<div className="changes-empty muted">{t('changes.nothing_to_show')}</div>}
      />
    );
  }
  return (
    <Columns
      left={
        <>
          {banner}
          <ChangeLists
            project={project}
            status={status}
            changes={changes}
            onSelect={select}
            all={({ id, movable, move, busy, fixed }, searching) => (
              <Btn small icon={id === 'staged' ? Minus : Plus} busy={busy} title={fixed} disabled={Boolean(fixed) || (searching && movable.length === 0)} onClick={() => move(movable)}>
                {searching
                  ? t(id === 'staged' ? 'changes.unstage_matches' : 'changes.stage_matches', { count: movable.length })
                  : t(id === 'staged' ? 'changes.unstage_all' : 'changes.stage_all')}
              </Btn>
            )}
          />
        </>
      }
      dock={composer}
      rightKey={selection ? `${selection.staged}${selection.path}` : ''}
      rightLabel={selection?.path}
      right={
        <>
          {selection && (
            <div className="diff-head">
              <h2 data-copyable>{selection.path}</h2>
              {diff.data && <FindButton slot="changes" />}
            </div>
          )}
          {diff.error && <Problem error={diff.error} onRetry={diff.reload} />}
          {diff.loading && <FindLoading target={waiting} />}
          {diff.data && changes.file && (
            <>
              <FindBar slot="changes" sticky />
              <div className="find-scope changes-diff" ref={diffArea}>
                <FileContent project={project} file={changes.file} diff={diff.data}>
                  <Diff
                    diff={diff.data}
                    large={<TooLarge project={project} file={changes.file} />}
                    editing={changes.editing}
                    part={
                      changes.canSplit
                        ? {
                            label: t(selection?.staged ? 'changes.unstage_hunk' : 'changes.stage_hunk'),
                            busy,
                            fixed: changes.fixed,
                            run: changes.moveHunk,
                          }
                        : undefined
                    }
                  />
                </FileContent>
              </div>
            </>
          )}
        </>
      }
    />
  );
}

/** Floats over the list, because committing is what this view is for. */
function CommitForm({ project, status, refresh }: PaneProps) {
  const { t } = useI18n();
  const form = useCommit(project, status, refresh);
  return (
    <form
      className="composer glass thick"
      onSubmit={(event) => {
        event.preventDefault();
        void form.commit();
      }}
    >
      <label className={form.merging ? 'small' : 'sr'} htmlFor="commit-message">
        {t(form.merging ? 'operation.message' : 'commit.message')}
      </label>
      <WritingField
        data-kept
        id="commit-message"
        rows={2}
        value={form.message}
        readOnly={form.writing}
        aria-busy={form.writing || undefined}
        placeholder={t(form.writing ? 'commit.writing' : 'commit.placeholder')}
        onChange={(event) => form.setMessage(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Enter' && hasCommandKey(event)) void form.commit();
        }}
      />
      <Unfold>
        {form.restore && <Btn kind="quiet" onClick={form.restore.run}>{form.restore.label}</Btn>}
      </Unfold>
      <Unfold>{form.amendsPublished && <p className="small alarm-ink">{t('commit.amend_published')}</p>}</Unfold>
      {form.blocked && <p className="small alarm-ink">{form.blocked}</p>}
      <UnsignedHint project={project} />
      <div className="row">
        {!form.merging && (
          <label className="pick">
            <Tick
              type="checkbox"
              checked={form.amend}
              disabled={!form.canAmend}
              onChange={(event) => form.setAmend(event.target.checked)}
            />
            <span>{t('commit.amend')}</span>
          </label>
        )}
        <span className="row">
          <WriteWithAi
            label={t('commit.suggest')}
            stopLabel={t('commit.stop_writing')}
            icon={PenLine}
            disabled={!form.canSuggest}
            writing={form.writing}
            onStart={form.suggest}
            onStop={form.stopWriting}
          />
          {!form.merging && (
            <Btn
              type="submit"
              kind="primary"
              busy={form.busy === 'commit'}
              disabled={!form.ready}
              title={form.hint}
            >
              {form.label}
            </Btn>
          )}
        </span>
      </div>
    </form>
  );
}
