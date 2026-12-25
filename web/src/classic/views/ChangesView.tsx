import { Check, Minus, PartyPopper, PenLine, Plus, TriangleAlert, Undo2 } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { hasCommandKey, shortcut } from '../../lib/platform';
import { canStage } from '../../lib/submodules';
import { useChanges, useCommit } from '../../logic/changes';
import { useFileMenu } from '../../logic/menus';
import { TooLarge } from '../../features/files/TooLarge';
import { FileContent } from '../../features/preview/FileContent';
import { UnsignedHint } from '../../features/TagParts';
import { DiffView } from '../components/DiffView';
import { FileList } from '../components/FileList';
import { Button, Empty, IconButton, Loading, Problem } from '../components/ui';

interface Props {
  project: Project;
  status: Status;
  refresh: () => Promise<void>;
}

export function ChangesView({ project, status, refresh }: Props) {
  const { t } = useI18n();
  const changes = useChanges(project, status, refresh);
  const { selection, select, diff, busy, stage, unstage, discard } = changes;
  const unstagedMenu = useFileMenu({ project, onStage: (file) => stage([file]), onDiscard: (file) => discard([file]) });
  const stagedMenu = useFileMenu({ project, onUnstage: (file) => unstage([file]) });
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
        <FileSection
          title={t('changes.unstaged')}
          count={status.unstaged.length}
          action={
            <Button icon={Plus} busy={busy === 'stage'} onClick={() => stage(status.unstaged)}>
              {t('changes.stage_all')}
            </Button>
          }
        >
          <FileList
            label={t('changes.unstaged')}
            files={status.unstaged}
            selected={selection && !selection.staged ? selection.path : null}
            onSelect={(item) => select(item.path, false)}
            menu={unstagedMenu.entries}
            actions={(item) => (
              <>
                <IconButton
                  icon={Undo2}
                  label={t('changes.discard_file', { path: item.path })}
                  onClick={() => discard([item])}
                />
                {canStage(item) && (
                  <IconButton
                    icon={Plus}
                    label={t('changes.stage_file', { path: item.path })}
                    onClick={() => stage([item])}
                  />
                )}
              </>
            )}
          />
        </FileSection>
        <FileSection
          title={t('changes.staged')}
          count={status.staged.length}
          action={
            <Button icon={Minus} busy={busy === 'unstage'} onClick={() => unstage(status.staged)}>
              {t('changes.unstage_all')}
            </Button>
          }
        >
          <FileList
            label={t('changes.staged')}
            files={status.staged}
            selected={selection?.staged ? selection.path : null}
            onSelect={(item) => select(item.path, true)}
            menu={stagedMenu.entries}
            actions={(item) => (
              <IconButton
                icon={Minus}
                label={t('changes.unstage_file', { path: item.path })}
                onClick={() => unstage([item])}
              />
            )}
          />
        </FileSection>
        <CommitBox project={project} status={status} refresh={refresh} />
      </div>
      <div className="split__detail">
        {selection && <h2 className="detail-title mono">{selection.path}</h2>}
        {diff.error && <Problem error={diff.error} onRetry={diff.reload} />}
        {diff.loading && <Loading />}
        {diff.data && changes.file && (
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
        )}
      </div>
    </div>
  );
}

function FileSection({ title, count, action, children }: { title: string; count: number; action: ReactNode; children: ReactNode }) {
  const { t } = useI18n();
  return (
    <section className="file-section">
      <header>
        <h2>
          {title} <span className="muted">{count}</span>
        </h2>
        {count > 0 && action}
      </header>
      {count > 0 ? children : <p className="hint">{t('changes.none')}</p>}
    </section>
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
      <textarea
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
        <input
          type="checkbox"
          checked={form.amend}
          disabled={!form.canAmend}
          onChange={(event) => form.setAmend(event.target.checked)}
        />
        {t('commit.amend')}
      </label>
      {form.amendsPublished && <p className="warning-text">{t('commit.amend_published')}</p>}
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
