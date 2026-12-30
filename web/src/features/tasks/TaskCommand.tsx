import type { CommandDisplay, CommandOutput } from '../../api/taskTypes';
import { useI18n } from '../../i18n';
import { useKit } from '../../parts/kit';
import { Command } from '../code';

/** All of it, for whoever decides: the script, and what starts it with every option. */
export function TaskCommand({ text, display }: { text: string; display?: CommandDisplay }) {
  const { names } = useKit();
  if (!display) return <Command text={text} />;
  return (
    <span className="task-command">
      <span className={`task-command__launcher ${names.muted}`}>
        <span>{display.shell}</span>
        <span data-copyable>{display.launcher}</span>
      </span>
      <span className="task-command__script" data-copyable><Command text={display.script} /></span>
    </span>
  );
}

export function TaskOutput({ text, stderr }: CommandOutput) {
  const { t } = useI18n();
  const { Disclose, names } = useKit();
  return (
    <Disclose summary={t(stderr ? 'task.error_output' : 'check.output')}>
      <pre className={names.raw}>{text}</pre>
    </Disclose>
  );
}
