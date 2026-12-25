import { CheckCheck, Minus, Plus, PenLine, TriangleAlert, Undo2 } from 'lucide-react';
import type { ReactNode } from 'react';
import { useI18n } from '../../i18n';
import { hasCommandKey, shortcut } from '../../lib/platform';
import { canStage } from '../../lib/submodules';
import { useChanges, useCommit } from '../../logic/changes';
import { useFileMenu } from '../../logic/menus';
import { TooLarge } from '../../features/files/TooLarge';
import { FileContent } from '../../features/preview/FileContent';
import { UnsignedHint } from '../../features/TagParts';
import { Columns } from '../Columns';
import { useFrame } from '../frame';
import { Btn, Empty, IconBtn, Loading, Problem } from '../kit';
import { Diff, Files, type PaneProps } from './shared';

export function ChangesPane({ project, status, refresh, banner }: PaneProps & { banner?: ReactNode }) {
  const { t } = useI18n();
  const { showRight } = useFrame();
  const changes = useChanges(project, status, refresh);
  const { selection, diff, busy, stage, unstage, discard } = changes;
  const unstagedMenu = useFileMenu({ project, onStage: (file) => stage([file]), onDiscard: (file) => discard([file]) });
  const stagedMenu = useFileMenu({ project, onUnstage: (file) => unstage([file]) });
  const select = (path: string, staged: boolean) => {
    changes.select(path, staged);
    showRight();
  };
  if (changes.empty) {
    return (
      <Columns
        left={
          <>
            {banner}
            <Empty icon={changes.empty.left ? TriangleAlert : CheckCheck} title={changes.empty.title}>
              <p className="muted">{changes.empty.hint}</p>
            </Empty>
          </>
        }
        right={<p className="muted">{t('changes.nothing_to_show')}</p>}
      />
    );
  }
  return (
    <Columns
      left={
        <>
          {banner}
          <section className="stack">
            <div className="line">
              <h2>
                {t('changes.unstaged')} <span className="muted">{status.unstaged.length}</span>
              </h2>
              {status.unstaged.length > 0 && (
                <Btn small kind="quiet" busy={busy === 'stage'} onClick={() => stage(status.unstaged)}>
                  {t('changes.stage_all')}
                </Btn>
              )}
            </div>
            {status.unstaged.length ? (
              <Files
                label={t('changes.unstaged')}
                files={status.unstaged}
                selected={selection && !selection.staged ? selection.path : null}
                onSelect={(item) => select(item.path, false)}
                menu={unstagedMenu.entries}
                actions={(item) => (
                  <>
                    <IconBtn
                      icon={Undo2}
                      label={t('changes.discard_file', { path: item.path })}
                      onClick={() => discard([item])}
                    />
                    {canStage(item) && (
                      <IconBtn
                        icon={Plus}
                        label={t('changes.stage_file', { path: item.path })}
                        onClick={() => stage([item])}
                      />
                    )}
                  </>
                )}
              />
            ) : (
              <p className="missing">{t('changes.none')}</p>
            )}
          </section>
          <section className="stack">
            <div className="line">
              <h2>
                {t('changes.staged')} <span className="muted">{status.staged.length}</span>
              </h2>
              {status.staged.length > 0 && (
                <Btn small kind="quiet" busy={busy === 'unstage'} onClick={() => unstage(status.staged)}>
                  {t('changes.unstage_all')}
                </Btn>
              )}
            </div>
            {status.staged.length ? (
              <Files
                label={t('changes.staged')}
                files={status.staged}
                selected={selection?.staged ? selection.path : null}
                onSelect={(item) => select(item.path, true)}
                menu={stagedMenu.entries}
                actions={(item) => (
                  <IconBtn
                    icon={Minus}
                    label={t('changes.unstage_file', { path: item.path })}
                    onClick={() => unstage([item])}
                  />
                )}
              />
            ) : (
              <p className="missing">{t('changes.none')}</p>
            )}
          </section>
        </>
      }
      dock={<CommitForm project={project} status={status} refresh={refresh} />}
      rightKey={selection ? `${selection.staged}${selection.path}` : ''}
      rightLabel={selection?.path}
      right={
        <>
          {selection && <h2 data-copyable>{selection.path}</h2>}
          {diff.error && <Problem error={diff.error} onRetry={diff.reload} />}
          {diff.loading && <Loading />}
          {diff.data && changes.file && (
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
                        run: changes.moveHunk,
                      }
                    : undefined
                }
              />
            </FileContent>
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
      <label className="sr" htmlFor="commit-message">
        {t('commit.message')}
      </label>
      <textarea
        data-kept
        id="commit-message"
        rows={2}
        value={form.message}
        placeholder={t('commit.placeholder')}
        onChange={(event) => form.setMessage(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Enter' && hasCommandKey(event)) void form.commit();
        }}
      />
      {form.amendsPublished && <p className="small alarm-ink">{t('commit.amend_published')}</p>}
      {form.blocked && <p className="small alarm-ink">{form.blocked}</p>}
      <UnsignedHint project={project} />
      <div className="row">
        <label className="pick">
          <input
            type="checkbox"
            checked={form.amend}
            disabled={!form.canAmend}
            onChange={(event) => form.setAmend(event.target.checked)}
          />
          <span title={t('commit.amend')}>{t('commit.amend_short')}</span>
        </label>
        <span className="row">
          <Btn
            kind="quiet"
            icon={PenLine}
            busy={form.busy === 'suggest'}
            disabled={!form.canSuggest}
            onClick={form.suggest}
          >
            {t('commit.suggest')}
          </Btn>
          <Btn
            type="submit"
            kind="primary"
            busy={form.busy === 'commit'}
            disabled={!form.ready}
            title={form.canSuggest ? shortcut('Enter') : t('commit.needs_staged')}
          >
            {form.label}
          </Btn>
        </span>
      </div>
    </form>
  );
}
