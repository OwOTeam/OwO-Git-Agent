import { copyFileSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { useHelpers, useSkillPack, useTasks, type On } from './api-parts';
import { Client, contract, type Method } from './client';
import { test, type Outside } from './outside';
import { talk } from './talks';
import { diverged, expect } from './world';

// The service is the same for both interfaces, so once is enough.
test.skip(({ ui }) => ui !== 'classic', 'does not depend on the interface');

test('answers as the contract says', async ({ world, model, outside }) => {
  world.env.OWO_GIT_AGENT_WIKIS = world.folder;
  const repo = diverged(world);
  const spare = world.repo('spare');
  world.sublimeMerge([repo.path]);
  world.env.SHELL = '/bin/sh';
  world.env.OWO_GIT_AGENT_CLAUDE = '/bin/true';
  world.env.OWO_GIT_AGENT_CODEX = join(import.meta.dirname, '../../crates/engine/tests/agents/codex');
  const api = await Client.signIn(world);
  await api.call('get', '/health');
  const added = await api.call('post', '/projects', {}, { paths: [repo.path, spare.path, '/nowhere'] });
  const id = added.data[0].repo.id;
  const on = (method: Method, path: string, values = {}, body?: unknown, headers = {}) =>
    api.call(method, `/projects/{id}${path}`, { id, ...values }, body, headers);

  await api.call('get', '/projects');
  await api.call('get', '/projects/summaries');
  await api.call('get', '/projects/standings');
  await api.call('get', '/discover/sublime-merge');
  await api.call('post', '/discover/folder', {}, { folder: world.projects });
  const dropped = await api.call('post', '/discover/dropped', {}, { name: 'spare', folder: true, children: [{ name: '.git', folder: true }] });
  expect(dropped.data).toMatchObject([{ path: spare.path, repository: spare.path }]);
  const folders = await api.call('get', '/folders');
  expect(folders.data.data).toBe(join(world.folder, 'home'));
  await api.call('post', '/links', {}, {});
  const settings = await api.call('get', '/settings');
  await api.call('put', '/settings', {}, { ...settings.data, default_provider: 'custom', fetch_minutes: 0 });
  await useProgram(api, outside);
  const removed = await api.call('delete', '/projects/{id}', { id: added.data[1].repo.id });
  await api.call('post', '/projects/restore', {}, removed.data);
  await api.call('put', '/projects/{id}', { id }, { ...added.data[0].repo, pinned: true });

  await api.call('get', '/providers');
  await api.call('put', '/providers/{id}', { id: 'custom' }, { base_url: model.url, model: 'large', key: 'test-only' });
  await api.call('get', '/providers/{id}/models', { id: 'custom' });
  await api.call('post', '/providers/{id}/test', { id: 'custom' });
  const price = { input: 2000, cached: 200, cache_write: 2000, output: 10_000 };
  await api.call('put', '/usage/price', {}, { provider: 'custom', model: 'large', price });
  await api.call('put', '/usage/price', {}, { provider: 'custom', model: 'large', price: null });
  const provider = (await api.call('post', '/providers/{id}/keys', { id: 'custom' }, { alias: 'Work', key: 'another-test-key' })).data;
  expect(provider.keys).toEqual([
    { id: 'main', alias: '', place: 'file', used: true },
    { id: expect.any(String), alias: 'Work', place: 'file', used: false },
  ]);
  await api.call('put', '/providers/{id}/keys/{key}', { id: 'custom', key: provider.keys[1].id }, { alias: 'Work', key: null, used: true });
  await api.call('delete', '/providers/{id}/keys/{key}', { id: 'custom', key: 'main' });

  await useWiki(on);
  repo.write('greeting.txt', 'title\nchanged\nend\n');
  repo.write('new.txt', '1\n');
  await on('get', '/status');
  const diff = await on('get', '/diff', { path: 'greeting.txt' });
  await on('get', '/diff', { path: 'new.txt', untracked: 'true' });
  copyFileSync(join(import.meta.dirname, '../../crates/engine/tests/archives/before-names.7z'), join(repo.path, 'pack.7z'));
  const pack = { path: 'pack.7z', place: 'folder' };
  expect((await on('get', '/archive', pack)).data).toMatchObject({ code: '30144_archive_password_needed' });
  // Any letter can be in a password, but not in a header.
  const wrong = { 'x-archive-password': encodeURIComponent('päss 密码') };
  expect((await on('get', '/archive', pack, undefined, wrong)).data).toMatchObject({ code: '30145_archive_password_wrong' });
  const right = { 'x-archive-password': 'one' };
  expect((await on('get', '/archive', pack, undefined, right)).data).toMatchObject({ kind: '7z', locked: false });
  expect((await on('get', '/archive/file', { ...pack, entry: 'src/main.rs' }, undefined, right)).data).toBe('fn main() {}\n');
  const entry = { ...pack, entry: 'src/main.rs', md5: 'true' };
  expect((await on('get', '/facts', entry, undefined, right)).data).toEqual({ size: 13, md5: '639e04c270fef8589636e0416761a67b' });
  rmSync(join(repo.path, 'pack.7z'));
  const old = await on('get', '/content', { path: 'greeting.txt', place: 'commit', commit: 'HEAD' });
  expect(old.data).toContain('hello');
  expect((await on('get', '/content', { path: 'new.txt', place: 'folder' })).data).toBe('1\n');
  expect((await on('get', '/content', { path: 'new.txt', place: 'staged' })).data).toMatchObject({ code: '20410_file_missing' });
  // Only sound and film are handed to other programs.
  expect((await on('post', '/play', {}, { path: 'new.txt' })).data).toMatchObject({ code: '20002_bad_path' });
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
  const asked = await on('post', '/assist/chat', {}, { text: 'What is this?', language: 'en' });
  const { chat } = asked.data.result;
  expect(chat).toMatchObject({ title: 'What is this?', messages: 2, archived: false });
  await on('post', '/assist/chat', {}, { chat: chat.id, text: 'And now?', language: 'en' });
  await api.call('put', '/providers/{id}', { id: 'deepseek' }, { base_url: model.url, model: 'large', key: 'test-only' });
  const quotas = await api.call('get', '/quotas', { refresh: 'false' });
  expect(quotas.data).toMatchObject([{ provider: 'deepseek', reported: true, left: 50e9, level: 'ok' }]);
  const low = { key: 'main', currency: 'CNY', watched: true, start: null, threshold: 60e9, restart: false };
  expect((await api.call('put', '/providers/{id}/quota', { id: 'deepseek' }, low)).data.level).toBe('low');
  const usage = await api.call('get', '/usage', { days: '7', offset: '60' });
  expect(usage.data.total).toMatchObject({ cost: 0, unpriced: 0 });
  expect(usage.data.projects).toContainEqual(expect.objectContaining({ id, requests: 5, output: 50 }));
  const day = (await api.call('get', '/usage/day', { day: usage.data.to, offset: '60' })).data;
  expect(day.usage).toMatchObject({ from: usage.data.to, total: usage.data.total });
  expect(day.credit).toMatchObject([{ provider: 'deepseek', reported: true, after: 50e9, used: 0 }]);
  // The model gets the whole conversation, not only the last question.
  expect(model.requests.at(-1)).toContain('What is this?');
  expect((await on('get', '/chats')).data).toMatchObject([{ id: chat.id, messages: 4 }]);
  expect((await on('get', '/chats/{chat}', { chat: chat.id })).data.messages[1]).toMatchObject({
    speaker: 'assistant',
    text: 'ok',
    source: { model: 'large', cost: 0 },
  });
  await on('put', '/chats/{chat}', { chat: chat.id }, { title: 'Greeting', archived: true });
  expect((await on('get', '/chats/{chat}', { chat: '..%2F..%2Fsettings' })).data.code).toBe('20453_unknown_chat');
  await on('delete', '/chats/{chat}', { chat: chat.id });
  expect((await on('get', '/chats')).data).toEqual([]);

  await api.call('get', '/talk-sources');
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
  repo.write('TODO.md', '- [ ] Write the manual\n');
  const planned = (await on('post', '/board/scan', {}, { files: { 'TODO.md': true } })).data;
  expect(planned.files).toContainEqual({ path: 'TODO.md', used: true });
  const box = planned.cards.find((item: { origin: string }) => item.origin === 'file');
  expect(box).toMatchObject({ title: 'Write the manual', file: { path: 'TODO.md', line: 1 }, stage: 'planned' });
  await on('put', '/board/cards/{card}/tick', { card: box.id }, { ticked: true });
  expect(repo.read('TODO.md')).toBe('- [x] Write the manual\n');
  rmSync(join(repo.path, 'TODO.md'));
  const gone = await on('put', '/board/cards/{card}/tick', { card: box.id }, { ticked: false });
  expect(gone.status).toBeGreaterThanOrEqual(400);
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
  outside.standings['ann/shop'] = { isPrivate: false, owner: { __typename: 'User', login: 'ann' } };
  const standings = await api.call('get', '/projects/standings');
  expect(standings.data).toEqual([{ id, owner: 'ann', name: 'shop', private: false, relation: 'own', fork_of: null }]);
  await api.call('delete', '/github/token');

  repo.git('remote', 'set-url', 'origin', remote);
  repo.git('push', '-q', 'origin', 'HEAD:refs/heads/main', '--force');
  repo.git('fetch', '-q', 'origin');
  await on('get', '/commits/{commit}/branches', { commit: 'HEAD' });
  await on('get', '/blame', { path: 'kept.txt' });
  await on('get', '/reflog');
  await on('get', '/contributors');
  await on('get', '/storage');
  await on('get', '/storage/folder', { path: '' });
  await on('get', '/compare', { from: 'main', to: 'topic' });
  await on('get', '/compare/diff', { from: 'main', to: 'topic', path: 'kept.txt' });
  await on('post', '/branches', {}, { name: 'side', start: 'HEAD' });
  await on('post', '/branches/switch', {}, { name: 'side' });
  await on('post', '/branches/rename', {}, { name: 'side', new_name: 'lane' });
  await on('post', '/branches/upstream', {}, { name: 'lane', upstream: 'origin/main' });
  repo.write('lane.txt', '1\n');
  repo.git('add', '--all');
  // Without a key: the test itself has none.
  repo.git('-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'feat: lane');
  const pending = await on('get', '/tidy');
  const steps = pending.data.commits.map((item: { id: string }) => ({ commit: item.id, action: 'keep', message: 'feat: one lane' }));
  await on('post', '/tidy', {}, { head: pending.data.head, steps });
  await on('post', '/revert', {}, { commit: 'HEAD' });
  await on('post', '/reset', {}, { commit: 'HEAD~2', mode: 'hard' });
  await on('post', '/pick', {}, { commit: 'lane@{1}~1' });
  repo.write('secret.env', '1\n');
  const [choice] = (await on('get', '/ignore/choices', { path: 'secret.env' })).data;
  const rule = { place: choice.place, path: choice.path };
  const tried = await on('post', '/ignore/trial', {}, { ...rule, text: choice.rules[0].text });
  expect(tried.data).toEqual({ more: { paths: ['secret.env'], count: 1 }, less: { paths: [], count: 0 } });
  const change = { ...rule, old: choice.text, new: choice.rules[0].text };
  await on('put', '/ignore', {}, change);
  // The view that this came from is old now.
  expect((await on('put', '/ignore', {}, { ...change, new: 'x' })).data).toMatchObject({ code: '30207_file_changed' });
  expect((await on('get', '/ignore')).data.files[0]).toMatchObject({ ...rule, text: choice.rules[0].text });
  expect((await on('get', '/ignore/files')).data).toEqual({ paths: ['secret.env'], more: false });
  expect((await on('get', '/ignore/reason', { path: 'secret.env' })).data.reason).toMatchObject({ rule: '/secret.env', line: 1 });
  expect((await on('get', '/ignore/reason', { path: 'kept.txt' })).data).toEqual({ reason: null });
  const untracked = await on('post', '/ignore/untrack', {}, { paths: ['kept.txt'], dry: true });
  expect(untracked.data).toMatchObject({ code: '30117_git_outdated_view' });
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
  await on('post', '/remotes', {}, { name: 'spare', url: 'https://me:never-log-this-password@example.com/a.git' });
  const remotes = await on('get', '/remotes');
  expect(JSON.stringify(remotes.data)).not.toContain('never-log-this-password');
  await on('post', '/remotes/change', {}, { name: 'spare', new_name: 'other', url: null });
  await on('post', '/remotes/remove', {}, { name: 'other' });
  await on('post', '/remotes/prune', {}, { name: 'origin' });
  repo.git('push', '-q', 'origin', 'HEAD:refs/heads/gone');
  await on('post', '/branches/delete-remote', {}, { name: 'origin/gone' });

  const read = await on('get', '/board/talks/{agent}/{talk}', { agent: 'claude', talk: 'a' });
  expect(read.data.messages[0]).toMatchObject({ role: 'user', text: 'Greet everybody' });
  await on('post', '/board/talks/{agent}/{talk}/open', { agent: 'claude', talk: 'a' });
  const terminal = (await on('post', '/terminals', {}, { columns: 80, rows: 24 })).data.id;
  await on('get', '/terminals');
  await on('post', '/terminals/{terminal}/size', { terminal }, { columns: 100, rows: 30 });
  await on('post', '/terminals/{terminal}/input', { terminal }, { text: 'exit\n' });
  await on('get', '/terminals/{terminal}/output', { terminal });
  await on('delete', '/terminals/{terminal}', { terminal });

  await useTasks(api, on, id);
  await useHelpers(api, on, id, model);

  const skill = join(world.folder, 'home/user/.claude/skills/notes');
  mkdirSync(skill, { recursive: true });
  writeFileSync(join(skill, 'SKILL.md'), '---\ndescription: Writes notes.\n---\n');
  const skills = await api.call('get', '/skills', { project: id });
  await api.call('get', '/skills/{id}', { id: skills.data.skills[0].id });
  await api.call('put', '/skill-states', {}, { agent: 'claude', skill: 'notes', enabled: false });
  await api.call('get', '/skill-market', { q: 'pdf' });
  const found = await api.call('get', '/skill-market/detail', { id: 'bob/skills/pdf' });
  await api.call('post', '/skill-market/install', {}, { id: found.data.id, hash: found.data.hash, agents: ['claude'] });
  await useSkillPack(api, id);
  const logs = join(world.folder, 'home/logs');
  const written = readdirSync(logs).map((file) => readFileSync(join(logs, file), 'utf8')).join('');
  expect(written).not.toMatch(/never-log-this/);
  await api.call('post', '/quit');

  // `/session` was used to sign in, and opening a folder would show a window.
  const all = Object.entries(contract.paths).flatMap(([path, methods]) =>
    Object.keys(methods as object).map((method) => `${method} ${path}`),
  );
  const untouched = all.filter((name) => !api.used.has(name));
  expect(untouched).toEqual(['post /session', 'post /folders/{name}/open', 'post /projects/{id}/folder']);
});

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
  expect((await on('post', '/wiki/sync', {}, { accepted: [] })).data).toMatchObject({ code: '30601_wiki_missing' });
  expect((await on('get', '/wiki', { place: 'github' })).data).toMatchObject({ here: false, on_github: true });
  await on('get', '/github');
  expect((await on('get', '/github/readme')).data).toBeNull();
  outside.hub.readme = '# Shop\n';
  expect((await on('get', '/github/readme')).data).toEqual({ path: 'README.md', text: '# Shop\n' });
  expect((await on('get', '/github/file', { path: 'docs/plan.svg' })).data).toContain('<svg');
  expect((await on('get', '/github/file', { path: '../../user' })).data.code).toMatch(/_bad_path$/);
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

/** New versions, and the start with the system. The program under test is not installed. */
async function useProgram(api: Client, outside: Outside) {
  expect((await api.call('get', '/update')).data).toMatchObject({ found: null, can_install: false });
  outside.latest = { tag_name: 'v99.0.0', body: 'Better', published_at: '2026-12-24T09:00:00Z', assets: [] };
  const { data } = await api.call('post', '/update/check');
  expect(data).toMatchObject({ found: { version: '99.0.0', archive: null }, told: false, can_install: false });
  await api.call('post', '/update/seen');
  expect((await api.call('get', '/update')).data.told).toBe(true);
  expect((await api.call('post', '/update/install')).data.code).toMatch(/_update_not_possible$/);
  await api.call('delete', '/update/install');
  expect((await api.call('get', '/autostart')).data).toEqual({ available: false, on: false });
  expect((await api.call('put', '/autostart', {}, { on: true })).status).toBeGreaterThanOrEqual(400);
}
