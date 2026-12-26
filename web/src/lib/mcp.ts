import type { Answers, McpMarketServer, McpSetting, McpWay, Runner } from '../api/mcp';

/** Where the programs come from, in the words of whoever makes them. */
export const RUNNER_PAGES: Record<Runner, { name: string; page: string }> = {
  npx: { name: 'Node.js', page: 'https://nodejs.org/en/download' },
  uvx: { name: 'uv', page: 'https://docs.astral.sh/uv/getting-started/installation/' },
  docker: { name: 'Docker', page: 'https://docs.docker.com/get-started/get-docker/' },
};

export type Place = 'all' | McpWay['kind'];

export const isAt = (server: McpMarketServer, place: Place) =>
  place === 'all' || server.ways.some((way) => way.kind === place);

/** The program that would have to be there first. */
export const lacks = (way: McpWay, missing: Runner[]) =>
  way.kind === 'program' && missing.includes(way.runner) ? way.runner : null;

/** The ways that work on this computer as it is. */
export const usable = (server: McpMarketServer, missing: Runner[]) => server.ways.filter((way) => !lacks(way, missing));

/** What an entry says about keys. Many say nothing, which is not the same as none. */
export function keysOf(way: McpWay): { kind: 'needed' | 'optional' | 'unsaid'; count: number } {
  const keys = way.settings.filter((setting) => setting.secret);
  const needed = keys.filter((setting) => setting.required).length;
  if (needed) return { kind: 'needed', count: needed };
  return { kind: keys.length ? 'optional' : 'unsaid', count: keys.length };
}

/** Fewer letters find too much. Chinese needs only one or two, and becomes an English word. */
export const isEnough = (words: string) => words.length >= 3 || /[^\p{ASCII}]/u.test(words);

/** What a field shows: the default, until somebody types or empties it. */
export const answerTo = ({ id, default: usual }: McpSetting, typed: Answers) => typed[id] ?? usual;

/** Only what was typed, and only for these settings. Without an answer the default counts, and an empty one takes it away. */
export const answersTo = (settings: McpSetting[], typed: Answers): Answers =>
  Object.fromEntries(settings.flatMap(({ id }) => (id in typed ? [[id, typed[id]!]] : [])));

export const isComplete = (settings: McpSetting[], typed: Answers) =>
  settings.every((setting) => !setting.required || Boolean(answerTo(setting, typed).trim()));

/** Without `https://`, which is the same for all of them. */
export const shortAddress = (url: string) => url.replace(/^https:\/\//, '').replace(/\/$/, '');
