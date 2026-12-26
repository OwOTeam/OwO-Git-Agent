import { useState, type ButtonHTMLAttributes, type FocusEvent, type MouseEvent } from 'react';

interface Press extends ButtonHTMLAttributes<HTMLButtonElement> {
  busy?: boolean;
}

/** Nothing of the click arrives. Enter in a field presses the button of the form, so it sends nothing either. */
const refuse = (event: MouseEvent) => {
  event.preventDefault();
  event.stopPropagation();
};

/**
 * What both interfaces put on their `<button>`. The browser takes the focus
 * away from a button that is disabled, and whoever uses the keyboard starts at
 * the top of the page again. So a button that is busy, or that has the focus
 * when there is nothing left to do, only says that it is disabled. It stays
 * where it is, and pressing it does nothing.
 */
export function usePress({ busy, disabled, onClick, onFocus, onBlur, ...rest }: Press) {
  const [focused, setFocused] = useState(false);
  const refuses = Boolean(busy || (disabled && focused));
  return {
    ...rest,
    disabled: disabled && !refuses,
    'aria-disabled': refuses || undefined,
    'aria-busy': busy || undefined,
    onClick: refuses ? refuse : onClick,
    onFocus: (event: FocusEvent<HTMLButtonElement>) => {
      setFocused(true);
      onFocus?.(event);
    },
    onBlur: (event: FocusEvent<HTMLButtonElement>) => {
      // Another program is in front, and the focus will be here again afterwards.
      if (document.activeElement !== event.currentTarget) setFocused(false);
      onBlur?.(event);
    },
  };
}
