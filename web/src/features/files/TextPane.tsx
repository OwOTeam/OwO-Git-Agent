import { Check, Pencil } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { shortcut } from '../../lib/platform';
import type { TextState } from '../../logic/files';
import { wholeLines } from '../../logic/rewrite';
import { useKit } from '../../parts/kit';
import { part } from '../../parts/part';
import { RewriteButton } from '../Rewrite';

// The editor is large, and many visits never need it.
const CodeEditor = part(() => import('./CodeEditor'));

export function Editor({ state, path, wrap }: { state: TextState; path: string; wrap?: boolean }) {
  return (
    <CodeEditor
      path={path}
      text={state.text ?? ''}
      editable={state.editing}
      wrap={wrap}
      onChange={state.change}
      onSave={() => void state.save()}
      onSelect={state.select}
    />
  );
}

interface EditProps {
  state: TextState;
  project: Project;
  path: string;
  /** Off for texts that no model should read. */
  rewrite?: boolean;
  children?: ReactNode;
}

/** "Edit", or "Save" and "Cancel". Saving never replaces what others wrote. */
export function EditActions({ state, project, path, rewrite = true, children }: EditProps) {
  const { t } = useI18n();
  const { Button, names } = useKit();
  /** The selected lines, or the whole text. */
  const select = () => {
    const { from, to } = state.selected();
    const text = state.text ?? '';
    return from === to ? { path, before: '', text, after: '' } : wholeLines(path, text, from, to);
  };
  if (!state.editing) {
    return (
      <div className={names.row}>
        {state.canEdit && (
          <Button icon={Pencil} onClick={state.start}>
            {t('edit.start')}
          </Button>
        )}
        {children}
      </div>
    );
  }
  return (
    <div className={names.row}>
      <Button kind="primary" icon={Check} busy={state.busy} disabled={!state.changed} onClick={() => void state.save()}>
        {t('common.save')}
      </Button>
      <Button onClick={() => void state.cancel()}>{t('common.cancel')}</Button>
      {rewrite && <RewriteButton project={project} select={select} onUse={state.change} />}
      <span className={`edit-keys ${names.muted}`}>{t('file.keys', { save: shortcut('S') })}</span>
    </div>
  );
}

/** Somebody else changed the text while it was edited here. */
export function Refused({ state }: { state: TextState }) {
  const { t } = useI18n();
  const { Button, Note } = useKit();
  if (!state.refused) return null;
  return (
    <div role="alert">
      <Note>
        {t('file.changed_elsewhere')}{' '}
        <Button kind="quiet" busy={state.busy} onClick={() => void state.keepMine()}>
          {t('file.keep_mine')}
        </Button>
        <Button kind="quiet" onClick={() => void state.cancel()}>
          {t('file.take_theirs')}
        </Button>
      </Note>
    </div>
  );
}
