import { codename, version } from '../../package.json';

/** Set by `vite.config.ts`. */
declare const __BUILD__: string;

export const NAME = 'OwO! Git Agent';
/** Every download from GitHub is this one. It must not be used commercially. */
export const EDITION = 'Community';
export const SHOWN_NAME = `${NAME} (${EDITION})`;
export { version };
export const build = __BUILD__;

/** For reports and comparisons: with its code name and the commit it was made from. */
export const FULL_VERSION = `${version} ${codename} (build ${__BUILD__})`;

/** What the window and the task switcher of the system show. */
export function windowTitle(project?: string): string {
  const [time] = __BUILD__.split('-');
  // Two builds of one version are told apart by when they were made.
  const program = `${SHOWN_NAME} by OwOTeam v${version} (build ${time})`;
  return project ? `${project} - ${program}` : program;
}
