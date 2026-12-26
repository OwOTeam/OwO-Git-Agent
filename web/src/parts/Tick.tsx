import type { ComponentPropsWithRef } from 'react';
import { refuse, useStay } from './usePress';

interface Props extends ComponentPropsWithRef<'input'> {
  type: 'checkbox' | 'radio' | 'file';
  /** Something is being saved. Until then it does nothing, and keeps the focus. */
  busy?: boolean;
}

const nothing = () => undefined;

/**
 * A box, a switch or a choice that cannot be used now and then. `disabled` on a
 * plain `<input>` would take the focus away, see `useStay`. The browser changes a
 * box before anybody can refuse, so the change is dropped as well as the click.
 */
export function Tick({ busy, disabled, onClick, onChange, onFocus, onBlur, ...rest }: Props) {
  const { refuses, attributes } = useStay({ busy, disabled, onFocus, onBlur });
  return <input {...rest} {...attributes} onClick={refuses ? refuse : onClick} onChange={refuses ? nothing : onChange} />;
}
