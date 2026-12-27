import { useEffect, useRef, useState } from 'react';
import { useI18n } from '../../i18n';
import { listIsOpen, windowInPage } from '../../lib/windows';
import { canSearchPaths } from '../../logic/changedTree';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';

const SCOPE = '[data-path-search-scope]';
const INPUT = '[data-path-search]';
const AVAILABLE = ':not([inert], [inert] *)';

interface Props {
  count: number;
  query: string;
  setQuery: (query: string) => void;
}

/** Search in one list or a group of lists that share their view controls. */
export function PathSearch({ count, query, setQuery }: Props) {
  const { t } = useI18n();
  const { names } = useKit();
  const input = useRef<HTMLInputElement>(null);
  const [focused, setFocused] = useState(false);
  // An update can take away a file while somebody is typing in the box.
  const shown = canSearchPaths(count) || !!query || focused;

  useEffect(() => {
    const field = input.current;
    const scope = field?.closest(SCOPE);
    if (!shown || !field || !scope) return;
    const dialog = scope.closest('dialog');
    const listen = (event: Event) => {
      if (!(event instanceof KeyboardEvent) || event.key !== 'Escape' || event.defaultPrevented || event.isComposing || listIsOpen()) return;
      if (windowInPage() !== dialog || !field.value || !(event.target instanceof Element)) return;
      if (dialog) {
        const here = event.target.closest(SCOPE)?.querySelector<HTMLInputElement>(INPUT);
        const first = Array.from(dialog.querySelectorAll<HTMLInputElement>(INPUT)).find((candidate) => candidate.value);
        if ((here?.value ? here : first) !== field) return;
      }
      event.preventDefault();
      event.stopPropagation();
      setQuery('');
      field.focus({ preventScroll: true });
    };
    const box = dialog ?? scope;
    box.addEventListener('keydown', listen, true);
    return () => box.removeEventListener('keydown', listen, true);
  }, [setQuery, shown]);

  return (
    <Unfold>
      {shown && (
        <div className="path-search">
          <input
            ref={input}
            data-path-search
            type="search"
            className={names.input}
            value={query}
            placeholder={t('files.search_paths')}
            aria-label={t('files.search_paths')}
            onFocus={() => setFocused(true)}
            onBlur={() => setFocused(false)}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return;
              const scope = event.currentTarget.closest(SCOPE);
              if (event.key === 'ArrowDown') {
                event.preventDefault();
                scope?.querySelector<HTMLElement>(`[data-row]${AVAILABLE}`)?.focus();
              }
              if (event.key === 'Enter' && query.trim()) {
                event.preventDefault();
                const file = scope?.querySelector<HTMLElement>(`[data-path-file]${AVAILABLE}`);
                if (file?.dataset.pathFile === 'open') file.click();
                else file?.focus();
              }
            }}
          />
        </div>
      )}
    </Unfold>
  );
}

export function NoPathMatches() {
  const { t } = useI18n();
  const { names } = useKit();
  return <p className={names.none} role="status">{t('files.no_matches')}</p>;
}
