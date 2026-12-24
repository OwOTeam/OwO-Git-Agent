import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { later } from '../src/lib/later';

const read = (path: string) => readFileSync(join(import.meta.dirname, '..', path), 'utf8');

describe('parts that are loaded later', () => {
  it('tries again until it works', async () => {
    let tries = 0;
    const load = async () => {
      if (++tries < 3) throw new TypeError('Failed to fetch');
      return 'here';
    };
    await expect(later(load, [0, 0, 0])).resolves.toBe('here');
    expect(tries).toBe(3);
  });

  it('says what is missing in the end', async () => {
    const load = () => Promise.reject(new TypeError('Failed to fetch x.js'));
    await expect(later(load, [0])).rejects.toMatchObject({ code: 'part_missing', detail: 'TypeError: Failed to fetch x.js' });
  });

  it('is used wherever something is loaded later', () => {
    // A bare `import()` would leave an empty place after a change of the network.
    const files = import.meta.glob('../src/**/*.{ts,tsx}', { query: '?raw', import: 'default', eager: true });
    const loading = Object.entries(files).filter(([, text]) => /\bimport\(/.test(text as string));
    const bare = loading.filter(([, text]) => !/\b(later|part)\b/.test(text as string)).map(([path]) => path);
    // `main.tsx` hands its lines to `later`.
    expect(bare).toEqual(['../src/interfaces.ts']);
    expect(Object.entries(files).filter(([, text]) => /\blazy\(/.test(text as string)).map(([path]) => path)).toEqual([
      '../src/parts/part.tsx',
    ]);
  });
});

describe('the page without the program', () => {
  const page = read('public/recover.js');

  it('has the colours of the interface', () => {
    const tokens = read('src/glass/styles/tokens.css');
    const colours = page.match(/#[0-9a-f]{3,6}\b/g) ?? [];
    expect(colours.length).toBeGreaterThan(6);
    for (const colour of colours) expect(tokens).toContain(colour);
  });

  it('comes before everything else', () => {
    const scripts = [...read('index.html').matchAll(/<script[^>]*src="([^"]+)"/g)].map(([, source]) => source);
    expect(scripts[0]).toBe('/recover.js');
  });
});
