import { Check, Minus, PartyPopper, PenLine, Plus, TriangleAlert } from 'lucide-react';
import { useRef } from 'react';
import { WriteWithAi } from '../../features/WriteWithAi';
import { WritingField } from '../../features/WritingField';
import type { Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { hasCommandKey } from '../../lib/platform';
import { useChanges, useCommit } from '../../logic/changes';
import { useFindable } from '../../logic/find';
import { ChangeLists } from '../../features/files/ChangeLists';
import { FindBar, FindButton, FindLoading } from '../../features/find/FindBar';
import { TooLarge } from '../../features/files/TooLarge';
import { FileContent } from '../../features/preview/FileContent';
import { UnsignedHint } from '../../features/TagParts';
import { DiffView } from '../components/DiffView';
import { Button, Empty, Problem } from '../components/ui';
import { Tick } from '../../parts/Tick';
import { Unfold } from '../../parts/Unfold';

interface Props {
  project: Project;
  status: Status;
  refresh: () => Promise<void>;
}

export function ChangesView({ project, status, refresh }: Props) {
  const { t } = useI18n();
  const changes = useChanges(project, status, refresh);
  const { selection, select, diff, busy } = changes;
  const diffArea = useRef<HTMLDivElement>(null);
  const waiting = useFindable(diffArea, { slot: 'changes', fileKey: selection ? `${selection.staged}:${selection.path}` : '' });
  const composer = status.operation?.kind !== 'rebase' && status.operation?.kind !== 'cherry_pick' && (
    <CommitBox key={status.operation?.kind === 'merge' ? status.head : 'normal'} project={project} status={status} refresh={refresh} />
  );
  if (changes.empty) {
    return (
      <div className="changes-empty">
        <Empty icon={changes.empty.left ? TriangleAlert : PartyPopper} title={changes.empty.title}>
          <p className="muted">{changes.empty.hint}</p>
        </Empty>
        {status.operation?.kind === 'merge' && composer}
      </div>
    );
  }
  return (
    <div className="split">
      <div className="split__list">
        <div className="change-lists">
          <ChangeLists
            project={project}
            status={status}
            changes={changes}
            onSelect={select}
            all={({ id, movable, move, busy, fixed }, searching) => (
              <Button icon={id === 'staged' ? Minus : Plus} busy={busy} title={fixed} disabled={Boolean(fixed) || (searching && movable.length === 0)} onClick={() => move(movable)}>
                {searching
                  ? t(id === 'staged' ? 'changes.unstage_matches' : 'changes.stage_matches', { count: movable.length })
                  : t(id === 'staged' ? 'changes.unstage_all' : 'changes.stage_all')}
              </Button>
            )}
          />
        </div>
        {composer}
      </div>
      <div className="split__detail">
        {selection && (
          <div className="diff-head">
            <h2 className="detail-title mono">{selection.path}</h2>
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
                <DiffView
                  diff={diff.data}
                  large={<TooLarge project={project} file={changes.file} />}
                  editing={changes.editing}
                  hunkAction={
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
      </div>
    </div>
  );
}

function CommitBox({ project, status, refresh }: Props) {
  const { t } = useI18n();
  const form = useCommit(project, status, refresh);
  return (
    <form
      className="commit-box"
      onSubmit={(event) => {
        event.preventDefault();
        void form.commit();
      }}
    >
      <label className="field__label" htmlFor="commit-message">
        {t(form.merging ? 'operation.message' : 'commit.message')}
      </label>
      <WritingField
        data-kept
        id="commit-message"
        className="input"
        rows={4}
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
        {form.restore && <Button tone="quiet" onClick={form.restore.run}>{form.restore.label}</Button>}
      </Unfold>
      {!form.merging && (
        <label className="check">
          <Tick
            type="checkbox"
            checked={form.amend}
            disabled={!form.canAmend}
            onChange={(event) => form.setAmend(event.target.checked)}
          />
          {t('commit.amend')}
        </label>
      )}
      <Unfold>{form.amendsPublished && <p className="warning-text">{t('commit.amend_published')}</p>}</Unfold>
      {form.blocked && <p className="warning-text">{form.blocked}</p>}
      <UnsignedHint project={project} />
      <div className="inline">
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
          <Button
            type="submit"
            tone="primary"
            icon={Check}
            className="grow"
            busy={form.busy === 'commit'}
            disabled={!form.ready}
            title={form.hint}
          >
            {form.label}
          </Button>
        )}
      </div>
    </form>
  );
}
