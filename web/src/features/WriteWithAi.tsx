import { Square, type LucideIcon } from 'lucide-react';
import { useRef } from 'react';
import { useKit } from '../parts/kit';

interface Props {
  label: string;
  /** What the button says while the model is at work. */
  stopLabel: string;
  icon?: LucideIcon;
  kind?: 'quiet';
  disabled?: boolean;
  writing: boolean;
  onStart: () => void;
  onStop: () => void;
}

const DOUBLE_CLICK = 400;

/** Lets a model write something. While it does, the same button stops it. */
export function WriteWithAi({ label, stopLabel, icon, kind, disabled, writing, onStart, onStop }: Props) {
  const { Button } = useKit();
  const began = useRef(-DOUBLE_CLICK);
  const press = () => {
    if (!writing) {
      began.current = performance.now();
      onStart();
      // The second click of a double click is not meant for what has just appeared under the pointer.
    } else if (performance.now() - began.current > DOUBLE_CLICK) onStop();
  };
  return (
    <Button kind={kind} icon={writing ? Square : icon} disabled={!writing && disabled} onClick={press}>
      {writing ? stopLabel : label}
    </Button>
  );
}
