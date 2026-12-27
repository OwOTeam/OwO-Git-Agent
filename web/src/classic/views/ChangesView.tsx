import { Check, Minus, PartyPopper, PenLine, Plus, TriangleAlert } from 'lucide-react';
import { useRef } from 'react';
import { WritingField } from '../../features/WritingField';
import type { Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { hasCommandKey, shortcut } from '../../lib/platform';
import { useChanges, useCommit } from '../../logic/changes';
import { useFindable } from '../../logic/find';
import { ChangeLists } from '../../features/files/ChangeLists';
import { FindBar, FindButton } from '../../features/find/FindBar';
import { TooLarge } from '../../features/files/TooLarge';
import { FileContent } from '../../features/preview/FileContent';
import { UnsignedHint } from '../../features/TagParts';
import { DiffView } from '../components/DiffView';
import { Button, Empty, Loading, Problem } from '../components/ui';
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
  useFindable(diffArea, { slot: 'changes', fileKey: selection ? `${selection.staged}:${selection.path}` : '' });
  if (changes.empty) {
    return (
      <Empty icon={changes.empty.left ? TriangleAlert : PartyPopper} title={changes.empty.title}>
        <p className="muted">{changes.empty.hint}</p>
      </Empty>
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
            all={({ id, movable, move, busy }, searching) => (
              <Button icon={id === 'staged' ? Minus : Plus} busy={busy} disabled={searching && movable.length === 0} onClick={() => move(movable)}>
                {searching
                  ? t(id === 'staged' ? 'changes.unstage_matches' : 'changes.stage_matches', { count: movable.length })
                  : t(id === 'staged' ? 'changes.unstage_all' : 'changes.stage_all')}
              </Button>
            )}
          />
        </div>
        <CommitBox project={project} status={status} refresh={refresh} />
      </div>
      <div className="split__detail">
        {selection && (
          <div className="diff-head">
            <h2 className="detail-title mono">{selection.path}</h2>
            {diff.data && <FindButton slot="changes" />}
          </div>
        )}
        {diff.error && <Problem error={diff.error} onRetry={diff.reload} />}
        {diff.loading && <Loading />}
        {diff.data && changes.file && (
          <>
            <FindBar slot="changes" sticky />
            <div className="find-scope" ref={diffArea}>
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
        {t('commit.message')}
      </label>
      <WritingField
        data-kept
        id="commit-message"
        className="input"
        rows={4}
        value={form.message}
        placeholder={t('commit.placeholder')}
        onChange={(event) => form.setMessage(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Enter' && hasCommandKey(event)) void form.commit();
        }}
      />
      <label className="check">
        <Tick
          type="checkbox"
          checked={form.amend}
          disabled={!form.canAmend}
          onChange={(event) => form.setAmend(event.target.checked)}
        />
        {t('commit.amend')}
      </label>
      <Unfold>{form.amendsPublished && <p className="warning-text">{t('commit.amend_published')}</p>}</Unfold>
      {form.blocked && <p className="warning-text">{form.blocked}</p>}
      <UnsignedHint project={project} />
      <div className="inline">
        <Button icon={PenLine} busy={form.busy === 'suggest'} disabled={!form.canSuggest} onClick={form.suggest}>
          {t('commit.suggest')}
        </Button>
        <Button
          type="submit"
          tone="primary"
          icon={Check}
          className="grow"
          busy={form.busy === 'commit'}
          disabled={!form.ready}
          title={form.canSuggest ? shortcut('Enter') : t('commit.needs_staged')}
        >
          {form.label}
        </Button>
      </div>
    </form>
  );
}
