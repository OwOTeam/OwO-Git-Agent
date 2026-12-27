import { expect, test } from 'vitest';
import { looksLikeCommand, shellPieces } from '../src/lib/commandColours';
import * as highlighter from '../src/lib/highlight';
import { blockSyntax, inlineCode, inlineSyntax, markdownCode, markdownPieces, needsHighlighter, syntaxPieces } from '../src/lib/textCode';

const tick = '\x60';
const code = (text: string) => tick + text + tick;
const fence = tick.repeat(3);
const join = (pieces: { text: string }[]) => pieces.map(({ text }) => text).join('');

test.each([
  'git status', 'gh pr list', 'cd ../project', 'go test ./...', 'make clean', 'make -j4 all',
  './scripts/check.sh', 'scripts/check.sh --quick', './configure --quiet', '/usr/bin/git status',
])('%s is clearly a command', (text) => {
  expect(looksLikeCommand(text)).toBe(true);
  expect(inlineSyntax(text)).toEqual({ kind: 'command' });
  expect(join(syntaxPieces(text, inlineSyntax(text)))).toBe(text);
});

test.each([
  'make sure', 'go on', 'cd', 'git', 'README.md', 'src/main.rs', './Cargo.toml', '/etc/hosts',
  'check.sh', 'user_name', '$PATH', 'foo.bar()', 'echoes in a room', 'use the product',
])('%s keeps its ordinary code style', (text) => {
  expect(looksLikeCommand(text)).toBe(false);
  expect(inlineSyntax(text)).toBeUndefined();
});

test('inline code uses a language when the syntax gives it away', () => {
  const text = 'const answer = 42;';
  const syntax = inlineSyntax(text);
  expect(syntax).toEqual({ kind: 'language', name: 'typescript' });
  expect(syntaxPieces(text, syntax, highlighter)).toContainEqual({ text: 'const', kind: 'keyword' });
  expect(inlineSyntax('SELECT id FROM people')).toEqual({ kind: 'language', name: 'sql' });
});

test('Markdown pieces keep every character, even before the language library arrives', () => {
  const text = [
    '# 中文, Hello, Grüße', '- ' + code('git status') + ' ' + code('foo.bar()'),
    fence + 'rust', 'fn main() { /* Kommentar */ }', fence, '',
    '~~~', 'const one = "<img onerror=alert(1)>";', '~~~', '',
    fence + 'xyz-made-up', 'const plain = 3;', fence, '',
    fence + 'python', 'def offen():', '\treturn "组字"', '',
  ].join('\r\n');
  const spans = markdownCode(text);
  const early = markdownPieces(text, spans);
  const ready = markdownPieces(text, spans, highlighter);
  expect(join(early)).toBe(text);
  expect(join(ready)).toBe(text);
  expect(early.filter(({ kind }) => kind).map(({ text }) => text)).toEqual(['git', 'status']);
  expect(ready.filter(({ kind }) => kind).map(({ text }) => text)).toEqual(expect.arrayContaining(['fn', 'def', 'const']));
  expect(ready.filter(({ kind, text }) => kind && text.includes('onerror'))).toHaveLength(1);
  expect(ready.find(({ text }) => text.includes('const plain'))?.kind).toBe('');
  expect(ready[0]).toEqual({ text: '# 中文, Hello, Grüße\r\n- ' + tick, kind: '' });
});

test('delimiters, escaped backticks, and short plain text do not ask for a language library', () => {
  const text = '\\' + tick + 'escaped and ' + tick.repeat(2) + 'one ' + tick + ' two' + tick.repeat(2) + ' ' + code('README.md');
  expect(inlineCode(text).map(({ from, to }) => text.slice(from, to))).toEqual(['one ' + tick + ' two', 'README.md']);
  for (const plain of ['Plain words only.', 'Use ' + code('README.md'), 'Run ' + code('git status')]) {
    expect(markdownCode(plain).some(({ syntax }) => needsHighlighter(syntax))).toBe(false);
  }
  expect(markdownCode(fence + '\n' + fence)).toHaveLength(1);
  expect(inlineCode(tick + 'one\n\nTwo' + tick)).toEqual([]);
});

test('only commands and their continuations are coloured in a terminal transcript', () => {
  const text = '$ git status\r\nOn branch main\r\n$ npm test \\\r\n  --quiet\r\n23 passed\r\n';
  expect(blockSyntax(text)).toEqual({ kind: 'transcript' });
  for (const pieces of [shellPieces(text), syntaxPieces(text, blockSyntax(text, 'console'))]) {
    expect(join(pieces)).toBe(text);
    expect(pieces.filter(({ kind }) => kind).map(({ text }) => text)).toEqual(['git', 'status', 'npm', 'test', '--quiet']);
    expect(pieces.some(({ text, kind }) => !kind && text.includes('On branch main'))).toBe(true);
  }
  expect(blockSyntax('git status\nOn branch main')).toEqual({ kind: 'transcript' });
  expect(blockSyntax('NAME       STATUS\nmain       running')).toBeUndefined();
});

test('environment variables use the file language and keep their original text', () => {
  const text = '# comment\nMODE=local\n';
  const pieces = syntaxPieces(text, { kind: 'named', name: '.env' }, highlighter);
  expect(join(pieces)).toBe(text);
  expect(pieces.filter(({ kind }) => kind).map(({ text }) => text)).toContain('MODE');
});
