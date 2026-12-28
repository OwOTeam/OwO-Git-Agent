import { CaseSensitive, ChevronDown, ChevronUp, Search } from 'lucide-react';
import { useEffect, useRef, type KeyboardEvent, type RefObject } from 'react';
import { useI18n } from '../../i18n';
import { shortcut } from '../../lib/platform';
import { useOpenFind } from '../../logic/find';
import { useFindBar } from '../../logic/useFindBar';
import { CloseButton } from '../../parts/CloseButton';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import './find.css';

interface FindBarProps {
  slot: string;
  /** Sticks to the top of its scroll container when placed inline above a long diff or page. */
  sticky?: boolean;
}

/** Marks the loading state of a registered find target without changing its layout. */
export function FindLoading({ target }: { target: RefObject<HTMLSpanElement | null> }) {
  const { Loading } = useKit();
  return (
    <>
      <span ref={target} hidden />
      <Loading />
    </>
  );
}

/** Shared find bar for previews, diffs, wiki pages, READMEs, and CI logs. */
export function FindBar({ slot, sticky = false }: FindBarProps) {
  const slotRef = useRef<HTMLDivElement>(null);
  const find = useFindBar(slot, slotRef);
  return (
    <div ref={slotRef} className={sticky ? 'find-bar-slot find-bar-slot--sticky' : 'find-bar-slot'} data-find-ignore>
      <Unfold>{find.shown && <BarBody find={find} />}</Unfold>
    </div>
  );
}

function BarBody({ find }: { find: ReturnType<typeof useFindBar> }) {
  const { t } = useI18n();
  const { IconButton, names } = useKit();
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!find.needsFocus) return;
    find.markFocused();
    inputRef.current?.focus();
    inputRef.current?.select();
  }, [find.asked]);

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === 'Enter') {
      event.preventDefault();
      if (event.shiftKey) find.previous();
      else find.next();
    } else if (event.key === 'F3') {
      event.preventDefault();
      event.nativeEvent.stopPropagation();
      if (event.shiftKey) find.previous();
      else find.next();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.nativeEvent.stopPropagation();
      find.close();
    }
  };

  return (
    <div className="find-bar" role="search" aria-label={t('find.bar')}>
      <div className="find-bar__field">
        <Search size={16} aria-hidden />
        <input
          ref={inputRef}
          type="search"
          className={names.input}
          value={find.query}
          placeholder={t('find.placeholder')}
          aria-label={t('find.placeholder')}
          spellCheck={false}
          autoComplete="off"
          onChange={(event) => find.setQuery(event.target.value)}
          onKeyDown={onKeyDown}
        />
      </div>
      <span className="find-bar__count" aria-hidden="true">
        {find.statusText}
      </span>
      <span className="find-bar__sr" role="status">
        {find.spoken}
      </span>
      <div className="find-bar__actions">
        <IconButton
          icon={CaseSensitive}
          label={t('find.match_case')}
          pressed={find.caseSensitive}
          onClick={find.toggleCase}
        />
        <IconButton icon={ChevronUp} label={t('find.previous')} disabled={find.total === 0} onClick={find.previous} />
        <IconButton icon={ChevronDown} label={t('find.next')} disabled={find.total === 0} onClick={find.next} />
        <CloseButton label={t('find.close')} onClick={find.close} />
      </div>
    </div>
  );
}

/** Magnifying glass button for file and diff headers. */
export function FindButton({ slot }: { slot: string }) {
  const { t } = useI18n();
  const { IconButton } = useKit();
  const open = useOpenFind(slot);
  return <IconButton icon={Search} label={t('find.button', { key: shortcut('F') })} onClick={open} />;
}
