import { version } from '../../package.json';

/** Set by `vite.config.ts`. */
declare const __BUILD__: string;

export const NAME = 'OwO! Git Agent';
export { version };

/** Two builds of one version are told apart by when they were made. */
export const withBuild = (build: string) => `${version} (build ${build})`;

/** For reports and comparisons: with the commit it was made from. */
export const FULL_VERSION = withBuild(__BUILD__);

/** What the window and the task switcher of the system show. */
export function windowTitle(project?: string): string {
  const [time] = __BUILD__.split('-');
  const program = `${NAME} by OwOTeam v${withBuild(time!)}`;
  return project ? `${project} - ${program}` : program;
}
