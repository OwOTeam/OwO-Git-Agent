import { useState, type ButtonHTMLAttributes, type FocusEvent, type FocusEventHandler, type MouseEvent } from 'react';

interface Press extends ButtonHTMLAttributes<HTMLButtonElement> {
  busy?: boolean;
  /** Keeps the unavailable button focusable and explains why. */
  disabledReason?: string;
}

interface Stay<T> {
  busy?: boolean;
  disabled?: boolean;
  onFocus?: FocusEventHandler<T>;
  onBlur?: FocusEventHandler<T>;
}

/** Nothing of the click arrives. Enter in a field presses the button of the form, so it sends nothing either. */
export const refuse = (event: MouseEvent) => {
  event.preventDefault();
  event.stopPropagation();
};

/**
 * The browser takes the focus away from something that is disabled, and whoever
 * uses the keyboard starts at the top of the page again. So what is busy, or has
 * the focus when there is nothing left to do, only says that it is disabled. It
 * stays where it is, and whoever uses this has to see to it that nothing happens
 * as long as it `refuses`.
 */
export function useStay<T extends HTMLElement>({ busy, disabled, onFocus, onBlur }: Stay<T>) {
  const [focused, setFocused] = useState(false);
  const refuses = Boolean(busy || (disabled && focused));
  const attributes = {
    disabled: disabled && !refuses,
    'aria-disabled': refuses || undefined,
    'aria-busy': busy || undefined,
    onFocus: (event: FocusEvent<T>) => {
      setFocused(true);
      onFocus?.(event);
    },
    onBlur: (event: FocusEvent<T>) => {
      // Another program is in front, and the focus will be here again afterwards.
      if (document.activeElement !== event.currentTarget) setFocused(false);
      onBlur?.(event);
    },
  };
  return { refuses, attributes };
}

/** What both interfaces put on their `<button>`. What is ticked or switched has [`Tick`](./Tick.tsx). */
export function usePress({ busy, disabled, disabledReason, onClick, onFocus, onBlur, ...rest }: Press) {
  const { refuses, attributes } = useStay({ busy, disabled, onFocus, onBlur });
  if (disabledReason) {
    return {
      ...rest,
      ...attributes,
      disabled: undefined,
      'aria-disabled': true,
      'aria-description': disabledReason,
      title: disabledReason,
      onClick: refuse,
    };
  }
  // A click can turn this very button into the one that sends the form, as "Stop" turns into "Send".
  // The browser looks at it afterwards, and would send what was typed in the meantime.
  const press = (event: MouseEvent<HTMLButtonElement>) => {
    if (rest.type !== 'submit') event.preventDefault();
    onClick?.(event);
  };
  return { ...rest, ...attributes, onClick: refuses ? refuse : press };
}
