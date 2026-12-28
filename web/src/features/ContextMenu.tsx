import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react';
import { createPortal } from 'react-dom';
import type { MenuItem } from '../lib/menu';
import { grow, shrink } from '../lib/grow';
import { pageTop, showOnTop, useTopWindow } from '../lib/windows';
import { useMenu, type OpenMenu } from '../logic/menu';
import { useKit } from '../parts/kit';
import { usePress } from '../parts/usePress';

/**
 * The menu that is open, if there is one. While a window is open, the browser
 * blocks everything outside of it, also what lies above it. So the menu is in
 * that window then, as the messages are.
 */
export function ContextMenu() {
  const { menu, close } = useMenu();
  const top = useTopWindow();
  if (!menu) return null;
  const opened = <Opened key={`${menu.x}:${menu.y}:${menu.title}`} menu={menu} onClose={close} />;
  return top ? createPortal(opened, top) : opened;
}

const MARGIN = 8;

function Opened({ menu, onClose }: { menu: OpenMenu; onClose: () => void }) {
  const { names } = useKit();
  const element = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState({ left: menu.x, top: menu.y });

  useLayoutEffect(() => {
    const box = element.current!;
    // In the top layer, so it is also above windows that are open.
    showOnTop(box);
    const { offsetWidth: width, offsetHeight: height } = box;
    // It opens to the other side where there is no room, as menus do.
    const left = menu.x + width + MARGIN > innerWidth ? menu.x - width : menu.x;
    const top = menu.y + height + MARGIN > innerHeight ? innerHeight - height - MARGIN : menu.y;
    const place = { left: Math.max(MARGIN, left), top: Math.max(pageTop() + MARGIN, top) };
    setPlace(place);
    // It comes out of the point that was clicked, and is there before it is drawn for the first time.
    box.style.left = `${place.left}px`;
    box.style.top = `${place.top}px`;
    const from = { left: menu.x, top: menu.y, width: 0, height: 0 };
    grow(box, from);
    return () => shrink(box, from);
  }, [menu]);
  useEffect(() => {
    const before = document.activeElement;
    const opened = performance.now();
    element.current?.focus();
    const leave = (event: Event) => {
      const target = event.target as Element;
      // Text that runs through scrolls, too, and nobody moved anything.
      if (target instanceof HTMLElement && target.dataset.marquee !== undefined) return;
      // A list that was still moving when the menu opened comes to rest.
      if (event.type === 'scroll' && performance.now() - opened < 250) return;
      if (!element.current?.contains(target)) onClose();
    };
    addEventListener('pointerdown', leave, true);
    addEventListener('scroll', leave, true);
    addEventListener('blur', onClose);
    addEventListener('resize', onClose);
    return () => {
      removeEventListener('pointerdown', leave, true);
      removeEventListener('scroll', leave, true);
      removeEventListener('blur', onClose);
      removeEventListener('resize', onClose);
      if (before instanceof HTMLElement && document.activeElement === document.body) before.focus();
    };
  }, [onClose]);

  const onKeys = (event: KeyboardEvent) => {
    const items = [...element.current!.querySelectorAll<HTMLElement>('[role^=menuitem]:not(:disabled)')];
    const at = items.indexOf(document.activeElement as HTMLElement);
    // Values side by side are one step for the arrows up and down.
    const row = items[at]?.role === 'menuitemradio' ? items[at].parentElement : null;
    const isOther = (item: HTMLElement) => !row || item.parentElement !== row;
    const values = items.filter((item) => !isOther(item));
    const beside = (by: number) => items.indexOf(values[(values.indexOf(items[at]!) + by + values.length) % values.length]!);
    const below = items.findIndex((item, index) => index > at && isOther(item));
    const next = {
      ArrowDown: below < 0 ? items.length : below,
      ArrowUp: at < 0 ? items.length - 1 : items.findLastIndex((item, index) => index < at && isOther(item)),
      ...(row && { ArrowRight: beside(1), ArrowLeft: beside(-1) }),
      Home: 0,
      End: items.length - 1,
    }[event.key];
    if (next !== undefined) items[(next + items.length) % items.length]?.focus();
    else if (event.key === 'Escape' || event.key === 'Tab') onClose();
    else return;
    event.preventDefault();
    event.stopPropagation();
  };
  return (
    <div
      ref={element}
      popover="manual"
      className={`${names.menu} context-menu`}
      role="menu"
      aria-label={menu.title}
      tabIndex={-1}
      style={place}
      onKeyDown={onKeys}
      onContextMenu={(event) => {
        event.preventDefault();
        event.stopPropagation();
      }}
    >
      <p className="context-menu__title" aria-hidden>
        {menu.title}
      </p>
      {menu.entries.map((entry, at) =>
        entry === null ? (
          <hr key={at} />
        ) : 'choices' in entry ? (
          <div key={at} className="menu-choice" role="group" aria-label={entry.label}>
            {entry.icon ? <entry.icon size={16} aria-hidden /> : <span className="context-menu__gap" />}
            <span aria-hidden>{entry.label}</span>
            <span className="menu-choice__values" role="presentation">
              {entry.choices.map((choice) => (
                <button
                  key={choice.id}
                  type="button"
                  role="menuitemradio"
                  aria-checked={choice.on}
                  aria-label={choice.label}
                  title={choice.label}
                  onClick={() => {
                    onClose();
                    choice.run();
                  }}
                >
                  {choice.text}
                </button>
              ))}
            </span>
          </div>
        ) : (
          <ActionItem key={at} entry={entry} onClose={onClose} />
        ),
      )}
    </div>
  );
}

function ActionItem({ entry, onClose }: { entry: MenuItem; onClose: () => void }) {
  const press = usePress({
    disabled: entry.disabled,
    disabledReason: entry.disabledReason,
    onClick: () => {
      onClose();
      entry.run();
    },
  });
  return (
    <button type="button" role="menuitem" className={entry.danger ? 'danger' : undefined} {...press}>
      {entry.icon ? <entry.icon size={16} aria-hidden /> : <span className="context-menu__gap" />}
      <span>{entry.label}</span>
      {entry.hint && <kbd>{entry.hint}</kbd>}
    </button>
  );
}
