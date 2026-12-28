import { FolderInput, FolderPlus, FolderTree, KeyRound, type LucideIcon } from 'lucide-react';
import type { TreeStart } from '../../api/trees';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useElsewhere, useNewTree } from '../../logic/trees';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import { FolderField } from '../FolderField';
import './trees.css';

const WAYS: TreeStart['of'][] = ['branch', 'new', 'commit'];

/** What a user wants to know before a second folder appears. */
const FACTS: [string, LucideIcon][] = [
  ['fact_folder', FolderPlus],
  ['fact_shared', FolderTree],
  ['fact_ignored', KeyRound],
];

/** Asks what should be in the new folder, and where it goes. */
export function NewTree({ project, first, onClose }: { project: Project; first?: TreeStart; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Field, Problem, Views, Window, names } = useKit();
  const state = useNewTree(project, first, onClose);
  const { of, branch, branches } = state;
  const place = useElsewhere(project);
  const other = of === 'branch' && branch?.elsewhere ? place(branch.name, branch.elsewhere) : null;
  return (
    <Window
      title={t('trees.new')}
      stays={state.busy !== null}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t('common.cancel')}</Button>
          <Button
            kind="primary"
            disabled={!state.ready}
            busy={state.busy === 'create'}
            onClick={() => void state.create()}
          >
            {t('trees.create_worktree')}
          </Button>
        </>
      }
    >
      <form
        className={names.stack}
        onSubmit={(event) => {
          event.preventDefault();
          if (state.ready && state.busy === null) void state.create();
        }}
      >
        <Views
          label={t('trees.what')}
          value={of}
          options={WAYS.map((id) => ({ id, label: t(`trees.of_${id}`) }))}
          onChange={(id) => state.setOf(id as TreeStart['of'])}
        />
        {branches.error && <Problem error={branches.error} onRetry={branches.reload} />}
        <Unfold>
          {of === 'branch' && (
            <Field label={t('trees.branch')}>
              <select
                data-focus
                className={names.input}
                value={branch?.name ?? ''}
                onChange={(event) => state.setBranch(event.target.value)}
              >
                <option value="" disabled>
                  {t(state.choices.length || branches.loading ? 'trees.choose' : 'trees.no_other')}
                </option>
                {state.choices.map(({ name }) => (
                  <option key={name} value={name}>
                    {name}
                  </option>
                ))}
              </select>
            </Field>
          )}
        </Unfold>
        {other && (
          <div className="trees-elsewhere">
            <p>{other.text}</p>
            <Button
              icon={FolderInput}
              onClick={() => {
                onClose();
                other.run();
              }}
            >
              {other.label}
            </Button>
          </div>
        )}
        <Unfold className={names.stack}>
          {of === 'new' && (
            <>
              <Field label={t('git.branch_name')}>
                <input
                  data-focus
                  className={names.input}
                  value={state.name}
                  spellCheck={false}
                  placeholder={t('branch.new_placeholder')}
                  onChange={(event) => state.setName(event.target.value)}
                />
              </Field>
              <Field label={t('trees.from')}>
                <select className={names.input} value={state.start} onChange={(event) => state.setStart(event.target.value)}>
                  <option value="">{t('trees.from_here')}</option>
                  {state.starts.map(({ name }) => (
                    <option key={name} value={name}>
                      {name}
                    </option>
                  ))}
                </select>
              </Field>
            </>
          )}
        </Unfold>
        <Unfold>
          {of === 'commit' && (
            <Field label={t('trees.commit')} hint={t('trees.commit_hint')}>
              <input
                data-focus
                className={names.input}
                value={state.commit}
                spellCheck={false}
                onChange={(event) => state.setCommit(event.target.value)}
              />
            </Field>
          )}
        </Unfold>
        <Field label={t('trees.folder')} hint={t('trees.folder_hint')}>
          <FolderField value={state.folder} onText={state.setFolder} onPick={state.putInto} />
        </Field>
        <ul className="trees-facts">
          {FACTS.map(([name, Icon]) => (
            <li key={name}>
              <Icon size={18} aria-hidden />
              <span>{t(`trees.${name}`)}</span>
            </li>
          ))}
        </ul>
        {/* So that Return in a field creates the folder. */}
        <button type="submit" hidden />
      </form>
    </Window>
  );
}
