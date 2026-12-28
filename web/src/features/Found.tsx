import { useEffect, useId, useRef, type ReactNode } from 'react';
import { useI18n, type Translate } from '../i18n';
import type { AddProjects } from '../logic/projects';
import { useKit } from '../parts/kit';
import { TakeoverOffer } from './takeover/Entries';

/** What a search came to, in a sentence. */
function answerOf({ found, empty, missing }: AddProjects, t: Translate): string {
  // The offer to take the folder over says it itself.
  if (!found || empty) return '';
  if (!found.length) return missing ? t('add.sublime_missing', { count: missing }) : t('add.sublime_empty');
  return t('add.all_known', { count: found.length });
}

/**
 * A search with no new projects, whether below a folder or in Sublime
 * Merge. It comes into view, because the button may be the last thing that is
 * visible. The list shows projects already added.
 */
export function Found({ state, children }: { state: AddProjects; children: ReactNode }) {
  const { t } = useI18n();
  const { names } = useKit();
  const id = useId();
  const box = useRef<HTMLDivElement>(null);
  const { found, empty } = state;
  useEffect(() => {
    if (!found || !box.current) return;
    const target = found.length ? box.current.querySelector('[role=status]') : box.current;
    target?.scrollIntoView({ block: 'nearest' });
  }, [found]);
  return (
    <div ref={box} className={`${names.stack} found`}>
      {/* Always there: only a change in it is read aloud. */}
      <p id={id} role="status">
        {answerOf(state, t)}
      </p>
      {empty && <TakeoverOffer folder={empty} />}
      {found && found.length > 0 && (
        <div role="group" aria-labelledby={id}>
          {children}
        </div>
      )}
    </div>
  );
}
