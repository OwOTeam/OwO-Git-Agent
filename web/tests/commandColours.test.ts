import { expect, test } from 'vitest';
import { commandPieces, commandWords } from '../src/lib/commandColours';

/** `git:title -m:attr`, without what is plain. */
const seen = (text: string) =>
  commandPieces(text)
    .filter(({ kind }) => kind)
    .map(({ text, kind }) => `${text.trim()}:${kind}`);

test('says which command, what it does, and where the next one begins', () => {
  expect(seen("git -C ../shop commit -am 'fix: price && more' && git push origin main")).toEqual([
    'git:title', '-C:attr', 'commit:title', '-am:attr', "'fix: price && more':string", '&&:operator', 'git:title', 'push:title',
  ]);
  expect(seen('CI=1 npm test -- --run | tail -4')).toEqual([
    'CI=:attr', 'npm:title', 'test:title', '--:attr', '--run:attr', '|:operator', 'tail:title', '-4:attr',
  ]);
  expect(seen('sudo -E nice -n 10 /usr/bin/cargo build --jobs=4 2>&1 >log')).toEqual([
    'sudo:title', '-E:attr', 'nice:title', '-n:attr', '/usr/bin/cargo:title', 'build:title', '--jobs:attr', '2>&1:operator', '>:operator',
  ]);
  expect(seen('owo-git-agent queue -- npm run build')).toEqual([
    'owo-git-agent:title', 'queue:title', '--:attr', 'npm:title', 'run:title',
  ]);
});

test('leaves out what a terminal writes before a command', () => {
  expect(seen('$ timeout 60 npm test')).toEqual(['timeout:title', 'npm:title', 'test:title']);
});

test('reads scripts and PowerShell', () => {
  expect(seen('for f in *.rs; do echo "$f"; done # all')).toEqual([
    'for:keyword', 'in:keyword', ';:operator', 'do:keyword', 'echo:title', '"$f":string', ';:operator', 'done:keyword', '# all:comment',
  ]);
  expect(seen('git log $(git merge-base a b)..HEAD --stat')).toEqual([
    'git:title', 'log:title', '$(:operator', 'git:title', 'merge-base:title', '):operator', '--stat:attr',
  ]);
  expect(seen('A=$(date)/x cargo test; $(which git) push')).toEqual([
    'A=:attr', '$(:operator', 'date:title', '):operator', 'cargo:title', 'test:title', ';:operator', '$(:operator', 'which:title', '):operator',
  ]);
  expect(seen("git commit -F - <<'EOF'\nfix: it's $done\nEOF\ngit push")).toEqual([
    'git:title', 'commit:title', '-F:attr', '-:attr', "<<'EOF':operator", "fix: it's $done:string", 'EOF:operator', 'git:title', 'push:title',
  ]);
  expect(seen("$log = Get-Content $env:TEMP\\a.txt -Raw; & 'C:\\Program Files\\Git\\bin\\git.exe' push")).toEqual([
    '$log:literal', '=:operator', 'Get-Content:title', '$env:TEMP:literal', '-Raw:attr', ';:operator', '&:operator',
    "'C:\\Program Files\\Git\\bin\\git.exe':string",
  ]);
});

test('never changes a letter, whatever it gets', () => {
  const parts = ['git', ' ', '\n', "'", '"', '$(', ')', '(', '{', '}', '\\', '`', '<<EOF', 'EOF', '#', '$x', '=', '-m', '&&', '|', '2>', '好🙂', '\t', '\r\n'];
  let seed = 7;
  const next = (most: number) => (seed = (seed * 48271) % 2147483647) % most;
  for (let round = 0; round < 4000; round++) {
    const text = Array.from({ length: next(24) }, () => parts[next(parts.length)]).join('');
    expect(commandPieces(text).map((piece) => piece.text).join('')).toBe(text);
    const words = commandWords(text).map((word) => word.map((piece) => piece.text).join(''));
    expect(words).toEqual(text.split(' '));
  }
  expect(commandPieces('')).toEqual([]);
  for (const long of ['a'.repeat(59_000), '('.repeat(59_000), "'\\".repeat(29_000), '<<E '.repeat(14_000) + '\n', ' \\'.repeat(29_000)]) {
    const before = performance.now();
    expect(commandPieces(long).map((piece) => piece.text).join('')).toBe(long);
    expect(performance.now() - before).toBeLessThan(1000);
  }
});
