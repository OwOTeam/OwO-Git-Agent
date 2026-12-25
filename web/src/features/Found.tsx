import { useEffect, useId, useRef, type ReactNode } from 'react';
import { useI18n, type Translate } from '../i18n';
import type { AddProjects } from '../logic/projects';
import { useKit } from '../parts/kit';
import { TakeoverOffer } from './takeover/Entries';

/** What a search came to, in a sentence. */
function answerOf({ found, fresh, empty, missing }: AddProjects, t: Translate): string {
  // The offer to take the folder over says it itself.
  if (!found || empty) return '';
  if (!found.length) return missing ? t('add.sublime_missing', { count: missing }) : t('add.sublime_empty');
  if (!fresh) return t('add.all_known', { count: found.length });
  const total = t('add.found', { count: found.length });
  return fresh === found.length ? t('add.all_new', { found: total }) : t('add.some_new', { found: total, count: fresh });
}

/**
 * The answer to a search for projects, whether below a folder or in Sublime
 * Merge. It comes into view, because the button may be the last thing that is
 * visible. `children` is the list to choose from.
 */
export function Found({ state, children }: { state: AddProjects; children: ReactNode }) {
  const { t } = useI18n();
  const { names } = useKit();
  const id = useId();
  const box = useRef<HTMLDivElement>(null);
  const { found, empty } = state;
  useEffect(() => {
    if (found) box.current?.scrollIntoView({ block: 'nearest' });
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
