import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  argument,
  isColour,
  isOurs,
  mayOpenOutside,
  oneLine,
  menuLabel,
  trayWords,
  originOf,
  placeOf,
  programsNear,
  projectOf,
  startFolder,
} from '../src/rules';

test('only a link to the service on this computer is opened', () => {
  assert.equal(originOf('http://127.0.0.1:7421/owo-git-agent#code=ab&project=1f'), 'http://127.0.0.1:7421');
  for (const wrong of [
    'https://127.0.0.1:7421/', // the service has no certificate
    'http://127.0.0.1/',
    'http://localhost:7421/',
    'http://127.0.0.1.example.com:7421/',
    'http://user:word@127.0.0.1:7421/',
    'http://example.com:7421/#http://127.0.0.1:7421',
    'file:///etc/passwd',
    'nonsense',
  ]) {
    assert.equal(originOf(wrong), null, wrong);
  }
});

test('finds the project a link asks for', () => {
  assert.equal(projectOf('http://127.0.0.1:1/#code=ab&project=1f'), '1f');
  assert.equal(projectOf('http://127.0.0.1:1/#code=ab'), null);
  assert.equal(projectOf('http://127.0.0.1:1/#project=<b>'), null);
});

test('pages stay in the window only if they are ours', () => {
  const origin = 'http://127.0.0.1:7421';
  assert.ok(isOurs('http://127.0.0.1:7421/x?y#z', origin));
  for (const other of ['http://127.0.0.1:7422/', 'http://127.0.0.1:7421.example.com/', 'about:blank', 'data:text/html,x', '']) {
    assert.ok(!isOurs(other, origin), other);
  }
});

test('nothing but web pages and mail is opened outside', () => {
  assert.ok(['https://example.com', 'http://example.com', 'mailto:a@example.com'].every(mayOpenOutside));
  for (const wrong of ['file:///etc/passwd', 'javascript:alert(1)', 'ms-msdt:/id', 'smb://host/x', 'ssh://host', '']) {
    assert.ok(!mayOpenOutside(wrong), wrong);
  }
});

test('reads the command line', () => {
  const args = ['shell', '--link=http://127.0.0.1:1/#code=a=b', '--links=x'];
  assert.equal(argument('link', args), 'http://127.0.0.1:1/#code=a=b');
  assert.equal(argument('program', args), null);
});

test('finds the program from a pin that knows only the file of the window', () => {
  const windows = 'C:\\Users\\a b\\OwO! Git Agent';
  assert.deepEqual(programsNear(`${windows}\\window\\owo-git-agent-window.exe`, 'win32'), [
    `${windows}\\owo-git-agent-start.exe`,
    `${windows}\\owo-git-agent.exe`,
  ]);
  const bundle = '/Users/a/Applications/OwO! Git Agent.app/Contents';
  const inner = `${bundle}/Resources/window/OwO! Git Agent.app/Contents/MacOS/owo-git-agent-window`;
  assert.deepEqual(programsNear(inner, 'darwin'), [`${bundle}/MacOS/owo-git-agent`]);
  const linux = '/home/a/.local';
  assert.deepEqual(programsNear(`${linux}/lib/owo-git-agent/owo-git-agent-window`, 'linux'), [`${linux}/bin/owo-git-agent`]);
});

test('takes only what it expects from the page', () => {
  assert.ok(isColour('#fff0e1') && isColour('#fff0e180'));
  assert.ok(!isColour('red') && !isColour('#fff') && !isColour(7));
  assert.equal(oneLine(' two\n lines '), 'two lines');
  assert.equal(oneLine({}), '');
  assert.equal(oneLine('x'.repeat(500)).length, 200);
});

test('picking a folder begins near the one in the field', async () => {
  const start = (typed: unknown) => startFolder(typed, '/home/me', async (path) => ['/home/me', '/home/me/code'].includes(path));
  assert.equal(await start('/home/me/code/'), '/home/me/code');
  assert.equal(await start(' ~/code/new/one '), '/home/me/code');
  assert.equal(await start('~'), '/home/me');
  // Nothing that is there, no whole path, or on another computer.
  for (const other of ['', '/srv/x', '/', 'code', '~you/code', '//host/share', '\\\\host\\share', 7, null]) {
    assert.equal(await start(other), undefined, String(other));
  }
  // A drive that never answers does not keep the window from opening.
  assert.equal(await startFolder('/net/gone', '/home/me', () => new Promise(() => {}), 10), undefined);
});

test('a window never opens where nobody can reach it', () => {
  const screens = [{ x: 0, y: 0, width: 1920, height: 1080 }];
  assert.deepEqual(placeOf({}, screens), { width: 1360, height: 860 });
  assert.deepEqual(placeOf({ x: 100, y: 50, width: 900, height: 700 }, screens), { x: 100, y: 50, width: 900, height: 700 });
  // The second screen is gone, or only a corner is left.
  assert.deepEqual(placeOf({ x: 2500, y: 50, width: 900, height: 700 }, screens), { width: 900, height: 700 });
  assert.deepEqual(placeOf({ x: 1850, y: 50, width: 900, height: 700 }, screens), { width: 900, height: 700 });
  assert.deepEqual(placeOf({ x: 10, y: 1060, width: 900, height: 700 }, screens), { width: 900, height: 700 });
  // Damaged values.
  assert.deepEqual(placeOf({ x: 0, y: 0, width: 1, height: NaN }, screens), { x: 0, y: 0, width: 360, height: 860 });
});

test('the tray takes only bounded text and page numbers, never menu options', () => {
  const words = { show: 'Show', fetch: 'Fetch', quit: 'Quit', waiting: Infinity };
  assert.equal(trayWords({ ...words, show: 1 }), null);
  assert.deepEqual(trayWords({ ...words, rows: 'no' })?.rows, []);
  const rows = [
    null, 'x', [], {}, { label: 7, id: 1 }, { label: '  ', id: 1 },
    ...[undefined, -1, 0.5, '2', true, NaN, Infinity, 2 ** 54].map((id) => ({ label: 'x', id })),
    { label: ' Heading\n', id: null, enabled: true },
    { label: 'a\u202eb\0c\nבית', id: 42, role: 'quit' },
  ];
  assert.deepEqual(trayWords({ ...words, rows })?.rows, [{ label: 'Heading', id: null }, { label: 'ab c בית', id: 42 }]);
  assert.equal(trayWords(words)?.waiting, 0);
  const many = Array.from({ length: 60 }, (_, id) => ({ label: 'a' + '😀'.repeat(120), id }));
  const limited = trayWords({ ...words, rows: many })!.rows;
  assert.equal(limited.length, 32);
  assert.equal(limited[0]!.label, 'a' + '😀'.repeat(99));
  for (const platform of ['linux', 'win32']) assert.equal(menuLabel('a&b && c', platform), 'a&&b &&&& c');
  assert.equal(menuLabel('a&b', 'darwin'), 'a&b');
});
