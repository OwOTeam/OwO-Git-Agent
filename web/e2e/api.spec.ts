import addFormats from 'ajv-formats';
import Ajv, { type ValidateFunction } from 'ajv/dist/2020.js';
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test, type Outside } from './outside';
import { talk } from './talks';
import { diverged, expect, type World } from './world';

const contract = JSON.parse(readFileSync(join(import.meta.dirname, '../../docs/api/openapi.json'), 'utf8'));
const ajv = new Ajv({ strict: false });
addFormats(ajv);
ajv.addSchema(contract, 'api');

type Method = 'get' | 'post' | 'put' | 'delete';

const pointer = (...parts: string[]) =>
  `api#/${parts.map((part) => encodeURIComponent(part.replaceAll('~', '~0').replaceAll('/', '~1'))).join('/')}`;

function schemaFor(method: Method, path: string, status: number, kind: string): ValidateFunction | undefined {
  const place = String(status) in contract.paths[path][method].responses;
  return place
    ? ajv.getSchema(pointer('paths', path, method, 'responses', String(status), 'content', kind, 'schema'))
    : ajv.getSchema(pointer('components', 'schemas', 'Error'));
}

/** Calls the service directly and checks every answer against the contract. */
class Client {
  readonly used = new Set<string>();
  private constructor(
    private readonly base: string,
    private readonly token: string,
  ) {}

  static async signIn(world: World) {
    const link = new URL(await world.start());
    const base = `${link.origin}/api/v1`;
    const code = new URLSearchParams(link.hash.slice(1)).get('code');
    const response = await fetch(`${base}/session`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ code }),
    });
    return new Client(base, (await response.json()).token);
  }

  /** `path` as in the contract; `values` fill its gaps, the rest is the query. */
  async call(method: Method, path: string, values: Record<string, string> = {}, body?: unknown, headers = {}) {
    this.used.add(`${method} ${path}`);
    const query = new URLSearchParams();
    let url = path;
    for (const [name, value] of Object.entries(values)) {
      if (path.includes(`{${name}}`)) url = url.replace(`{${name}}`, encodeURIComponent(value));
      else query.set(name, value);
    }
    const response = await fetch(`${this.base}${url}${query.size ? `?${query}` : ''}`, {
      method,
      headers: { authorization: `Bearer ${this.token}`, 'content-type': 'application/json', ...headers },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await response.text();
    const kind = response.headers.get('content-type') ?? '';
    if (kind === 'application/octet-stream') {
      expect(contract.paths[path][method].responses[200].content).toHaveProperty([kind]);
      return { status: response.status, data: text, headers: response.headers };
    }
    if (kind.startsWith('image/')) {
      expect(contract.paths[path][method].responses[200].content).toHaveProperty(['image/*']);
      return { status: response.status, data: null, headers: response.headers };
    }
    const parts = kind.includes('ndjson') ? text.trim().split('\n') : text ? [text] : [];
    const validate = text ? schemaFor(method, path, response.status, kind) : undefined;
    if (text) expect(validate, `${method} ${path} ${response.status} ${kind}`).toBeDefined();
    for (const part of parts) {
      const valid = validate!(JSON.parse(part));
      expect(valid, `${method} ${path}: ${ajv.errorsText(validate!.errors)}\n${part.slice(0, 400)}`).toBe(true);
    }
    expect(response.headers.get('x-request-id')).toBeTruthy();
    return { status: response.status, data: parts.length ? JSON.parse(parts.at(-1)!) : null, headers: response.headers };
  }
}

// The service is the same for both interfaces, so once is enough.
test.skip(({ ui }) => ui !== 'classic', 'does not depend on the interface');

test('answers as the contract says', async ({ world, model, outside }) => {
  world.env.OWO_GIT_AGENT_WIKIS = world.folder;
  const repo = diverged(world);
  const spare = world.repo('spare');
  world.sublimeMerge([repo.path]);
  const api = await Client.signIn(world);
  await api.call('get', '/health');
  const added = await api.call('post', '/projects', {}, { paths: [repo.path, spare.path, '/nowhere'] });
  const id = added.data[0].repo.id;
  const on = (method: Method, path: string, values = {}, body?: unknown) =>
    api.call(method, `/projects/{id}${path}`, { id, ...values }, body);

  await api.call('get', '/projects');
  await api.call('get', '/projects/summaries');
  await api.call('get', '/discover/sublime-merge');
  await api.call('post', '/discover/folder', {}, { folder: world.projects });
  await api.call('post', '/links', {}, {});
  const settings = await api.call('get', '/settings');
  await api.call('put', '/settings', {}, { ...settings.data, default_provider: 'custom', fetch_minutes: 0 });
  const removed = await api.call('delete', '/projects/{id}', { id: added.data[1].repo.id });
  await api.call('post', '/projects/restore', {}, removed.data);
  await api.call('put', '/projects/{id}', { id }, { ...added.data[0].repo, pinned: true });

  await api.call('get', '/providers');
  await api.call('put', '/providers/{id}', { id: 'custom' }, { base_url: model.url, model: 'large', key: 'test-only' });
  await api.call('get', '/providers/{id}/models', { id: 'custom' });
  await api.call('post', '/providers/{id}/test', { id: 'custom' });
  await api.call('delete', '/providers/{id}/key', { id: 'custom' });

  await useWiki(on);
  repo.write('greeting.txt', 'title\nchanged\nend\n');
  repo.write('new.txt', '1\n');
  await on('get', '/status');
  const diff = await on('get', '/diff', { path: 'greeting.txt' });
  await on('get', '/diff', { path: 'new.txt', untracked: 'true' });
  const old = await on('get', '/content', { path: 'greeting.txt', place: 'commit', commit: 'HEAD' });
  expect(old.data).toContain('hello');
  expect((await on('get', '/content', { path: 'new.txt', place: 'folder' })).data).toBe('1\n');
  expect((await on('get', '/content', { path: 'new.txt', place: 'staged' })).data).toMatchObject({ code: '20410_file_missing' });
  await on('post', '/edit', {}, { path: 'new.txt', first: 1, old: ['1'], new: ['2'] });
  const stale = await on('post', '/edit', {}, { path: 'new.txt', first: 1, old: ['1'], new: ['3'] });
  expect([stale.status, stale.data.code]).toEqual([409, '30207_file_changed']);
  await on('post', '/hunk', {}, { path: 'greeting.txt', fingerprint: diff.data.hunks[0].fingerprint, unstage: false });
  await on('post', '/unstage', {}, { paths: ['greeting.txt'] });
  await on('post', '/discard', {}, { tracked: ['greeting.txt'], untracked: ['new.txt'] });
  repo.write('kept.txt', '1\n');
  await on('post', '/stage', {}, { paths: ['kept.txt'] });
  await on('post', '/assist/commit-message', {}, { language: 'de' });
  await on('post', '/commits', {}, { message: 'feat: kept' });
  await on('get', '/commits', { all: 'true', limit: '1' });
  await on('get', '/commits/{commit}', { commit: 'HEAD' });
  await on('get', '/commits/{commit}/diff', { commit: 'HEAD', path: 'kept.txt' });

  await on('get', '/branches');
  await on('post', '/branches', {}, { name: 'extra' });
  await on('post', '/branches/switch', {}, { name: 'topic' });
  await on('post', '/branches/delete', {}, { name: 'extra', force: true });
  repo.write('kept.txt', '2\n');
  await on('post', '/stashes', {}, { message: 'later' });
  await on('get', '/stashes');
  await on('post', '/stashes/{index}/apply', { index: '0' });
  await on('post', '/stashes', {}, {});
  await on('delete', '/stashes/{index}', { index: '0' });
  const backups = await on('get', '/backups');
  expect(backups.data[0]).toMatchObject({ action: 'stash' });
  await on('post', '/backups/{backup}/restore', { backup: backups.data.find((item: { action: string }) => item.action === 'delete').id });

  await on('get', '/integrate', { source: 'main' });
  await on('post', '/assist/integration', {}, { source: 'main', language: 'en' });
  await on('post', '/integrate', {}, { source: 'main', strategy: 'merge' });
  await on('get', '/conflicts');
  const file = await on('get', '/conflicts/file', { path: 'greeting.txt' });
  model.reply = JSON.stringify({ summary: 's', checks: [], conflicts: [{ number: 1, choice: 'both', content: '', reason: 'r', confidence: 'high' }] });
  await on('post', '/assist/conflict', {}, { path: 'greeting.txt', language: 'en' });
  model.reply = 'ok';
  await on('post', '/conflicts/resolve', {}, { path: 'greeting.txt', resolution: { texts: { 0: 'both\n' }, version: file.data.version } });
  await on('post', '/conflicts/reopen', {}, { path: 'greeting.txt' });
  await on('post', '/conflicts/resolve', {}, { path: 'greeting.txt', whole: 'ours' });
  await on('post', '/operation', {}, { step: 'continue' });
  await on('post', '/assist/chat', {}, { messages: [{ speaker: 'user', text: '?' }], language: 'en' });

  await on('get', '/board');
  talk(world, repo, 'a', { title: '[WIP] Greeting', request: 'Greet everybody', reply: 'Done.\n\nNot done yet:\n- Greet in German\n' });
  await on('post', '/board/scan', {}, {});
  const board = await on('post', '/board/cards', {}, { title: 'Greet in French', note: '', stage: 'idea' });
  const card = board.data.cards.find((item: { origin: string }) => item.origin === 'manual').id;
  await on('put', '/board/cards/{card}', { card }, { title: 'Greet in French', note: 'later', stage: 'planned' });
  await on('get', '/board/lookup', { text: 'greet everybody in German' });
  model.reply = JSON.stringify({ overview: 'o', cards: [{ title: 't', note: 'n', stage: 'doing', conversations: [1], replaces: [1] }] });
  await on('post', '/assist/board', {}, { language: 'en' });
  model.reply = 'ok';
  await on('delete', '/board/summary');
  await on('delete', '/board/cards/{card}', { card });
  await on('post', '/fetch');
  await on('post', '/pull');
  await on('post', '/push', {}, { mode: 'normal' });

  spare.write('logo.svg', '<svg xmlns="http://www.w3.org/2000/svg"/>');
  spare.commit('feat: logo');
  await on('get', '/logo', { id: added.data[1].repo.id });
  const picture = await on('get', '/logo/picture', { id: added.data[1].repo.id, path: 'logo.svg' });
  expect(picture.headers.get('content-type')).toBe('image/svg+xml');

  const user = { name: 'Ann', email: 'ann@example.com' };
  const { fingerprint } = (await api.call('post', '/signing/keys', {}, { ...user, passphrase: false })).data;
  outside.keyId = fingerprint.slice(-16);
  await api.call('get', '/signing/keys/{fingerprint}/public', { fingerprint });
  await api.call('put', '/signing', {}, { scope: 'all', key: fingerprint, sign_commits: true, sign_tags: true });
  // The repository has its own setting, and it wins until it is changed.
  const signing = await api.call('get', '/signing', { project: id });
  expect(signing.data).toMatchObject({ key: fingerprint, sign_commits: false, sign_tags: true, own_settings: true });
  const own = { scope: 'project', key: fingerprint, sign_commits: true, sign_tags: true };
  expect((await api.call('put', '/signing', { project: id }, own)).data.sign_commits).toBe(true);
  await on('post', '/tags', {}, { name: 'v1', sign: false });
  await on('post', '/tags/sign', {}, { name: 'v1' });
  const tag = (await on('get', '/tags')).data[0];
  expect(tag).toMatchObject({ name: 'v1', signature: 'open_pgp' });
  const checked = await on('get', '/signatures', { ids: `${tag.id},${tag.commit}` });
  expect(checked.data.map((item: { state: string }) => item.state)).toEqual(['good', 'unsigned']);
  const deleted = await on('post', '/tags/delete', {}, { name: 'v1' });
  await on('post', '/tags/restore', {}, deleted.data);
  const remote = join(world.folder, 'remote.git');
  repo.git('clone', '-q', '--bare', '.', remote);
  repo.git('push', '-q', '--delete', remote, 'v1');
  repo.git('remote', 'add', 'origin', remote);
  expect((await on('post', '/tags/push', {}, { names: ['v1'] })).status).toBe(204);
  expect((await on('get', '/tags/remote')).data).toEqual([{ name: 'v1', id: tag.id }]);

  await api.call('get', '/github');
  await api.call('post', '/github/login');
  await api.call('delete', '/github/login');
  await api.call('put', '/github/token', {}, { token: 'never-log-this-token' });
  const keys = await api.call('post', '/github/keys', {}, { fingerprint });
  expect(keys.data).toEqual([{ key_id: outside.keyId, verified_emails: ['ann@example.com'] }]);
  repo.git('remote', 'set-url', 'origin', 'https://github.com/ann/shop.git');
  repo.write('kept.txt', '3\n');
  await on('post', '/stage', {}, { paths: ['kept.txt'] });
  const signed = await on('post', '/commits', {}, { message: 'feat: signed' });
  const verdicts = await on('get', '/signatures/github', { ids: signed.data.id });
  expect(verdicts.data).toEqual([{ id: signed.data.id, verified: true, reason: 'valid' }]);
  await useGitHub(on, outside);
  // The push fails on this computer, so nothing leaves it.
  spare.git('config', 'core.sshCommand', 'false');
  const place = { owner: 'ann', name: 'spare', private: true, ssh: true };
  const published = await api.call('post', '/projects/{id}/github', { id: added.data[1].repo.id }, place);
  expect(published.data).toMatchObject({ pushed: false, url: 'https://github.com/ann/spare' });
  await api.call('get', '/github/owners');
  await api.call('delete', '/github/token');

  const skill = join(world.folder, 'home/user/.claude/skills/notes');
  mkdirSync(skill, { recursive: true });
  writeFileSync(join(skill, 'SKILL.md'), '---\ndescription: Writes notes.\n---\n');
  const skills = await api.call('get', '/skills', { project: id });
  await api.call('get', '/skills/{id}', { id: skills.data.skills[0].id });
  await api.call('put', '/skill-states', {}, { agent: 'claude', skill: 'notes', enabled: false });
  await api.call('get', '/skill-market', { q: 'pdf' });
  const found = await api.call('get', '/skill-market/detail', { id: 'bob/skills/pdf' });
  await api.call('post', '/skill-market/install', {}, { id: found.data.id, hash: found.data.hash, agents: ['claude'] });
  const logs = join(world.folder, 'home/logs');
  const written = readdirSync(logs).map((file) => readFileSync(join(logs, file), 'utf8')).join('');
  expect(written).not.toContain('never-log-this-token');
  await api.call('post', '/quit');

  // `/session` was used to sign in, and opening a folder would show a window.
  const all = Object.entries(contract.paths).flatMap(([path, methods]) =>
    Object.keys(methods as object).map((method) => `${method} ${path}`),
  );
  const untouched = all.filter((name) => !api.used.has(name));
  expect(untouched).toEqual(['post /session', 'post /projects/{id}/folder']);
});

type On = (method: Method, path: string, values?: Record<string, string>, body?: unknown) => ReturnType<Client['call']>;

async function useWiki(on: On) {
  const files = await on('get', '/files');
  expect(files.data.files).toContain('greeting.txt');
  const place = 'project';
  const made = await on('post', '/wiki/pages', {}, { place, name: 'Set up', text: 'one\n' });
  expect(made.data).toEqual({ path: 'Set-up.md' });
  await on('put', '/wiki/pages', {}, { place, path: 'Set-up.md', old: ['one'], new: ['two'] });
  expect((await on('get', '/wiki/file', { place, path: 'Set-up.md' })).data).toBe('two\n');
  await on('post', '/wiki/pages/rename', {}, { place, path: 'Set-up.md', name: 'Home' });
  expect((await on('get', '/wiki', { place })).data).toMatchObject({ folder: 'wiki', changed: ['Home.md'] });
  await on('post', '/wiki/commit', {}, { place, message: 'docs: wiki' });
  await on('post', '/wiki/pages/delete', {}, { place, path: 'Home.md', text: 'two\n' });
  const bad = await on('post', '/wiki/pages', {}, { place, name: '../x', text: '' });
  expect([bad.status, bad.data.code]).toEqual([400, '20008_bad_page_name']);
}

async function useGitHub(on: On, outside: Outside) {
  expect((await on('post', '/wiki/sync')).data).toMatchObject({ code: '30601_wiki_missing' });
  expect((await on('get', '/wiki', { place: 'github' })).data).toMatchObject({ here: false, on_github: true });
  await on('get', '/github');
  await on('get', '/github/runs', { branch: 'main' });
  await on('get', '/github/runs/{run}', { run: '100' });
  await on('get', '/github/jobs/{job}/log', { job: '1' });
  await on('post', '/github/runs/{run}/rerun', { run: '100' }, { only_failed: true });
  const missing = await on('post', '/github/runs/{run}/cancel', { run: '1' });
  expect([missing.status, missing.data.code]).toEqual([502, '40307_github_not_found']);
  await on('get', '/github/workflows');
  await on('post', '/github/workflows/{workflow}/start', { workflow: '2' }, { branch: 'main' });
  const words = { title: 'T', notes: 'N', draft: true, prerelease: false };
  const early = await on('post', '/github/releases', {}, { tag: 'v1.0', ...words });
  expect(early.data).toMatchObject({ code: '30125_release_tag_missing' });
  outside.hub.tags.add('v1.0');
  await on('post', '/github/releases/notes', {}, { tag: 'v1.0' });
  await on('post', '/github/releases', {}, { tag: 'v1.0', ...words });
  await on('put', '/github/releases/{release}', { release: '2' }, words);
  await on('put', '/github/releases/{release}/assets', { release: '2', name: 'a.txt' }, 'content');
  await on('get', '/github/releases');
  const published = await on('delete', '/github/releases/{release}', { release: '1' });
  expect(published.data).toMatchObject({ code: '30126_github_outdated' });
  await on('post', '/github/issues', {}, { title: 'Bug', body: 'Text' });
  await on('post', '/github/issues/{number}/comments', { number: '8' }, { body: 'Yes' });
  await on('get', '/github/issues', { state: 'open' });
  await on('get', '/github/issues/{number}', { number: '8' });
  await on('post', '/github/issues/{number}/state', { number: '8' }, { verb: 'dismiss' });
  await on('get', '/github/pulls', { state: 'open' });
  await on('get', '/github/pulls/{number}', { number: '12' });
  await on('post', '/github/pulls', {}, { head: 'other', base: 'main', title: 'T' });
  await on('post', '/github/pulls/{number}/state', { number: '13' }, { open: false });
  await on('post', '/github/pulls/{number}/ready', { number: '13' });
  const old = await on('post', '/github/pulls/{number}/merge', { number: '13' }, { method: 'merge', commit: 'old' });
  expect(old.data).toMatchObject({ code: '30126_github_outdated' });
  await on('post', '/github/pulls/{number}/merge', { number: '13' }, { method: 'merge', commit: 'c0ffee', delete_branch: true });
}

test('a repeated request commits only once', async ({ world }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.git('add', '--all');
  const api = await Client.signIn(world);
  const id = (await api.call('post', '/projects', {}, { paths: [repo.path] })).data[0].repo.id;
  const commit = (message: string, key: string) =>
    api.call('post', '/projects/{id}/commits', { id }, { message }, { 'idempotency-key': key });
  // At the same time, as when an impatient connection asks again.
  const [first, second] = await Promise.all([commit('feat: once', 'key-00001'), commit('feat: once', 'key-00001')]);
  expect(first.data.id).toBe(second.data.id);
  expect(repo.git('rev-list', '--count', 'HEAD')).toBe('1');
  // A refusal is repeated as well, and a key cannot be used for anything else.
  expect((await commit('feat: again', 'key-00002')).data.code).toBe('30111_git_nothing_to_commit');
  expect((await commit('feat: other', 'key-00001')).data.code).toBe('20003_key_reused');
});

test('an error can be found in the log, and the log keeps secrets', async ({ world }) => {
  const repo = world.repo('shop');
  const api = await Client.signIn(world);
  const id = (await api.call('post', '/projects', {}, { paths: [repo.path] })).data[0].repo.id;
  await api.call('put', '/providers/{id}', { id: 'openai' }, { base_url: '', model: '', key: 'sk-never-log-this' });
  const failed = await api.call('post', '/projects/{id}/commits', { id }, { message: 'a private message' }, { 'x-request-id': 'my-request-1' });
  expect(failed.status).toBe(409);
  expect(failed.data.trace_id).toBe('my-request-1');
  expect(failed.headers.get('x-request-id')).toBe('my-request-1');
  const folder = join(world.folder, 'home/logs');
  const read = () => readdirSync(folder).map((name) => readFileSync(join(folder, name), 'utf8')).join('');
  await expect.poll(read).toContain('my-request-1');
  const lines = read().trim().split('\n').map((line) => JSON.parse(line));
  expect(lines.find((line) => line.message === 'ready')).toMatchObject({ level: 'INFO', port: expect.any(Number) });
  expect(lines.find((line) => line.code === 'git_nothing_to_commit')).toBeDefined();
  expect(read()).not.toMatch(/never-log-this|private message/);
});
