/**
 * What to change about something that several windows can save: some fields, or
 * a function that looks at the newest value first. The latter is for a field
 * with parts of its own, or the parts of others would be lost.
 */
export type Change<T> = Partial<T> | ((newest: T) => Partial<T>);

export const changed = <T extends object>(newest: T, change: Change<T>): T => ({
  ...newest,
  ...(typeof change === 'function' ? change(newest) : change),
});
