import { describe, expect, it } from 'vitest';
import type { DiffLine, FileDiff } from '../src/api/types';
import { colourDiff } from '../src/lib/diffColours';
import { guessLanguage, highlight, highlightLines, languageOf, tooLong } from '../src/lib/highlight';

describe('languages', () => {
  it('are known by the name of the file', () => {
    const names = ['a/b.rs', 'x.go', 'page.vue', 'x.h', 'Dockerfile', '.env.local', 'app.dart', 'x.ps1', 'Cargo.toml'];
    expect(names.map(languageOf)).toEqual(['rs', 'go', 'xml', 'c', 'dockerfile', 'properties', 'dart', 'ps1', 'toml']);
    expect(languageOf('notes.unknown')).toBeNull();
  });

  it('are recognized by clear signs where nobody named them', () => {
    const samples: Record<string, string> = {
      python: 'import os\n\ndef main():\n    print(os.name)\n',
      typescript: 'const a = items.map((x) => x.id);\nconsole.log(a);',
      json: '{\n  "name": "x",\n  "private": true\n}',
      bash: 'cd project\nnpm install\nscripts/check.sh --quick',
      rust: 'fn main() {\n    println!("hi");\n}',
      sql: 'SELECT id, name\nFROM users;',
      yaml: 'name: ci\non: push\njobs:\n  build:\n    runs-on: ubuntu',
      css: '.a { color: red; }',
      go: 'func main() {\n\tfmt.Println("hi")\n}',
      xml: '<div class="a"><p>Hi</p></div>',
      diff: '@@ -1,2 +1,2 @@\n-old\n+new',
      ini: '[package]\nname = "x"',
    };
    const found = Object.fromEntries(Object.entries(samples).map(([name, text]) => [name, guessLanguage(text)]));
    expect(found).toEqual(Object.fromEntries(Object.keys(samples).map((name) => [name, name])));
  });

  it('are not made up for drawings, tables and sentences', () => {
    const texts = [
      'src\n├── main.rs\n└── lib.rs',
      'Finished in 3 seconds, nothing to do.',
      'NAME      STATUS   AGE\nweb-1     Running  3d',
      '2026-12-24 05:12:01 INFO server started on port 7421',
      'Das ist nur ein Text. Er ist für Menschen, die lesen wollen.',
      '1. Open settings\n2. Choose a model\n3. Save if it works',
      'browser -> service -> git\n            |\n            v\n          files',
      'Note: this is a sentence.',
    ];
    expect(texts.map(guessLanguage)).toEqual(texts.map(() => null));
  });
});

describe('highlight', () => {
  it('keeps every letter, whatever the file contains', () => {
    const text = 'fn main() { let x = "<script>alert(1)</script>"; } // end\n';
    const pieces = highlight(text, 'rust');
    expect(pieces.map((piece) => piece.text).join('')).toBe(text);
    expect(pieces.find((piece) => piece.text === 'fn')!.kind).toBe('keyword');
    expect(pieces.find((piece) => piece.text.includes('<script>'))!.kind).toBe('string');
  });

  it('goes line by line without losing what began above', () => {
    const lines = highlightLines('/* one\n\n   two */\nlet x;', 'javascript');
    expect(lines).toHaveLength(4);
    expect(lines[2]).toEqual([{ text: '   two */', kind: 'comment' }]);
    expect(lines[1]).toEqual([]);
  });

  it('gives up on what takes too long', () => {
    expect(tooLong('let x;\n'.repeat(1000))).toBe(false);
    expect(tooLong('x'.repeat(60_000))).toBe(true);
    expect(tooLong('let x;\n'.repeat(400_000))).toBe(true);
    // Less while somebody types.
    expect(tooLong('let x;\n'.repeat(1000), 5000)).toBe(true);
  });
});

describe('colourDiff', () => {
  const line = (kind: DiffLine['kind'], text: string): DiffLine => ({ kind, text, old_no: null, new_no: null });
  const diff = (path: string, ...lines: DiffLine[]): FileDiff => ({
    path,
    binary: false,
    truncated: false,
    hunks: [{ header: '', fingerprint: 'x', lines }],
    version: '1',
  });

  it('colours both versions on their own', () => {
    // Only the new version opens a comment, so the last line is one there.
    const colours = colourDiff(
      diff(
        'a.ts',
        line('context', 'let a;'),
        line('removed', 'let b;'),
        line('added', '/* b'),
        line('no_newline', ''),
        line('added', 'let c;'),
      ),
    );
    if (!colours || colours === 'too_long') throw new Error('no colours');
    const kinds = colours[0]!.map((pieces) => pieces?.map((piece) => piece.kind));
    expect(kinds[0]![0]).toBe('keyword');
    expect(kinds[1]![0]).toBe('keyword');
    expect(kinds[2]).toEqual(['comment']);
    expect(kinds[3]).toBeUndefined();
    expect(kinds[4]).toEqual(['comment']);
  });

  it('says why there are no colours', () => {
    expect(colourDiff(diff('a.unknown', line('added', 'x')))).toBeNull();
    expect(colourDiff(diff('a.min.js', line('added', 'x'.repeat(60_000))))).toBe('too_long');
  });
});
