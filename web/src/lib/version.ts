import { version } from '../../package.json';

export const NAME = 'OwO! Git Agent';
export { version };

/** What the window and the task switcher of the system show. */
export function windowTitle(project?: string): string {
  const program = `${NAME} by OwOTeam (v${version})`;
  return project ? `${project} - ${program}` : program;
}
