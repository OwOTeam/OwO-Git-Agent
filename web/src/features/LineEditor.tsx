import { Check } from 'lucide-react';
import { useLayoutEffect, useRef, type KeyboardEvent } from 'react';
import { useI18n } from '../i18n';
import { hasCommandKey, shortcut } from '../lib/platform';
import type { Editing } from '../logic/editing';
import { wholeLines } from '../logic/rewrite';
import { useKit } from '../parts/kit';
import { CodeLimit, WHILE_TYPING } from './code';
import { CodeField } from './CodeField';
import { RewriteButton } from './Rewrite';

interface Props {
  editing: Editing;
  first: number;
  /** Its ending tells the language. */
  path: string;
}

/** Takes the place of a part of the difference while its lines are edited. */
export function LineEditor({ editing, first, path }: Props) {
  const { t } = useI18n();
  const { Button } = useKit();
  const field = useRef<HTMLTextAreaElement>(null);
  const { cursor } = editing;
  useLayoutEffect(() => {
    field.current?.focus({ preventScroll: true });
    field.current?.setSelectionRange(cursor, cursor);
  }, [cursor]);

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (hasCommandKey(event) && (event.key === 'Enter' || event.key.toLowerCase() === 's')) {
      event.preventDefault();
      editing.save();
    } else if (event.key === 'Escape' && !event.nativeEvent.isComposing) {
      event.stopPropagation();
      // Nothing typed is thrown away by a single key.
      if (editing.changed) event.currentTarget.closest('.editor')?.querySelector('button')?.focus();
      else editing.cancel();
    } else if (event.key === 'Tab' && !event.shiftKey) {
      // Escape or Shift+Tab lead out, so the keyboard is never trapped.
      event.preventDefault();
      const spaces = editing.text.match(/^ {2,}(?=\S)/m)?.[0].length;
      const indent = /^\t/m.test(editing.text) || !spaces ? '\t' : ' '.repeat(Math.min(spaces, 4));
      // The only way that keeps "undo" of the field working.
      document.execCommand('insertText', false, indent);
    }
  };
  const lines = editing.text.split('\n').length;
  /** The selected lines, or everything that is being edited. */
  const select = () => {
    const { selectionStart: from = 0, selectionEnd: to = 0 } = field.current ?? {};
    return from === to ? { path, before: '', text: editing.text, after: '' } : wholeLines(path, editing.text, from, to);
  };
  return (
    <div className="editor">
      <CodeLimit text={editing.text} path={path} most={WHILE_TYPING} />
      <div className="editor__field">
        <pre className="editor__numbers" aria-hidden>
          {Array.from({ length: lines }, (_, at) => first + at).join('\n')}
        </pre>
        <CodeField
          field={field}
          path={path}
          aria-label={t('edit.field')}
          value={editing.text}
          rows={lines}
          onChange={(event) => editing.change(event.target.value)}
          onKeyDown={onKeyDown}
        />
      </div>
      <div className="editor__actions">
        <Button kind="primary" icon={Check} busy={editing.busy} disabled={!editing.changed} onClick={editing.save}>
          {t('common.save')}
        </Button>
        <Button onClick={editing.cancel}>{t('common.cancel')}</Button>
        <RewriteButton project={editing.project} select={select} skipped={first - 1} onUse={editing.change} />
        <span className="editor__hint">{t('edit.keys', { save: shortcut('Enter') })}</span>
      </div>
    </div>
  );
}
