import { FolderPlus, GitCommitHorizontal } from 'lucide-react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useNewSubmodule } from '../../logic/submoduleEdits';
import { useKit } from '../../parts/kit';
import { Offered } from './parts';
import './submodules.css';

/** Asks for the address, and says where it leads before anybody is contacted. */
export function NewSubmodule({ project, back }: { project: Project; back: boolean }) {
  const { t } = useI18n();
  const { Button, Field, Note, Problem, Window, names } = useKit();
  const state = useNewSubmodule(project, back);
  const { offer, busy } = state;
  return (
    <Window
      title={t('submodules.add')}
      stays={busy}
      onClose={state.leave}
      footer={
        <>
          <Button onClick={state.leave}>{t('common.cancel')}</Button>
          <Button kind="primary" disabled={!state.ready} busy={busy} onClick={() => void state.add()}>
            {t('submodules.add_go')}
          </Button>
        </>
      }
    >
      <form
        className={names.stack}
        onSubmit={(event) => {
          event.preventDefault();
          if (state.ready && !busy) void state.add();
        }}
      >
        {state.changed && <Note>{t('submodules.changed')}</Note>}
        <Field label={t('submodules.address')} hint={t('submodules.address_hint')}>
          <input
            data-focus
            className={names.input}
            value={state.url}
            spellCheck={false}
            autoComplete="off"
            onChange={(event) => state.setUrl(event.target.value)}
          />
        </Field>
        {state.error && <Problem error={state.error} onRetry={state.again} />}
        <Offered offer={offer} />
        <Field label={t('submodules.folder')} hint={t('submodules.folder_hint')}>
          <input
            className={names.input}
            value={state.folder}
            spellCheck={false}
            autoComplete="off"
            onChange={(event) => state.setFolder(event.target.value)}
          />
        </Field>
        <Field label={t('submodules.follow')} hint={t('submodules.follow_hint')}>
          <input
            className={names.input}
            value={state.branch}
            spellCheck={false}
            autoComplete="off"
            onChange={(event) => state.setBranch(event.target.value)}
          />
        </Field>
        <ul className="submodules-facts">
          <li>
            <FolderPlus size={18} aria-hidden />
            <span>{t('submodules.fact_download')}</span>
          </li>
          <li>
            <GitCommitHorizontal size={18} aria-hidden />
            <span>{t('submodules.fact_commit')}</span>
          </li>
        </ul>
        {/* So that Return in a field does it. */}
        <button type="submit" hidden />
      </form>
    </Window>
  );
}
