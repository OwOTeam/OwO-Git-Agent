import { rmSync } from 'node:fs';
import { join } from 'node:path';
import type { On } from './api-parts';
import { talk } from './talks';
import { expect, type Model, type Repo, type World } from './world';

/** Everything about the board: its cards, what was said and done, and what a model proposes. */
export async function useBoard(on: On, world: World, repo: Repo, model: Model) {
  await on('get', '/board');
  talk(world, repo, 'a', { title: '[WIP] Greeting', request: 'Greet everybody', reply: 'Done.\n\nNot done yet:\n- Greet in German\n' });
  talk(world, repo, 'b', { request: 'Greet nobody', rested: true });
  await on('post', '/board/scan', {}, {});
  await useTrash(on);
  await usePutAway(on, world, repo);
  const board = await on('post', '/board/cards', {}, { title: 'Greet in French', note: '', stage: 'idea' });
  const card = board.data.cards.find((item: { origin: string }) => item.origin === 'manual').id;
  await on('put', '/board/cards/{card}', { card }, { title: 'Greet in French', note: 'later', stage: 'planned' });
  await on('get', '/board/lookup', { text: 'greet everybody in German' });
  await useMarks(on, card);
  await useClaims(on, card);
  await useWork(on);
  await useNames(on, model);
  model.reply = JSON.stringify({ overview: 'o', cards: [{ title: 't', note: 'n', stage: 'doing', conversations: [1], replaces: [1] }] });
  await on('post', '/assist/board', {}, { language: 'en' });
  model.reply = 'ok';
  await on('delete', '/board/summary');
  await useLists(on, repo);
  await on('delete', '/board/cards/{card}', { card });
  await on('post', '/board/cards/{card}/restore', { card });
}

/** Titles by a model: what they cost, what it proposes, and what the user takes. */
async function useNames(on: On, model: Model) {
  const open = (await on('get', '/board')).data.cards.find((item: { origin: string }) => item.origin === 'leftover');
  const picked = { cards: [open.id], language: 'en' };
  expect((await on('post', '/board/names/preview', {}, picked)).data).toMatchObject({ local: true, cards: 1, cost: 0 });
  model.reply = JSON.stringify({ names: [{ card: 1, title: 'German greeting', note: 'Only English so far' }] });
  await on('post', '/assist/names', {}, picked);
  const names = [{ card: open.id, title: 'German greeting', note: '' }];
  const named = (await on('put', '/board/names', {}, { names })).data.cards.find((item: { id: string }) => item.id === open.id);
  expect(named).toMatchObject({ title: 'German greeting', renamed: true, edited: false });
}

/** Conversation `b` got no answer: back on the board, into the trash again, and deleted. */
async function useTrash(on: On) {
  const silent = { talks: ['b'] };
  expect((await on('put', '/board/trash', {}, { ...silent, back: true })).data.trash).toEqual([]);
  expect((await on('put', '/board/trash', {}, { ...silent, back: false })).data.trash).toMatchObject([{ talk: 'b', cause: 'unanswered', alone: false }]);
  // It is news until the user has heard of it. Whoever put it back has heard of it already.
  expect((await on('put', '/board/trash/told', {}, silent)).data).toMatchObject({ trash_news: { talks: [], bytes: 0 } });
  const plan = (await on('post', '/board/trash/preview', {}, silent)).data;
  expect(plan).toMatchObject([{ talk: 'b', pieces: 1, refused: null, files_stay: false, beginning_of: [] }]);
  const emptied = await on('post', '/board/trash/delete', {}, { talks: [{ talk: 'b', bytes: plan[0].bytes, beginning_of: [] }] });
  expect(emptied.data).toMatchObject({ board: { trash: [] }, talks: [{ talk: 'b', refused: null }] });
}

/** Conversation `c` is over: into the archive and out of it, then into the trash, back, and deleted. */
async function usePutAway(on: On, world: World, repo: Repo) {
  talk(world, repo, 'c', { title: 'Wave', request: 'Wave at everybody', reply: 'Done.', rested: true });
  await on('post', '/board/scan', {}, {});
  const talks = ['c'];
  expect((await on('get', '/board/archive')).data).toEqual([]);
  const archived = (await on('put', '/board/archive', {}, { talks, archived: true })).data;
  expect(archived).toMatchObject([{ agent: 'claude', talk: 'c', title: 'Wave', by: 'user' }]);
  expect((await on('post', '/board/trash/move', {}, { talks })).data).toMatchObject({ code: '30871_talk_archived' });
  expect((await on('put', '/board/archive', {}, { talks, archived: false })).data).toEqual([]);
  const moved = (await on('post', '/board/trash/move', {}, { talks })).data;
  expect(moved.trash).toMatchObject([{ talk: 'c', cause: 'moved' }]);
  expect(moved).toMatchObject({ trash_news: { talks: [] }, returned: [] });
  expect((await on('put', '/board/trash', {}, { talks, back: true })).data.trash).toEqual([]);
  // The others are counted later, so this one goes for good.
  await on('post', '/board/trash/move', {}, { talks });
  const [plan] = (await on('post', '/board/trash/preview', {}, { talks })).data;
  const gone = (await on('post', '/board/trash/delete', {}, { talks: [{ talk: 'c', bytes: plan.bytes }] })).data;
  expect(gone).toMatchObject({ board: { trash: [] }, talks: [{ talk: 'c', refused: null }] });
}

/** Tasks in files of the project: ticking them, writing new ones, and committing only that file. */
async function useLists(on: On, repo: Repo) {
  repo.write('TODO.md', '- [ ] Write the manual\n');
  const planned = (await on('post', '/board/scan', {}, { files: { 'TODO.md': true } })).data;
  expect(planned.files).toContainEqual({ path: 'TODO.md', used: true });
  const box = planned.cards.find((item: { origin: string }) => item.origin === 'file');
  expect(box).toMatchObject({ title: 'Write the manual', file: { path: 'TODO.md', line: 1 }, stage: 'planned' });
  const { line } = box;
  const change = (await on('post', '/board/lines/labels/preview', {}, { line, labels: ['!api'] })).data;
  expect(change).toMatchObject({ line: { line: 1, text: '- [ ] Write the manual' }, new: '- [ ] [!api] Write the manual' });
  const labelled = (await on('put', '/board/lines/labels', {}, { line, labels: ['!api'] })).data;
  // What the user saw before is not there any more.
  expect((await on('put', '/board/lines/tick', {}, { line, ticked: true })).data).toMatchObject({ code: '30207_file_changed' });
  const back = (await on('put', '/board/lines/labels', {}, { line: labelled.line, labels: [] })).data;
  const ticked = (await on('put', '/board/lines/tick', {}, { line: back.line, ticked: true })).data;
  expect(repo.read('TODO.md')).toBe('- [x] Write the manual\n');

  const wish = { path: 'TODO.md', title: 'Greet in Latin', stage: 'doing' };
  const plan = (await on('post', '/board/tasks/preview', {}, wish)).data;
  expect(plan).toMatchObject({ path: 'TODO.md', line: 2, lines: ['- [ ] Greet in Latin'], same: [] });
  expect(plan.pending).toHaveLength(1);
  expect((await on('post', '/board/tasks', {}, wish)).data.code).toBe('30207_file_changed');
  const written = (await on('post', '/board/tasks', {}, { ...wish, seen: plan.seen })).data;
  expect(written).toMatchObject({ path: 'TODO.md', cards: [expect.any(String)] });
  const { seen } = (await on('post', '/board/tasks/preview', {}, wish)).data;
  expect((await on('post', '/board/tasks', {}, { ...wish, seen })).data.code).toBe('30821_task_known');
  expect((await on('get', '/readers')).data).toBe('local');
  const commit = { path: 'TODO.md', message: 'docs: tasks' };
  const forecast = (await on('post', '/forecast', {}, { does: 'commit_file', ...commit })).data;
  await on('post', '/secrets/check', {}, { before: 'commit_file', path: 'TODO.md' });
  await on('post', '/board/files/commit', {}, commit, { 'x-rehearsed': forecast.seen });
  expect(repo.git('show', '--format=%s', '--name-only').split(/\s+/)).toEqual(['docs:', 'tasks', 'TODO.md']);
  // The rest of the test goes on as if nothing had happened.
  repo.git('reset', '-q', '--soft', 'HEAD~1');
  repo.git('rm', '-q', '--cached', 'TODO.md');
  rmSync(join(repo.path, 'TODO.md'));
  const gone = await on('put', '/board/lines/tick', {}, { line: ticked.line, ticked: false });
  expect(gone.data).toMatchObject({ code: '30207_file_changed' });
}

/** Labels, importance, the order of the cards, and what was said in conversations. */
async function useMarks(on: On, card: string) {
  type Found = { id: string; labels: string[]; weight: number };
  const marked = (board: { cards: Found[] }) => board.cards.find(({ id }) => id === card)!;
  const labels = ['!!api', 'later'];
  // The second one stands for a column.
  expect(marked((await on('put', '/board/cards/{card}/labels', { card }, { labels })).data)).toMatchObject({ labels: ['!!api'], weight: 2 });
  expect(marked((await on('put', '/board/cards/{card}/weight', { card }, { weight: 3 })).data)).toMatchObject({ weight: 3 });
  const { cards } = (await on('put', '/board/order', {}, { rule: 'recent' })).data;
  const other = cards.find(({ id }: Found) => id !== card).id;
  const placed = (await on('put', '/board/cards/{card}/place', { card }, { stage: 'planned', before: other })).data;
  expect(placed.order.rule).toBe('mine');
  expect((await on('get', '/board/mentions', { words: 'greet everybody' })).data).toContainEqual({ card: expect.any(String), quote: 'Greet everybody' });
}

/** Who works on a card: a conversation that was read, and nobody else. */
async function useClaims(on: On, card: string) {
  const [known] = (await on('get', '/board/talks')).data;
  expect(known).toMatchObject({ agent: 'claude', talk: 'a', title: '[WIP] Greeting' });
  const claim = (talk: string, claimed: boolean) => on('put', '/board/cards/{card}/claim', { card }, { agent: 'claude', talk, claimed });
  const workers = (board: { cards: { id: string; workers: unknown[] }[] }) => board.cards.find(({ id }) => id === card)!.workers;
  expect(workers((await claim('a', true)).data)).toMatchObject([{ talk: 'a', model: null, claimed: true }]);
  expect((await claim('x', true)).data).toMatchObject({ code: '20451_unknown_talk' });
  expect(workers((await claim('a', false)).data)).toEqual([]);
}

/** What was done in a conversation that was read. */
async function useWork(on: On) {
  const work = (await on('get', '/board/work', { lately: 'all' })).data;
  const a = work.actors.find(({ id }: { id: string }) => id === 'a');
  expect(a).toMatchObject({ agent: 'claude', title: '[WIP] Greeting', presence: 'quiet', going: false });
  // The conversation does not say what it used.
  expect(a.totals).toMatchObject({ spent: null, cost: null });
  await on('get', '/board/timeline', { lately: 'all' });
  const since = new Date(Date.now() - 30 * 24 * 3_600_000).toISOString();
  // It is older than the week that the desks know. `desks.spec` compares answers with somebody in them.
  expect((await on('get', '/board/desks', { since })).data).toEqual({ project: expect.any(String), desks: [], events: [], needs: [], followed: false });
  expect((await on('get', '/board/desks/{agent}/{actor}', { agent: 'claude', actor: 'a', since })).data).toMatchObject({ code: '20451_unknown_talk' });
  const page = (await on('get', '/board/work/{agent}/{actor}', { agent: 'claude', actor: 'a', limit: '5' })).data;
  expect(page.goal).toBe('Greet everybody');
  expect(page.acts.map(({ kind }: { kind: string }) => kind)).toEqual(['asked', 'answered']);
}
