import { ChevronDown } from 'lucide-react';
import { useId, useLayoutEffect, useRef, useState, type HTMLAttributes, type InputHTMLAttributes, type KeyboardEvent, type RefObject } from 'react';
import { useI18n } from '../i18n';
import { pageTop, showOnTop } from '../lib/windows';

interface Props extends Omit<InputHTMLAttributes<HTMLInputElement>, 'value' | 'onChange' | 'list'> {
  /** The name of the field. The text around it also holds the list. */
  label: string;
  value: string;
  options: string[];
  onChange: (value: string) => void;
}

/**
 * A text field with a list to choose from, and one may type something else.
 * The `<datalist>` of the browser does the same, but in a window of our own
 * (Electron) it draws all rows and cannot be scrolled: whatever was beyond the
 * edge of the window could not be reached.
 */
export function PickField({ label, value, options, onChange, className = '', ...rest }: Props) {
  const { t } = useI18n();
  const field = useRef<HTMLInputElement>(null);
  const [isOpen, setOpen] = useState(false);
  /** Only typing makes the list shorter. Who opens it wants to see everything. */
  const [typed, setTyped] = useState(false);
  const [active, setActive] = useState(-1);
  const id = useId();
  const words = value.toLowerCase().split(/\s+/);
  const shown = typed ? options.filter((option) => words.every((word) => option.toLowerCase().includes(word))) : options;
  // What stands there already is no proposal.
  const isListed = isOpen && shown.length > 0 && !(typed && shown.length === 1 && shown[0] === value);
  const open = () => {
    setTyped(false);
    setActive(options.indexOf(value));
    setOpen(true);
  };
  const choose = (option: string) => {
    onChange(option);
    setOpen(false);
    field.current?.focus();
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step && options.length) {
      event.preventDefault();
      if (!isListed) return open();
      // -1 is the field itself, before the first and after the last.
      const all = shown.length + 1;
      setActive(((active + 1 + step + all) % all) - 1);
    } else if (event.key === 'Enter' && isListed) {
      const option = shown[active];
      setOpen(false);
      if (option === undefined) return;
      event.preventDefault();
      choose(option);
    } else if (event.key === 'Escape' && isListed) {
      // Only the list closes, not the window it is in.
      event.preventDefault();
      event.stopPropagation();
      setOpen(false);
    }
  };
  return (
    <span className="pick-field" onBlur={() => setOpen(false)}>
      <input
        {...rest}
        ref={field}
        className={className}
        role="combobox"
        aria-label={label}
        aria-expanded={isListed}
        aria-controls={isListed ? id : undefined}
        aria-autocomplete="list"
        aria-activedescendant={isListed && active >= 0 ? `${id}-${active}` : undefined}
        autoComplete="off"
        value={value}
        onClick={() => isListed || open()}
        onChange={(event) => {
          onChange(event.target.value);
          setTyped(event.target.value.trim() !== '');
          setActive(-1);
          setOpen(true);
        }}
        onKeyDown={onKeyDown}
      />
      {options.length > 0 && (
        // The arrow keys do the same. The field keeps the focus.
        <button
          type="button"
          tabIndex={-1}
          aria-hidden
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => {
            field.current!.focus();
            if (isListed) setOpen(false);
            else open();
          }}
        >
          <ChevronDown size={16} />
        </button>
      )}
      {isListed && (
        <PickList at={field} active={`${id}-${active}`} id={id} aria-label={t('common.choices')}>
          {shown.map((option, at) => (
            <li
              key={option}
              id={`${id}-${at}`}
              role="option"
              aria-selected={at === active}
              data-chosen={option === value || undefined}
              onClick={() => choose(option)}
            >
              {option}
            </li>
          ))}
        </PickList>
      )}
    </span>
  );
}

const GAP = 4;
/** About eight rows. With less room than that below, it looks above, too. */
const ENOUGH = 280;
const MOST = 400;

interface ListProps extends HTMLAttributes<HTMLUListElement> {
  at: RefObject<HTMLElement | null>;
  /** Id of the row that has to be seen. */
  active: string;
}

/** Above everything, as long as there is room in the window, and the rest is reached by scrolling. */
function PickList({ at, active, children, ...rest }: ListProps) {
  const element = useRef<HTMLUListElement>(null);
  useLayoutEffect(() => {
    const list = element.current!;
    const place = () => {
      const { top, bottom, left, width } = at.current!.getBoundingClientRect();
      const [above, below] = [top - pageTop() - 2 * GAP, innerHeight - bottom - 2 * GAP];
      const up = below < ENOUGH && above > below;
      list.style.inset = up ? `auto auto ${innerHeight - top + GAP}px ${left}px` : `${bottom + GAP}px auto auto ${left}px`;
      list.style.maxHeight = `${Math.min(MOST, up ? above : below)}px`;
      list.style.width = `${width}px`;
    };
    place();
    showOnTop(list);
    addEventListener('resize', place);
    // Also when only the window around the field is scrolled.
    addEventListener('scroll', place, true);
    return () => {
      removeEventListener('resize', place);
      removeEventListener('scroll', place, true);
    };
  }, [at]);
  useLayoutEffect(() => {
    document.getElementById(active)?.scrollIntoView({ block: 'nearest' });
  }, [active]);
  return (
    <ul
      ref={element}
      popover="manual"
      className="pick-list"
      role="listbox"
      tabIndex={-1}
      // The field keeps the focus, or the list would close before the click arrives.
      onMouseDown={(event) => event.preventDefault()}
      // It lies in the label of the field. A click would go on to the field and open the list again.
      onClick={(event) => event.preventDefault()}
      {...rest}
    >
      {children}
    </ul>
  );
}
