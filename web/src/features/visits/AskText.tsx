import { useId } from 'react';

/** Conversation text is displayed as received, with a keyboard-scrollable viewport. */
export function AskText({ label, text }: { label: string; text: string }) {
  const id = useId();
  return (
    <div className="visits__words">
      <strong id={id}>{label}</strong>
      <pre className="visits__words-text" dir="auto" role="region" aria-labelledby={id} tabIndex={0} data-copyable>{text}</pre>
    </div>
  );
}
