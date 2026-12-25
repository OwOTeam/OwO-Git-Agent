import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Client, Method } from './client';
import { rule, type HubRules } from './hub-rules';
import { expect, type Model, type Repo, type World } from './world';

export type On = (method: Method, path: string, values?: Record<string, string>, body?: unknown, headers?: object) => ReturnType<Client['call']>;

/** Questions in several rounds, servers with tools, and the account of ChatGPT. */
export async function useHelpers(api: Client, on: On, id: string, model: Model) {
  const line = `python3 '${join(import.meta.dirname, '../../crates/engine/tests/agents/mcp')}' new`;
  const server = { name: 'Weather', reach: { kind: 'program', line }, on: true, allowed: [], secret: 'SECRET_WORD=x' };
  const added = (await api.call('post', '/mcp-servers', {}, server)).data;
  expect((await api.call('post', '/mcp-servers/{server}/test', { server: added.id })).data).toHaveLength(2);
  model.rounds = [
    [{ name: 'find_files', input: {} }, { name: 'mcp_Weather_weather_now', input: { city: 'Rome' } }],
    [{ name: 'propose_git', input: { args: ['tag', 'seen'] } }],
  ];
  const kinds: unknown[] = [];
  const answer = await api.call('post', '/projects/{id}/assist/chat', { id }, { text: 'Look', language: 'en' }, {}, async (line) => {
    kinds.push(line.type);
    if (line.type === 'asks') await api.call('post', '/chat-questions/{question}', { question: String(line.id) }, { consent: 'once' });
  });
  expect(kinds.filter((kind) => kind === 'asks')).toHaveLength(2);
  expect(kinds).toContain('changed');
  expect(answer.data.result.used).toHaveLength(3);
  const late = await api.call('post', '/chat-questions/{question}', { question: 'gone' }, { consent: 'no' });
  expect(late.data.code).toBe('30117_git_outdated_view');
  await on('get', '/chats/{chat}', { chat: answer.data.result.chat.id });
  await api.call('put', '/mcp-servers/{server}', { server: added.id }, { ...server, on: false, secret: null });
  expect((await api.call('get', '/mcp-servers')).data).toMatchObject([{ name: 'Weather', on: false, has_secret: true }]);
  await api.call('delete', '/mcp-servers/{server}', { server: added.id });

  model.reply = 'new';
  const lines = { path: 'greeting.txt', before: 'a\n', text: 'old\n', after: 'b\n', wish: 'Make it new' };
  expect((await on('post', '/assist/rewrite', {}, lines)).data.result.text).toBe('new\n');

  // Nobody is there to sign in with. The browser tests have a stand-in.
  expect((await api.call('post', '/chatgpt/sign-in', {}, {})).data.code).toBe('40207_ai_unreachable');
  await api.call('delete', '/chatgpt/sign-in');
  expect((await api.call('get', '/chatgpt')).data).toMatchObject({ signed_in: false, url: null });
  expect((await api.call('delete', '/chatgpt')).data).toEqual({ everywhere: true });
}

/** A task from its beginning to its end, and what belongs to agents. */
export async function useTasks(api: Client, on: On, id: string) {
  const project = (await api.call('get', '/projects')).data.projects.find((item: { id: string }) => item.id === id);
  await api.call('put', '/projects/{id}', { id }, { ...project, agent_policy: 'allow' });
  const begin = async (text: string) => {
    const body = { agent: 'codex', permission: 'manual', tree: false, push: false, model: null, text, check: { command: 'true', rounds: 0 } };
    return (await on('post', '/tasks', {}, body)).data.id as string;
  };
  const until = async (task: string, state: string) => {
    for (;;) {
      const now = (await on('get', '/tasks/{task}', { task })).data;
      if (now.state === state) return now;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
  };
  const task = await begin('write a file');
  const asking = await until(task, 'asking');
  const request = asking.steps.at(-1).id;
  await on('post', '/tasks/{task}/answer', { task }, { request, allow: true });
  await until(task, 'ready');
  const changes = await on('get', '/tasks/{task}/changes', { task });
  await on('get', '/tasks/{task}/diff', { task, now: changes.data.now, path: changes.data.files[0].path });
  await on('post', '/tasks/{task}/say', { task }, { text: 'wait for me' });
  await on('post', '/tasks/{task}/stop', { task });
  await until(task, 'stopped');
  await on('get', '/tasks/{task}/repositories', { task });
  expect((await on('get', '/tasks/{task}/submodules', { task })).data).toEqual([]);
  await on('post', '/tasks/{task}/discard', { task }, { repositories: [], submodules: [] });
  await on('delete', '/tasks/{task}', { task });
  const second = await begin('make something');
  await until(second, 'ready');
  await on('post', '/tasks/{task}/accept', { task: second }, {});
  await on('get', '/tasks');
  await api.call('get', '/plans', { refresh: 'true' });
  await api.call('put', '/plans/{agent}', { agent: 'codex' }, { watched: true, threshold: 10 });
  await api.call('get', '/agents/tools');
  await api.call('put', '/agents/{agent}/tools', { agent: 'codex' });
  await api.call('delete', '/agents/{agent}/tools', { agent: 'codex' });
  const usage = await api.call('get', '/usage', { days: '7', offset: '0', agents: 'true' });
  await api.call('get', '/usage/day', { day: usage.data.to, offset: '0', agents: 'true' });
  const tools = await api.call('post', '/mcp', {}, { jsonrpc: '2.0', id: 1, method: 'tools/list' });
  expect(tools.data.result.tools.length).toBeGreaterThan(3);
  // Only the agent of a running task may ask, and this is the token of the page.
  const wish = { args: ['commit'], folder: '/', input: '', editor: false };
  expect((await api.call('post', '/git-wishes', {}, wish)).data).toMatchObject({ code: '10001_signed_out' });
}

/** The line of heavy work. What waits in it is typed in a terminal. */
export async function useQueue(api: Client, world: World, repo: Repo) {
  const make = world.tool('make');
  const until = async (count: number) => {
    for (;;) {
      const { data } = await api.call('get', '/queue');
      if (data.entries.length === count) return data;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
  };
  const first = world.queue(repo, 'make', 'one');
  await until(1);
  const second = world.queue(repo, 'make', 'two');
  const { entries } = await until(2);
  expect(entries).toMatchObject([
    { command: 'make one', state: 'running', who: 'terminal', project: 'shop' },
    { command: 'make two', state: 'waiting', ahead: 1, ran: null },
  ]);
  const number = String(entries[1].id);
  await api.call('post', '/queue/{number}/jump', { number });
  await api.call('post', '/queue/{number}/cancel', { number });
  expect(await second).toBe(125);
  const gone = await api.call('post', '/queue/{number}/jump', { number });
  expect(gone.data.code).toBe('20950_queue_gone');
  await api.call('put', '/queue', {}, { paused: true, places: 2 });
  expect((await api.call('get', '/queue')).data).toMatchObject({ paused: true, places: 2 });
  expect((await api.call('put', '/queue', {}, { paused: false, places: 0 })).status).toBe(400);
  await api.call('put', '/queue', {}, { paused: false, places: 1 });
  make.end();
  expect(await first).toBe(0);
}

/** The skill that comes with the program, for one project and for all. */
export async function useSkillPack(api: Client, project: string) {
  const folders = ['.claude/skills'];
  const pack = await api.call('get', '/skill-pack', { project });
  expect(pack.data.project).toMatchObject([{ folder: '.claude/skills', state: 'missing', linked: false }]);
  await api.call('post', '/skill-pack/check', { project });
  await api.call('put', '/skill-pack', { project }, { folders });
  await api.call('put', '/skill-pack', {}, { folders });
  expect((await api.call('get', '/skill-pack', { project })).data.user[0]).toMatchObject({ state: 'current', linked: true });
  await api.call('post', '/skill-pack/remove', {}, { folders });
  await api.call('post', '/skill-pack/remove', { project }, { folders });
}

/** Rules are tried, written and explained, and a file is taken out of Git. */
export async function useIgnoreRules(on: On, repo: Repo) {
  repo.write('secret.env', '1\n');
  const [choice] = (await on('get', '/ignore/choices', { path: 'secret.env' })).data;
  const rule = { place: choice.place, path: choice.path };
  const tried = await on('post', '/ignore/trial', {}, { ...rule, text: choice.rules[0].text });
  expect(tried.data).toEqual({ more: { paths: ['secret.env'], count: 1 }, less: { paths: [], count: 0 }, kept: { paths: [], count: 0 } });
  const change = { ...rule, old: choice.text, new: choice.rules[0].text };
  repo.write('built/deep/one.js', '1\n');
  const [around] = (await on('get', '/ignore/choices', { path: 'built/deep/' })).data;
  expect(around.rules).toMatchObject([
    { scope: 'folder', folder: 'built/', rule: '/built/' },
    { scope: 'folder', folder: 'built/deep/', rule: '/built/deep/' },
  ]);
  await on('put', '/ignore', {}, change);
  // The view that this came from is old now.
  expect((await on('put', '/ignore', {}, { ...change, new: 'x' })).data).toMatchObject({ code: '30207_file_changed' });
  expect((await on('get', '/ignore')).data.files[0]).toMatchObject({ ...rule, text: choice.rules[0].text });
  expect((await on('get', '/ignore/files')).data).toEqual({ paths: ['secret.env'], more: false });
  expect((await on('get', '/ignore/reason', { path: 'secret.env' })).data.reason).toMatchObject({ rule: '/secret.env', line: 1 });
  expect((await on('get', '/ignore/reason', { path: 'kept.txt' })).data).toEqual({ reason: null });
  const untracked = await on('post', '/ignore/untrack', {}, { paths: ['kept.txt'], dry: true });
  expect(untracked.data).toMatchObject({ code: '30117_git_outdated_view' });
}

/** Everything about folders: other ones of the repository, repositories inside, and one without Git. */
export async function useFolders(on: On, api: Client, repo: Repo, bare: string) {
  await useTrees(on, api, repo);
  await useSubmodules(on, repo);
  await useTakeover(api, bare);
}

/** A folder without Git, on the way to its first commit. */
async function useTakeover(api: Client, folder: string) {
  mkdirSync(join(folder, 'node_modules/one'), { recursive: true });
  writeFileSync(join(folder, 'node_modules/one/index.js'), '1\n');
  writeFileSync(join(folder, 'package.json'), '{}\n');
  const look = await api.call('post', '/takeover/look', {}, { folder });
  expect(look.data).toEqual({ path: folder, obstacle: null, branch: 'main' });
  const project = (await api.call('post', '/takeover', {}, { folder, branch: 'trunk' })).data;
  const first = await api.call('get', '/projects/{id}/first-commit', { id: project.id });
  expect(first.data).toMatchObject({ files: 2, rules: '', suggestions: [{ name: 'node_modules/', files: 1 }] });
  const again = await api.call('post', '/takeover', {}, { folder, branch: 'trunk' });
  expect(again.data).toMatchObject({ code: '30840_takeover_known' });
  expect((await api.call('post', '/takeover/look', {}, { folder })).data.obstacle).toMatchObject({ repositories: [folder] });
  await api.call('delete', '/projects/{id}', { id: project.id });
}

/** Another folder of the repository: made, looked at, locked, and deleted. */
async function useTrees(on: On, api: Client, repo: Repo) {
  repo.git('branch', 'apart');
  const { folder } = (await on('get', '/trees/suggestion', { branch: 'apart' })).data;
  const start = { of: 'branch', name: 'apart', remote: false };
  const { id: tree } = (await on('post', '/trees', {}, { folder, start })).data;
  expect((await on('post', '/trees', {}, { folder, start })).data).toMatchObject({ code: '30847_tree_folder_taken' });
  const { projects, trees } = (await api.call('get', '/projects')).data;
  expect(projects.some((project: { id: string }) => project.id === tree)).toBe(false);
  expect(trees).toMatchObject([{ parent: projects[0].id, project: { id: tree, path: folder }, branch: 'apart', task: false }]);
  const branches = (await on('get', '/branches')).data;
  expect(branches.find((branch: { name: string }) => branch.name === 'apart').elsewhere).toEqual({ id: tree, path: folder, missing: false });
  expect((await on('get', '/trees')).data).toMatchObject([{ main: true, changed: 0 }, { id: tree, locked: null, task: null }]);
  await on('get', '/trees/{tree}/size', { tree });
  await on('put', '/trees/{tree}/lock', { tree }, { reason: '' });
  expect((await on('get', '/trees/{tree}/farewell', { tree })).data).toMatchObject({ code: '30852_tree_locked' });
  await on('put', '/trees/{tree}/lock', { tree }, { reason: null });
  const { seen } = (await on('get', '/trees/{tree}/farewell', { tree })).data;
  await on('post', '/trees/{tree}/delete', { tree }, {}, { 'x-rehearsed': seen });
  const oblivion = (await on('post', '/trees/forget/look', {}, { trees: [] })).data;
  expect(oblivion).toMatchObject({ trees: [], submodules: [] });
  await on('post', '/trees/forget', {}, { trees: [] }, { 'x-rehearsed': oblivion.seen });
  repo.git('branch', '-D', 'apart');
}

/** Without a server, so only what needs none, and how the rest is refused. */
async function editSubmodules(on: On, commit: string) {
  const path = 'icons';
  const url = 'https://example.com/ann/icons.git';
  const program = await on('post', '/submodules/address/look', {}, { url: 'ext::touch x' });
  expect(program.data).toEqual({ address: null, written: null, elsewhere: false, problem: 'program' });
  const look = await on('post', '/submodules/address/look', {}, { url, path });
  expect(look.data).toMatchObject({ address: { url, host: 'example.com', encrypted: true }, problem: null });
  await on('put', '/submodules/address', {}, { path, url, seen: url });
  expect((await on('get', '/submodules')).data).toMatchObject([{ path, declared: url }]);

  const other = await on('post', '/submodules/add', {}, { url, seen: 'https://example.org/x.git', path: 'more', branch: null });
  expect(other.data).toMatchObject({ code: '30147_git_state_changed' });
  // It is not downloaded, so nothing can be newer.
  expect((await on('post', '/submodules/newest', {}, { path, url })).data).toMatchObject({ code: '30147_git_state_changed' });
  const advance = await on('post', '/submodules/advance', {}, { path, from: commit, to: commit });
  expect(advance.data).toMatchObject({ code: '30147_git_state_changed' });

  const { seen, ...rest } = (await on('get', '/submodules/farewell', { path })).data;
  expect(rest).toEqual({ changes: [], ignored: [], more_ignored: false, unpushed: 0 });
  const late = await on('post', '/submodules/remove', {}, { path }, { 'x-rehearsed': 'another' });
  expect(late.data).toMatchObject({ code: '30147_git_state_changed' });
  await on('post', '/submodules/remove', {}, { path }, { 'x-rehearsed': seen });
  expect((await on('get', '/submodules')).data).toEqual([]);
}

/** A submodule that is only recorded: listed, refused, and kept from going back. */
async function useSubmodules(on: On, repo: Repo) {
  const [first, last] = [repo.git('rev-parse', 'HEAD~1'), repo.git('rev-parse', 'HEAD')];
  const note = (commit: string) => repo.git('update-index', '--add', '--cacheinfo', `160000,${commit},icons`);
  repo.write('.gitmodules', '[submodule "icons"]\n\tpath = icons\n\turl = /srv/icons.git\n');
  mkdirSync(join(repo.path, 'icons'));
  repo.git('add', '.gitmodules');
  note(first);
  repo.git('-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'feat: icons');
  expect((await on('get', '/status')).data.submodules).toBe(true);
  const [icons] = (await on('get', '/submodules')).data;
  expect(icons).toMatchObject({ path: 'icons', standing: { is: 'missing' }, noted: first, problem: 'local' });
  const closed = await on('post', '/submodules/open', {}, { path: 'icons' });
  expect(closed.data).toMatchObject({ code: '20404_folder_missing' });
  const wanted = { path: 'icons', commit: first, url: null };
  const refused = await on('post', '/submodules/update', {}, { submodules: [wanted] });
  expect(refused.data).toMatchObject([{ path: 'icons', error: 'submodule_refused', detail: 'local' }]);
  const old = await on('post', '/submodules/update', {}, { submodules: [{ ...wanted, commit: last }] });
  expect(old.data).toMatchObject({ code: '30147_git_state_changed' });

  // Without the submodule, nobody can tell whether the other commit is newer.
  note(last);
  const [turn] = (await on('get', '/submodules/turns')).data;
  expect(turn).toMatchObject({ path: 'icons', from: first, to: last, standing: { is: 'unknown' } });
  expect((await on('post', '/commits', {}, { message: 'x' })).data).toMatchObject({ code: '30859_submodule_goes_back' });
  const diff = await on('get', '/diff', { path: 'icons', staged: 'true' });
  expect(diff.data.submodule).toEqual({ path: 'icons', from: first, to: last });
  const walk = await on('get', '/submodules/commits', { path: 'icons', from: first, to: last });
  expect(walk.data).toEqual({ standing: { is: 'unknown' }, more: [], gone: [] });
  await on('post', '/commits', {}, { message: 'chore: newer icons', accepted: [turn.id] });
  await editSubmodules(on, first);
  repo.git('-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'chore: no icons');
}

/** What looks like a password stops a commit, until somebody says it is none. */
export async function useSecretCheck(on: On, repo: Repo) {
  repo.write('app.ini', 'password = never-log-this-password\n');
  repo.git('add', 'app.ini');
  const screened = await on('post', '/secrets/check', {}, { before: 'commit' });
  expect(JSON.stringify(screened.data)).not.toContain('never-log-this-password');
  const [{ id: secret, path, kind }] = screened.data.findings;
  expect((await on('post', '/commits', {}, { message: 'x' })).data).toMatchObject({ code: '30801_secrets_found' });
  await on('post', '/secrets/marks', {}, { marks: [{ id: secret, path, kind }] });
  expect((await on('get', '/secrets/marks')).data).toMatchObject([{ id: secret, path: 'app.ini' }]);
  await on('post', '/secrets/marks/remove', {}, { ids: [secret] });
  expect((await on('post', '/secrets/check', {}, { before: 'commit' })).data.findings).toHaveLength(1);
  repo.git('rm', '-q', '-f', 'app.ini');
  await on('get', '/secrets/hook');
  expect((await on('put', '/secrets/hook', {}, { on: true })).data.state).toBe('on');
  expect((await on('put', '/secrets/hook', {}, { on: false })).data.state).toBe('off');
}

/** Secrets in the history: found, taken as a message, and answered. */
export async function useLeaks(on: On, api: Client, repo: Repo) {
  const token = `ghp_${'q7Rt2mZx9KpLw4VbN8sYc3HdF6gJ5TkP1aQe'}`;
  repo.git('switch', '-q', '-c', 'leaky');
  repo.write('key.txt', `${token}\n`);
  repo.git('add', 'key.txt');
  repo.git('-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'feat: key');
  repo.git('push', '-q', 'origin', 'leaky');
  repo.git('switch', '-q', '-');
  await api.call('post', '/leaks/check');
  await on('post', '/leaks/check');
  await expect.poll(async () => (await on('get', '/leaks')).data).toMatchObject({ busy: false, progress: null, failure: null });
  const { data } = await on('get', '/leaks');
  expect(JSON.stringify(data)).not.toContain(token.slice(4));
  const leak = data.leaks.find((one: { certain: boolean }) => one.certain);
  expect(leak).toMatchObject({ service: 'GitHub', answer: 'open', still_there: false });
  const alarms = await api.call('post', '/leaks/alarms', {}, { language: 'en' });
  expect(alarms.data).toHaveLength(1);
  await on('put', '/leaks/{leak}', { leak: leak.id }, { answer: 'replaced' });
  expect((await on('put', '/leaks/{leak}', { leak: 'x' }, { answer: 'open' })).data).toMatchObject({ code: '30804_leak_not_found' });
  await on('get', '/github/protection');
}

/** What an operation will do, and that nothing else is carried out. */
export async function useForecast(on: On, repo: Repo) {
  const plan = { does: 'switch', name: 'main' };
  const look = async (body: object) => (await on('post', '/forecast', {}, body)).data;
  const { seen, nothing, rehearsal } = await look(plan);
  expect(nothing).toBe(false);
  expect(rehearsal).toMatchObject({ before: { branch: 'topic' }, after: { branch: 'main' }, fails: null });
  repo.write('late.txt', '1\n');
  const late = await on('post', '/branches/switch', {}, { name: 'main' }, { 'x-rehearsed': seen });
  expect([late.status, late.data.code]).toEqual([409, '30147_git_state_changed']);
  rmSync(join(repo.path, 'late.txt'));
  expect(repo.git('branch', '--show-current')).toBe('topic');
  expect((await look({ does: 'switch', name: 'topic' })).nothing).toBe(true);
  expect((await on('post', '/forecast', {}, { does: 'dance' })).status).toBe(400);
}

/** What GitHub demands of a branch, from both kinds of protection. */
export async function useBranchRules(on: On, rules: HubRules) {
  rules.active = [
    rule('non_fast_forward'),
    rule('pull_request', { required_approving_review_count: 1, allowed_merge_methods: ['squash'], required_review_thread_resolution: true }),
    rule('required_status_checks', { required_status_checks: [{ context: 'build' }], strict_required_status_checks_policy: true }, 9),
    rule('commit_message_pattern', { operator: 'starts_with', pattern: 'feat', negate: false }),
    rule('max_file_size', { max_file_size: 5 }),
    rule('future_rule', { minutes: 5 }),
  ];
  rules.resting = [{ id: 8, name: 'Later', enforcement: 'disabled' }];
  rules.older.refUpdateRule = { pattern: 'main', allowsForcePushes: false, allowsDeletions: false, viewerCanPush: true };
  rules.protected = ['main'];
  const { data } = await on('get', '/github/branch-rules', { branch: 'main' });
  expect(data.sets.map((set: { name: string }) => set.name)).toEqual(['Keep main safe', 'Rules of the club']);
  expect(data.sets[0].rules.at(-1)).toEqual({ kind: 'unknown', name: 'future_rule', exception: 'never' });
  expect(data).toMatchObject({ older: { sight: 'part' }, resting: [{ name: 'Later', rest: 'off' }] });
  const held = (await on('get', '/github/pulls/{number}/rules', { number: '12' })).data;
  expect(held).toMatchObject({ branch: 'main', told: 'part' });
  expect(held.obstacles[0]).toMatchObject({ verdict: 'blocked', set: 'Rules of the club', rule: { kind: 'checks', names: ['build'] } });
  expect(held.obstacles).toHaveLength(5);
  await on('get', '/integrate/rules', { source: 'main' });
  expect((await on('get', '/github/protected-branches')).data).toEqual({ remote: 'origin', branches: ['main'], more: false });
}

/** Titles by a model: what they cost, what it proposes, and what the user takes. */
export async function useNames(on: On, model: Model) {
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
export async function useTrash(on: On) {
  const silent = { talks: ['b'] };
  expect((await on('put', '/board/trash', {}, { ...silent, back: true })).data.trash).toEqual([]);
  expect((await on('put', '/board/trash', {}, { ...silent, back: false })).data.trash).toMatchObject([{ talk: 'b', cause: 'unanswered' }]);
  const plan = (await on('post', '/board/trash/preview', {}, silent)).data;
  expect(plan).toMatchObject([{ talk: 'b', refused: null, files_stay: false }]);
  const emptied = await on('post', '/board/trash/delete', {}, { talks: [{ talk: 'b', bytes: plan[0].bytes }] });
  expect(emptied.data).toMatchObject({ board: { trash: [] }, talks: [{ talk: 'b', refused: null }] });
}

/** Tasks in files of the project: ticking them, writing new ones, and committing only that file. */
export async function useLists(on: On, repo: Repo) {
  repo.write('TODO.md', '- [ ] Write the manual\n');
  const planned = (await on('post', '/board/scan', {}, { files: { 'TODO.md': true } })).data;
  expect(planned.files).toContainEqual({ path: 'TODO.md', used: true });
  const box = planned.cards.find((item: { origin: string }) => item.origin === 'file');
  expect(box).toMatchObject({ title: 'Write the manual', file: { path: 'TODO.md', line: 1 }, stage: 'planned' });
  const change = (await on('post', '/board/cards/{card}/labels/preview', { card: box.id }, { labels: ['!api'] })).data;
  expect(change).toMatchObject({ path: 'TODO.md', line: 1, old: '- [ ] Write the manual', new: '- [ ] [!api] Write the manual' });
  await on('put', '/board/cards/{card}/tick', { card: box.id }, { ticked: true });
  expect(repo.read('TODO.md')).toBe('- [x] Write the manual\n');

  const wish = { path: 'TODO.md', title: 'Greet in Latin', stage: 'doing' };
  const plan = (await on('post', '/board/tasks/preview', {}, wish)).data;
  expect(plan).toMatchObject({ path: 'TODO.md', line: 2, lines: ['- [ ] Greet in Latin'], same: [] });
  expect(plan.pending).toHaveLength(1);
  const written = (await on('post', '/board/tasks', {}, wish)).data;
  expect(written).toMatchObject({ path: 'TODO.md', cards: [expect.any(String)] });
  expect((await on('post', '/board/tasks', {}, wish)).data.code).toBe('30821_task_known');
  expect((await on('get', '/readers')).data).toBe('local');
  const commit = { path: 'TODO.md', message: 'docs: tasks' };
  const { seen } = (await on('post', '/forecast', {}, { does: 'commit_file', ...commit })).data;
  await on('post', '/secrets/check', {}, { before: 'commit_file', path: 'TODO.md' });
  await on('post', '/board/files/commit', {}, commit, { 'x-rehearsed': seen });
  expect(repo.git('show', '--format=%s', '--name-only').split(/\s+/)).toEqual(['docs:', 'tasks', 'TODO.md']);
  // The rest of the test goes on as if nothing had happened.
  repo.git('reset', '-q', '--soft', 'HEAD~1');
  repo.git('rm', '-q', '--cached', 'TODO.md');
  rmSync(join(repo.path, 'TODO.md'));
  const gone = await on('put', '/board/cards/{card}/tick', { card: box.id }, { ticked: false });
  expect(gone.status).toBeGreaterThanOrEqual(400);
}

/** Labels, importance, the order of the cards, and what was said in conversations. */
export async function useMarks(on: On, card: string) {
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
export async function useClaims(on: On, card: string) {
  const [known] = (await on('get', '/board/talks')).data;
  expect(known).toMatchObject({ agent: 'claude', talk: 'a', title: '[WIP] Greeting' });
  const claim = (talk: string, claimed: boolean) => on('put', '/board/cards/{card}/claim', { card }, { agent: 'claude', talk, claimed });
  const workers = (board: { cards: { id: string; workers: unknown[] }[] }) => board.cards.find(({ id }) => id === card)!.workers;
  expect(workers((await claim('a', true)).data)).toMatchObject([{ talk: 'a', model: null, claimed: true }]);
  expect((await claim('x', true)).data).toMatchObject({ code: '20451_unknown_talk' });
  expect(workers((await claim('a', false)).data)).toEqual([]);
}

/** What was done in a conversation that was read. */
export async function useWork(on: On) {
  const work = (await on('get', '/board/work', { lately: 'all' })).data;
  const a = work.actors.find(({ id }: { id: string }) => id === 'a');
  expect(a).toMatchObject({ agent: 'claude', title: '[WIP] Greeting', presence: 'quiet', going: false });
  // The conversation does not say what it used.
  expect(a.totals).toMatchObject({ spent: null, cost: null });
  await on('get', '/board/timeline', { lately: 'all' });
  const page = (await on('get', '/board/work/{agent}/{actor}', { agent: 'claude', actor: 'a', limit: '5' })).data;
  expect(page.goal).toBe('Greet everybody');
  expect(page.acts.map(({ kind }: { kind: string }) => kind)).toEqual(['asked', 'answered']);
}
