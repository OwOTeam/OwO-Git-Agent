import { useReducer } from 'react';
import { api } from '../api/client';
import type { FileDiff, Project } from '../api/types';
import { useI18n } from '../i18n';
import { currentLines, offsetOf, toLines, type Part } from '../lib/hunks';
import { keepsText } from '../lib/unsaved';
import { useAgree } from './agree';
import { useAction, useShell } from './shell';

interface Draft {
  /** The difference as it was when editing began. It stays on screen, so that
   * nothing moves while the user is typing. */
  diff: FileDiff;
  part: number;
  original: Part;
  text: string;
  /** Where to put the cursor at the start. */
  cursor: number;
}

/** Kept when another file or view is opened, so nothing typed is lost. */
const drafts = new Map<string, Draft>();
keepsText(() => drafts.size > 0);

export interface Editing {
  project: Project;
  /** The part being edited, by its place in the difference. */
  part: number | null;
  text: string;
  cursor: number;
  changed: boolean;
  busy: boolean;
  start: (part: number, line?: number) => void;
  change: (text: string) => void;
  cancel: () => void;
  save: () => void;
}

interface Options {
  project: Project;
  path: string | undefined;
  staged: boolean;
  diff: FileDiff | undefined;
  /** False where the difference does not show the file in the folder. */
  allowed: boolean;
  onSaved: () => Promise<unknown>;
}

/** Changes lines right where the difference is shown. */
export function useEditing({ project, path, staged, diff, allowed, onSaved }: Options) {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const agree = useAgree();
  const { busy, run } = useAction();
  const [, redraw] = useReducer((count: number) => count + 1, 0);
  const key = `${project.id}:${staged}:${path}`;
  const draft = allowed ? drafts.get(key) : undefined;
  const set = (next: Draft | null) => {
    if (next) drafts.set(key, next);
    else drafts.delete(key);
    redraw();
  };

  const replace = (first: number, old: string[], fresh: string[]) =>
    api.post(`/projects/${project.id}/edit`, { path, first, old, new: fresh });
  const save = async () => {
    // The keys work without the button.
    if (!draft || busy) return;
    const { first, lines } = draft.original;
    const fresh = toLines(draft.text);
    const agreed = await agree({
      title: t('edit.save_title'),
      lines: [t(staged ? 'edit.save_text_staged' : 'edit.save_text')],
      items: [path!],
      confirm: t('common.save'),
    });
    if (!agreed) return;
    await run({ name: 'save', project, operation: t('common.save') }, async () => {
      await replace(first, lines, fresh);
      // Whoever went on typing meanwhile has text that is not saved yet.
      const typed = drafts.get(key);
      if (typed && typed.text !== draft.text) drafts.set(key, { ...typed, original: { first, lines: fresh } });
      else drafts.delete(key);
      await onSaved();
      redraw();
      notify({
        tone: 'ok',
        title: t(staged ? 'edit.saved_staged' : 'edit.saved'),
        action: {
          label: t('common.undo'),
          run: () =>
            void run({ name: 'undo', project, operation: t('common.undo') }, async () => {
              await replace(first, fresh, lines);
              await onSaved();
            }),
        },
      });
    });
  };

  const changed = draft !== undefined && draft.text !== draft.original.lines.join('\n');
  const cancel = async () => {
    const agreed =
      !changed ||
      (await confirm({
        title: t('file.discard_title'),
        lines: [t('file.discard_text')],
        confirm: t('file.discard'),
        danger: true,
      }));
    if (agreed) set(null);
  };

  const editing: Editing | undefined = allowed
    ? {
        project,
        part: draft?.part ?? null,
        text: draft?.text ?? '',
        cursor: draft?.cursor ?? 0,
        changed,
        busy: busy === 'save',
        start: (part, line) => {
          const hunk = diff?.hunks[part];
          if (!hunk || draft) return;
          const original = currentLines(hunk);
          const firstChange = hunk.lines.findIndex((item) => item.kind !== 'context');
          const cursor = offsetOf(hunk, line ?? Math.max(firstChange, 0));
          set({ diff: diff!, part, original, text: original.lines.join('\n'), cursor });
        },
        change: (text) => draft && set({ ...draft, text }),
        cancel: () => void cancel(),
        save: () => void save(),
      }
    : undefined;
  return { shown: draft?.diff ?? diff, editing };
}
