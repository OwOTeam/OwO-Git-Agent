import { ArrowUp, LoaderCircle, Square } from 'lucide-react';
import type { ReactNode } from 'react';
import { usePress } from '../../parts/usePress';
import { WritingField } from '../WritingField';

interface Props {
  label: string;
  example: string;
  text: string;
  onText: (text: string) => void;
  /** What can be decided, on the left and on the right of the line below the words. */
  tools?: ReactNode;
  model: ReactNode;
  /** Below the box: where it works, and what somebody should know. */
  under?: ReactNode;
  /** The one round button. It stops what is going on, or it sends. */
  send: { label: string; busy: boolean; disabled?: boolean; stop?: () => void };
  onSend: () => void;
}

/** One box for what an agent should do, the same for a new task and for what is said later. */
export function TaskBox({ label, example, text, onText, tools, model, under, send, onSend }: Props) {
  const { stop } = send;
  const press = usePress({ type: stop ? 'button' : 'submit', busy: send.busy, disabled: send.disabled, onClick: stop, title: send.label });
  const Picture = send.busy ? LoaderCircle : stop ? Square : ArrowUp;
  return (
    <form
      className="task-box"
      onSubmit={(event) => {
        event.preventDefault();
        if (!stop && !send.busy && !send.disabled) onSend();
      }}
    >
      <div className="task-box__ground">
        <WritingField
          data-kept
          rows={2}
          value={text}
          aria-label={label}
          placeholder={example}
          onChange={(event) => onText(event.target.value)}
          onKeyDown={(event) => {
            // As in every other conversation: Shift and Enter begin a new line.
            if (event.key !== 'Enter' || event.shiftKey || event.nativeEvent.isComposing || event.repeat) return;
            event.preventDefault();
            event.currentTarget.form!.requestSubmit();
          }}
        />
        <div className="task-box__tools">
          <div className="chips">{tools}</div>
          <div className="task-box__end">
            {model}
            <button className="task-box__send" data-stop={stop ? '' : undefined} aria-label={send.label} {...press}>
              <Picture size={18} strokeWidth={2.25} className={send.busy ? 'spin' : undefined} aria-hidden />
            </button>
          </div>
        </div>
      </div>
      {under && <div className="task-box__under">{under}</div>}
    </form>
  );
}
