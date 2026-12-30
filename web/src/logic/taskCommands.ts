import type { CommandDisplay, CommandOutput, Task } from '../api/taskTypes';

export const isCommandTool = (name: string) => ['command', 'Bash', 'PowerShell'].includes(name);

interface CommandDetails {
  display?: CommandDisplay;
  output?: CommandOutput;
}

/** A tool and its permission request are separate steps, even when they share an ID. */
export function taskCommandDetails(task: Pick<Task, 'steps' | 'command_displays' | 'command_outputs'>, at: number): CommandDetails {
  const step = task.steps[at];
  if ((step?.kind !== 'tool' && step?.kind !== 'request') || !isCommandTool(step.name)) return {};
  return {
    display: task.command_displays?.[at],
    output: step.kind === 'tool' ? task.command_outputs?.[at] : undefined,
  };
}
