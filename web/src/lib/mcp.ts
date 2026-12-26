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

export const firstAnswers = (settings: McpSetting[], known: Answers = {}): Answers =>
  Object.fromEntries(settings.map(({ id, default: usual }) => [id, known[id] ?? usual]));

/** Only what belongs to these settings and is not empty. */
export const givenAnswers = (settings: McpSetting[], answers: Answers): Answers =>
  Object.fromEntries(settings.flatMap(({ id }) => (answers[id]?.trim() ? [[id, answers[id].trim()]] : [])));

export const isComplete = (settings: McpSetting[], answers: Answers) =>
  settings.every(({ id, required }) => !required || Boolean(answers[id]?.trim()));

/** Without `https://`, which is the same for all of them. */
export const shortAddress = (url: string) => url.replace(/^https:\/\//, '').replace(/\/$/, '');
